//! The erabasic language server.
//!
//! The client sends the full text of a document on every change
//! (`TextDocumentSyncKind::FULL`). The server re-parses it from scratch and
//! publishes the resulting syntax errors, and keeps the latest text of each
//! open document so that requests such as `documentSymbol`, which carry only
//! the URI, can parse it again. No parse results are cached.

mod document_symbol;
mod folding_range;
mod line_index;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

use erabasic_analyze::Diagnostic;
use tower_lsp_server::jsonrpc::Result;
use tower_lsp_server::ls_types::{
    self as lsp, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, DocumentSymbolParams, DocumentSymbolResponse, FoldingRange,
    FoldingRangeParams, FoldingRangeProviderCapability, InitializeParams, InitializeResult,
    MessageType, OneOf, ServerCapabilities, ServerInfo, TextDocumentSyncCapability,
    TextDocumentSyncKind, Uri,
};
use tower_lsp_server::{Client, LanguageServer, LspService, Server};

use crate::line_index::LineIndex;

/// Runs the language server over stdin/stdout until the client exits.
pub async fn run_stdio() {
    let (service, socket) = LspService::new(|client| Backend {
        client,
        documents: Mutex::default(),
    });
    Server::new(tokio::io::stdin(), tokio::io::stdout(), socket)
        .serve(service)
        .await;
}

struct Backend {
    client: Client,
    /// The latest full text of each open document.
    documents: Mutex<HashMap<Uri, String>>,
}

impl Backend {
    fn store(&self, uri: Uri, text: String) {
        self.documents
            .lock()
            .expect("documents lock poisoned")
            .insert(uri, text);
    }

    fn text_of(&self, uri: &Uri) -> Option<String> {
        self.documents
            .lock()
            .expect("documents lock poisoned")
            .get(uri)
            .cloned()
    }

    async fn check(&self, uri: Uri, version: i32, text: &str) {
        let diags = match catch_unwind(AssertUnwindSafe(|| syntax_diagnostics(text))) {
            Ok(diags) => diags,
            Err(_) => {
                // Keep the server alive: a parser bug should not take down the
                // whole session. The panic message itself went to stderr.
                self.client
                    .log_message(
                        MessageType::ERROR,
                        format!("parser panicked on {}", uri.as_str()),
                    )
                    .await;
                return;
            }
        };
        self.client
            .publish_diagnostics(uri, diags, Some(version))
            .await;
    }
}

impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        Ok(InitializeResult {
            server_info: Some(ServerInfo {
                name: "erabasic-ls".to_owned(),
                version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            }),
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                document_symbol_provider: Some(OneOf::Left(true)),
                folding_range_provider: Some(FoldingRangeProviderCapability::Simple(true)),
                ..ServerCapabilities::default()
            },
            ..InitializeResult::default()
        })
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let doc = params.text_document;
        self.check(doc.uri.clone(), doc.version, &doc.text).await;
        self.store(doc.uri, doc.text);
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        // With FULL sync the last change holds the whole document.
        let Some(change) = params.content_changes.into_iter().last() else {
            return;
        };
        let doc = params.text_document;
        self.check(doc.uri.clone(), doc.version, &change.text).await;
        self.store(doc.uri, change.text);
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        self.documents
            .lock()
            .expect("documents lock poisoned")
            .remove(&params.text_document.uri);
        // Diagnostics of a closed file would go stale, so clear them.
        self.client
            .publish_diagnostics(params.text_document.uri, Vec::new(), None)
            .await;
    }

    async fn document_symbol(
        &self,
        params: DocumentSymbolParams,
    ) -> Result<Option<DocumentSymbolResponse>> {
        let uri = params.text_document.uri;
        let Some(text) = self.text_of(&uri) else {
            return Ok(None);
        };
        match catch_unwind(AssertUnwindSafe(|| {
            document_symbol::document_symbols(&text)
        })) {
            Ok(symbols) => Ok(Some(DocumentSymbolResponse::Nested(symbols))),
            Err(_) => {
                self.client
                    .log_message(
                        MessageType::ERROR,
                        format!("documentSymbol panicked on {}", uri.as_str()),
                    )
                    .await;
                Ok(None)
            }
        }
    }

    async fn folding_range(&self, params: FoldingRangeParams) -> Result<Option<Vec<FoldingRange>>> {
        let uri = params.text_document.uri;
        let Some(text) = self.text_of(&uri) else {
            return Ok(None);
        };
        match catch_unwind(AssertUnwindSafe(|| folding_range::folding_ranges(&text))) {
            Ok(ranges) => Ok(Some(ranges)),
            Err(_) => {
                // `None` makes the client fall back to its own
                // indentation-based folding.
                self.client
                    .log_message(
                        MessageType::ERROR,
                        format!("foldingRange panicked on {}", uri.as_str()),
                    )
                    .await;
                Ok(None)
            }
        }
    }
}

/// Parses `text` and converts its syntax errors into LSP diagnostics.
fn syntax_diagnostics(text: &str) -> Vec<lsp::Diagnostic> {
    let mut diags = Vec::new();
    erabasic_analyze::parse_text(text, &mut diags);
    let index = LineIndex::new(text);
    diags.iter().map(|d| to_lsp(&index, d)).collect()
}

fn to_lsp(index: &LineIndex<'_>, diag: &Diagnostic) -> lsp::Diagnostic {
    use erabasic_analyze::Severity;
    use erabasic_analyze::diagnostics::LabelStyle;

    let span = diag
        .labels
        .iter()
        .find(|l| l.style == LabelStyle::Primary)
        .or(diag.labels.first())
        .map_or(0..0, |l| l.range.clone());
    let severity = match diag.severity {
        Severity::Bug | Severity::Error => lsp::DiagnosticSeverity::ERROR,
        Severity::Warning => lsp::DiagnosticSeverity::WARNING,
        Severity::Note => lsp::DiagnosticSeverity::INFORMATION,
        Severity::Help => lsp::DiagnosticSeverity::HINT,
    };
    let mut message = diag.message.clone();
    for note in &diag.notes {
        message.push('\n');
        message.push_str(note);
    }
    lsp::Diagnostic {
        range: index.range(span),
        severity: Some(severity),
        code: diag.code.clone().map(lsp::NumberOrString::String),
        source: Some("erabasic".to_owned()),
        message,
        ..lsp::Diagnostic::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_syntax_error_position() {
        // A function header followed by a line that cannot start a statement.
        let diags = syntax_diagnostics("@F\r\n)))\r\n");
        assert_eq!(diags.len(), 1, "{diags:#?}");
        assert_eq!(diags[0].range.start, lsp::Position::new(1, 0));
        assert_eq!(diags[0].severity, Some(lsp::DiagnosticSeverity::ERROR));
        assert_eq!(
            diags[0].code,
            Some(lsp::NumberOrString::String("EB2001".to_owned()))
        );
    }

    #[test]
    fn valid_source_has_no_diagnostics() {
        assert_eq!(syntax_diagnostics("@F\r\nA = 1\r\n"), Vec::new());
    }
}
