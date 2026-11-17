use ast::{AstNode, Definition, EndFunctionKeyword, Expression, File, PreProcessorKind};
use lelwel_erabasic_ym::parser::Parser;

fn parse(source: &str) -> lelwel_erabasic_ym::parser::Cst<'_> {
    let mut diags = vec![];
    Parser::new(source, &mut diags).parse(&mut diags)
}
