//! `textDocument/documentSymbol`: the outline of a single file.
//!
//! Functions become top-level symbols, with the `#DIM`/`#DEFINE`s of their
//! body as children. File-level `#DIM`/`#DEFINE`s (as found in `.erh`
//! headers) are top-level symbols of their own.

use std::ops::Range;

use erabasic_analyze::ast::{
    AstNode, DefineAttribute, Definition, DimDeclaration, File, Function, InnerDefinitionKind,
    PreProcessor,
};
use erabasic_analyze::line_index::LineIndex;
use tower_lsp_server::ls_types::{DocumentSymbol, SymbolKind};

use crate::line_index;

/// Parses `text` and returns its outline.
pub(crate) fn document_symbols(text: &str) -> Vec<DocumentSymbol> {
    let parse = erabasic_analyze::parse(text);
    let index = LineIndex::new(text);
    File::root(parse.cst())
        .definitions()
        .filter_map(|def| definition(&index, &def))
        .collect()
}

fn definition(index: &LineIndex<'_>, def: &Definition<'_>) -> Option<DocumentSymbol> {
    match def {
        Definition::Function(f) => function(index, f),
        Definition::Inner(item) => inner_definition(index, item),
    }
}

fn function(index: &LineIndex<'_>, f: &Function<'_>) -> Option<DocumentSymbol> {
    let name = f.name()?;
    let arguments: Vec<&str> = f.arguments().map(|a| a.text()).collect();
    let children: Vec<DocumentSymbol> = f
        .body()
        .map(|body| {
            body.inner_definitions()
                .filter_map(|item| inner_definition(index, &item))
                .collect()
        })
        .unwrap_or_default();

    Some(DocumentSymbol {
        detail: (!arguments.is_empty()).then(|| arguments.join(", ")),
        children: (!children.is_empty()).then_some(children),
        ..symbol(
            index,
            name.identifier()?,
            SymbolKind::FUNCTION,
            f.span(),
            name.span(),
        )
    })
}

fn inner_definition(
    index: &LineIndex<'_>,
    item: &InnerDefinitionKind<'_>,
) -> Option<DocumentSymbol> {
    match item {
        InnerDefinitionKind::PreProcessor(p) => pre_processor(index, p),
        InnerDefinitionKind::MarkedLine(m) => inner_definition(index, &m.line()?),
        InnerDefinitionKind::ControlStructure(_)
        | InnerDefinitionKind::ReturnStatement(_)
        | InnerDefinitionKind::AssignmentStatement(_)
        | InnerDefinitionKind::CommandOthers(_)
        | InnerDefinitionKind::Error(_) => None,
    }
}

fn pre_processor(index: &LineIndex<'_>, p: &PreProcessor<'_>) -> Option<DocumentSymbol> {
    match p {
        PreProcessor::DimDeclaration(dim) => dim_declaration(index, dim),
        PreProcessor::Define(define) => define_attribute(index, define),
        PreProcessor::EventModifier(_) | PreProcessor::LocalSize(_) => None,
    }
}

fn dim_declaration(index: &LineIndex<'_>, dim: &DimDeclaration<'_>) -> Option<DocumentSymbol> {
    let name = dim.name()?;
    let specifiers: Vec<&str> = dim.storage_specifiers().collect();
    let kind = if specifiers.iter().any(|s| s.eq_ignore_ascii_case("CONST")) {
        SymbolKind::CONSTANT
    } else {
        SymbolKind::VARIABLE
    };
    // e.g. `#DIM CONST`
    let detail = std::iter::once(dim.kind()?.as_str())
        .chain(specifiers)
        .collect::<Vec<_>>()
        .join(" ");

    Some(DocumentSymbol {
        detail: Some(detail),
        ..symbol(index, name.identifier()?, kind, dim.span(), name.span())
    })
}

fn define_attribute(index: &LineIndex<'_>, define: &DefineAttribute<'_>) -> Option<DocumentSymbol> {
    let name = define.name()?;
    Some(DocumentSymbol {
        detail: define.value().map(|v| v.text().to_owned()),
        ..symbol(
            index,
            name.identifier()?,
            SymbolKind::CONSTANT,
            define.span(),
            name.span(),
        )
    })
}

/// A symbol without `detail` or `children`; callers fill those in with
/// struct update syntax.
fn symbol(
    index: &LineIndex<'_>,
    name: &str,
    kind: SymbolKind,
    span: Range<usize>,
    name_span: Range<usize>,
) -> DocumentSymbol {
    #[expect(deprecated, reason = "`deprecated` is a required field of the struct")]
    DocumentSymbol {
        name: name.to_owned(),
        detail: None,
        kind,
        tags: None,
        deprecated: None,
        range: line_index::range(index, span),
        selection_range: line_index::range(index, name_span),
        children: None,
    }
}

#[cfg(test)]
mod tests {
    use tower_lsp_server::ls_types::{Position, Range};

    use super::*;

    /// `(name, detail, kind, children)` of each symbol, for compact asserts.
    fn outline(symbols: &[DocumentSymbol]) -> Vec<(String, Option<String>, SymbolKind, usize)> {
        symbols
            .iter()
            .map(|s| {
                let children = s.children.as_ref().map_or(0, Vec::len);
                (s.name.clone(), s.detail.clone(), s.kind, children)
            })
            .collect()
    }

    #[test]
    fn functions_with_their_locals() {
        let src = "#DIM CONST G = 1\r\n\
                   @F(ARG, A2 = 3)\r\n\
                   #DIMS X, 3\r\n\
                   #DEFINE D 1+2\r\n\
                   A = 1\r\n\
                   RETURN 1\r\n\
                   \r\n\
                   @G\r\n\
                   ;!;#DIM Y\r\n";
        let symbols = document_symbols(src);
        assert_eq!(
            outline(&symbols),
            [
                (
                    "G".into(),
                    Some("#DIM CONST".into()),
                    SymbolKind::CONSTANT,
                    0
                ),
                (
                    "F".into(),
                    Some("ARG, A2 = 3".into()),
                    SymbolKind::FUNCTION,
                    2
                ),
                ("G".into(), None, SymbolKind::FUNCTION, 1),
            ]
        );
        assert_eq!(
            outline(symbols[1].children.as_ref().unwrap()),
            [
                ("X".into(), Some("#DIMS".into()), SymbolKind::VARIABLE, 0),
                ("D".into(), Some("1+2".into()), SymbolKind::CONSTANT, 0),
            ]
        );
        assert_eq!(
            outline(symbols[2].children.as_ref().unwrap()),
            [("Y".into(), Some("#DIM".into()), SymbolKind::VARIABLE, 0)]
        );
    }

    #[test]
    fn function_without_name_is_skipped() {
        let symbols = document_symbols("@\r\nRETURN 0\r\n@G\r\n");
        assert_eq!(
            outline(&symbols),
            [("G".into(), None, SymbolKind::FUNCTION, 0)]
        );
    }

    #[test]
    fn function_ranges() {
        let symbols = document_symbols("@F\r\nRETURN 0\r\n@G\r\n");
        let f = &symbols[0];
        // The whole function, up to the start of the next one.
        assert_eq!(
            f.range,
            Range::new(Position::new(0, 0), Position::new(2, 0))
        );
        // Just the name, without the `@`.
        assert_eq!(
            f.selection_range,
            Range::new(Position::new(0, 1), Position::new(0, 2))
        );
    }
}
