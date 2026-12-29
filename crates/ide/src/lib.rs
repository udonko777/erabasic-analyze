//! The erabasic language server.
//!
//! The client sends the full text of a document on every change
//! (`TextDocumentSyncKind::FULL`). The server re-parses it from scratch and
//! publishes the syntax and semantic errors it finds, and keeps the latest text of each
//! open document so that requests such as `documentSymbol`, which carry only
//! the URI, can parse it again. No parse results are cached.
//!
//! Diagnostic messages are in the language the client asks for in
//! `initializationOptions.locale` (`en`, `ja`, `zh-cn`; `auto` or none to
//! follow its UI), else in the language of its UI (`InitializeParams.locale`),
//! else in English. It is fixed for the session: the client restarts the
//! server to change it.

mod document_symbol;
mod folding_range;
mod line_index;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, OnceLock};

use erabasic_analyze::line_index::LineIndex;
use erabasic_analyze::{Diagnostic, Locale};
use tower_lsp_server::jsonrpc::Result;
use tower_lsp_server::ls_types::{
    self as lsp, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, DocumentSymbolParams, DocumentSymbolResponse, FoldingRange,
    FoldingRangeParams, FoldingRangeProviderCapability, InitializeParams, InitializeResult,
    MessageType, OneOf, ServerCapabilities, ServerInfo, TextDocumentSyncCapability,
    TextDocumentSyncKind, Uri,
};
use tower_lsp_server::{Client, LanguageServer, LspService, Server};

/// Runs the language server over stdin/stdout until the client exits.
pub async fn run_stdio() {
    let (service, socket) = LspService::new(|client| Backend {
        client,
        documents: Mutex::default(),
        locale: OnceLock::new(),
    });
    Server::new(tokio::io::stdin(), tokio::io::stdout(), socket)
        .serve(service)
        .await;
}

struct Backend {
    client: Client,
    /// The latest full text of each open document.
    documents: Mutex<HashMap<Uri, String>>,
    /// The language of diagnostic messages, set by `initialize`.
    locale: OnceLock<Locale>,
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

    fn locale(&self) -> Locale {
        self.locale.get().copied().unwrap_or_default()
    }

    async fn check(&self, uri: Uri, version: i32, text: &str) {
        let locale = self.locale();
        let diags = match catch_unwind(AssertUnwindSafe(|| {
            document_diagnostics(&uri, text, locale)
        })) {
            Ok(diags) => diags,
            Err(_) => {
                // Keep the server alive: an analysis bug should not take down the
                // whole session. The panic message itself went to stderr.
                self.client
                    .log_message(
                        MessageType::ERROR,
                        format!("analysis panicked on {}", uri.as_str()),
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
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        // `initialize` comes once; a second one is an error of the client
        // and keeps the first locale.
        let locale = requested_locale(&params);
        let _ = self.locale.set(locale);
        // Says how the language was chosen, to debug the setting and the UI
        // language (window/logMessage may be sent before `initialize` returns).
        self.client
            .log_message(
                MessageType::INFO,
                format!(
                    "diagnostics language: {} (initializationOptions.locale: {}, client locale: {})",
                    locale.tag(),
                    option_locale(&params).unwrap_or("none"),
                    params.locale.as_deref().unwrap_or("none"),
                ),
            )
            .await;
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

/// The language of diagnostic messages the client asks for: see the crate
/// documentation.
fn requested_locale(params: &InitializeParams) -> Locale {
    option_locale(params)
        .filter(|&tag| tag != "auto")
        .or(params.locale.as_deref())
        .and_then(Locale::from_tag)
        .unwrap_or_default()
}

/// `initializationOptions.locale` as the client sent it.
fn option_locale(params: &InitializeParams) -> Option<&str> {
    params
        .initialization_options
        .as_ref()
        .and_then(|options| options.get("locale"))
        .and_then(|locale| locale.as_str())
}

/// Parses and checks `text`, the document `uri`, and converts the errors found
/// into LSP diagnostics, with their messages in `locale`.
fn document_diagnostics(uri: &Uri, text: &str, locale: Locale) -> Vec<lsp::Diagnostic> {
    let parse = erabasic_analyze::parse(text);
    let mut diags = parse.diagnostics(locale);
    diags.extend(parse.semantic_diagnostics(locale));
    let index = LineIndex::new(text);
    diags.iter().map(|d| to_lsp(uri, &index, d)).collect()
}

fn to_lsp(uri: &Uri, index: &LineIndex<'_>, diag: &Diagnostic) -> lsp::Diagnostic {
    use erabasic_analyze::Severity;

    let severity = match diag.severity {
        Severity::Error => lsp::DiagnosticSeverity::ERROR,
        Severity::Warning => lsp::DiagnosticSeverity::WARNING,
    };
    lsp::Diagnostic {
        range: line_index::range(index, diag.span.clone()),
        severity: Some(severity),
        code: Some(lsp::NumberOrString::String(diag.code.to_owned())),
        source: Some("erabasic".to_owned()),
        message: diag.message.clone(),
        related_information: (!diag.labels.is_empty()).then(|| {
            diag.labels
                .iter()
                .map(|label| lsp::DiagnosticRelatedInformation {
                    location: lsp::Location::new(
                        uri.clone(),
                        line_index::range(index, label.span.clone()),
                    ),
                    message: label.message.clone(),
                })
                .collect()
        }),
        ..lsp::Diagnostic::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document_diagnostics(text: &str, locale: Locale) -> Vec<lsp::Diagnostic> {
        let uri: Uri = "file:///test.erb".parse().unwrap();
        super::document_diagnostics(&uri, text, locale)
    }

    #[test]
    fn reports_syntax_error_position() {
        // A function header followed by a line that cannot start a statement.
        let diags = document_diagnostics("@F\r\n)))\r\n", Locale::En);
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
        assert_eq!(
            document_diagnostics("@F\r\nA = 1\r\n", Locale::En),
            Vec::new()
        );
    }

    #[test]
    fn unclosed_block_points_at_its_end() {
        let diags = document_diagnostics("@F\r\nIF 1\r\n@G\r\n", Locale::En);
        assert_eq!(diags.len(), 1, "{diags:#?}");
        assert_eq!(
            diags[0].code,
            Some(lsp::NumberOrString::String("EB2002".to_owned()))
        );
        assert_eq!(diags[0].range.start, lsp::Position::new(1, 0));
        let related = diags[0]
            .related_information
            .as_ref()
            .expect("no related information");
        assert_eq!(related.len(), 1, "{related:#?}");
        assert_eq!(related[0].location.range.start, lsp::Position::new(2, 0));
    }

    #[test]
    fn reports_semantic_errors() {
        let diags = document_diagnostics("@F\r\nBREAK\r\n", Locale::En);
        assert_eq!(diags.len(), 1, "{diags:#?}");
        assert_eq!(
            diags[0].code,
            Some(lsp::NumberOrString::String("EB3001".to_owned()))
        );
        assert_eq!(
            diags[0].range,
            lsp::Range::new(lsp::Position::new(1, 0), lsp::Position::new(1, 5))
        );
    }

    #[test]
    fn messages_in_locale() {
        let diags = document_diagnostics("@F\r\n)))\r\n", Locale::Ja);
        assert!(diags[0].message.starts_with("構文エラー"), "{diags:#?}");
    }

    fn initialize_params(ui: Option<&str>, option: Option<&str>) -> InitializeParams {
        InitializeParams {
            locale: ui.map(str::to_owned),
            initialization_options: option.map(|tag| serde_json::json!({ "locale": tag })),
            ..InitializeParams::default()
        }
    }

    #[test]
    fn requested_locale_prefers_the_option() {
        for (ui, option, locale) in [
            (None, None, Locale::En),
            (Some("ja"), None, Locale::Ja),
            (Some("ja"), Some("auto"), Locale::Ja),
            (Some("ja"), Some("zh-cn"), Locale::ZhCn),
            (Some("ja"), Some("en"), Locale::En),
            (Some("ko"), None, Locale::En),
            (Some("ja"), Some("ko"), Locale::En),
        ] {
            let params = initialize_params(ui, option);
            assert_eq!(requested_locale(&params), locale, "{ui:?} {option:?}");
        }
    }
}
