use ast::{AstNode, Definition, EndFunctionKeyword, Expression, File, PreProcessorKind};
use lelwel_erabasic_ym::parser::Parser;

fn parse(source: &str) -> lelwel_erabasic_ym::parser::Cst<'_> {
    let mut diags = vec![];
    Parser::new(source, &mut diags).parse(&mut diags)
}

/// The grammar's preprocessor/expression rules are fully implemented, so a
/// fixture that only uses those should convert to a typed AST cleanly.
#[test]
fn dim_declarations_convert_cleanly() {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../lelwel-erabasic-ym/tests/fixtures/statements/dim_basic.erb"
    ))
    .unwrap();
    let cst = parse(&source);
    let file = File::cast(lelwel_erabasic_ym::parser::NodeRef::ROOT, &cst).unwrap();

    let defs: Vec<_> = file.definitions().collect();
    assert_eq!(defs.len(), 2);

    let Definition::PreProcessor(pp) = defs[0] else {
        panic!("expected a pre_processor definition, got {:?}", defs[0]);
    };
    let Some(PreProcessorKind::DimNumeric(dim)) = pp.kind() else {
        panic!("expected #DIM to cast as DimNumeric");
    };
    assert_eq!(dim.name().unwrap().identifier(), Some("aaa"));
    assert_eq!(dim.initializer().unwrap().text(), "4 + 3 * 2");
    assert!(matches!(dim.initializer(), Some(Expression::Binary(_))));

    let Definition::PreProcessor(pp) = defs[1] else {
        panic!("expected a pre_processor definition, got {:?}", defs[1]);
    };
    let Some(PreProcessorKind::DimString(dim)) = pp.kind() else {
        panic!("expected #DIMS to cast as DimString");
    };
    assert_eq!(dim.name().unwrap().identifier(), Some("bbb"));
    assert!(dim.initializer().is_none());
}

/// `functions/function.erb` contains a real erabasic statement
/// (`PRINTL EraBasic ready.`) that the grammar can't parse yet, so lelwel
/// recovers it as a `Rule::Error` node. The AST must surface that as an
/// opaque error rather than panicking, while everything else around it
/// (the function signature, its other body content, sibling functions)
/// still converts normally — proving partial conversion works today.
#[test]
fn function_bodies_survive_unrecognized_statements() {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../lelwel-erabasic-ym/tests/fixtures/functions/function.erb"
    ))
    .unwrap();
    let cst = parse(&source);
    let file = File::cast(lelwel_erabasic_ym::parser::NodeRef::ROOT, &cst).unwrap();

    let functions: Vec<_> = file
        .definitions()
        .filter_map(|d| match d {
            Definition::Function(f) => Some(f),
            _ => None,
        })
        .collect();
    assert_eq!(functions.len(), 3);

    // @SYSTEM_TITLE: unrecognized `PRINTL ...` body recovers as an error,
    // not a panic.
    let system_title = functions[0];
    assert_eq!(system_title.name(), Some("SYSTEM_TITLE"));
    let body = system_title.body().unwrap();
    let errors: Vec<_> = body.errors().collect();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].text().contains("PRINTL"));
    assert_eq!(body.inner_definitions().count(), 2);
    assert!(body.end_function().is_none());

    // @my_func(ARG:0): argument + RETURN convert normally.
    let my_func = functions[1];
    assert_eq!(my_func.name(), Some("my_func"));
    let args: Vec<_> = my_func.arguments().collect();
    assert_eq!(args.len(), 1);
    assert_eq!(args[0].text(), "ARG:0");
    assert!(args[0].default().is_none());
    let end = my_func.body().unwrap().end_function().unwrap();
    assert_eq!(end.keyword(), Some(EndFunctionKeyword::Return));
    assert!(matches!(end.expression(), Some(Expression::ArgumentRef(_))));

    // @my_expression_func,ARG:0,ARGS:0,ARG:2=1: comma-style arguments with
    // a default value, a #FUNCTION preprocessor line, and RETURNF.
    let expr_func = functions[2];
    assert_eq!(expr_func.name(), Some("my_expression_func"));
    let args: Vec<_> = expr_func.arguments().collect();
    assert_eq!(args.len(), 3);
    assert_eq!(args[0].text(), "ARG:0");
    assert!(!args[0].is_string());
    assert_eq!(args[1].text(), "ARGS:0");
    assert!(args[1].is_string());
    assert_eq!(args[2].text(), "ARG:2");
    assert_eq!(args[2].default().unwrap().text(), "1");

    let body = expr_func.body().unwrap();
    assert_eq!(body.errors().count(), 0);
    let inner: Vec<_> = body.inner_definitions().collect();
    assert_eq!(inner.len(), 2);
    assert!(matches!(
        inner[0].kind(),
        Some(ast::InnerDefinitionKind::PreProcessor(_))
    ));
    assert!(matches!(
        inner[1].kind(),
        Some(ast::InnerDefinitionKind::ReturnStatement(_))
    ));

    let end = body.end_function().unwrap();
    assert_eq!(end.keyword(), Some(EndFunctionKeyword::ReturnF));
    assert_eq!(end.expression().unwrap().text(), "ARG:0 * ARG:0");
}
