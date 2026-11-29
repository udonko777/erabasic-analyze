//! The erabasic language server.
//!
//! For now it only reports syntax errors: the client sends the full text of a
//! document on every change (`TextDocumentSyncKind::FULL`), and the server
//! re-parses it from scratch and publishes the resulting diagnostics. No
//! document state is kept between requests.

mod line_index;

use std::panic::{AssertUnwindSafe, catch_unwind};

use erabasic_analyze::Diagnostic;
use tower_lsp_server::jsonrpc::Result;
use tower_lsp_server::ls_types::{
    self as lsp, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, InitializeParams, InitializeResult, MessageType, ServerCapabilities,
    ServerInfo, TextDocumentSyncCapability, TextDocumentSyncKind, Uri,
};
use tower_lsp_server::{Client, LanguageServer, LspService, Server};

use crate::line_index::LineIndex;

/// Runs the language server over stdin/stdout until the client exits.
pub async fn run_stdio() {
    let (service, socket) = LspService::new(|client| Backend { client });
    Server::new(tokio::io::stdin(), tokio::io::stdout(), socket)
        .serve(service)
        .await;
}

struct Backend {
    client: Client,
}

impl Backend {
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
        self.check(doc.uri, doc.version, &doc.text).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        // With FULL sync the last change holds the whole document.
        let Some(change) = params.content_changes.into_iter().last() else {
            return;
        };
        let doc = params.text_document;
        self.check(doc.uri, doc.version, &change.text).await;
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        // Diagnostics of a closed file would go stale, so clear them.
        self.client
            .publish_diagnostics(params.text_document.uri, Vec::new(), None)
            .await;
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
    use erabasic_analyze::diagnostic::LabelStyle;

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
    }

    #[test]
    fn valid_source_has_no_diagnostics() {
        assert_eq!(syntax_diagnostics("@F\r\nA = 1\r\n"), Vec::new());
    }
}
