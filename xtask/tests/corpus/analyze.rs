use std::path::Path;

use erabasic_analyze::line_index::LineIndex;
use xtask::corpus::analyze::{Kind, Record, Stage, diagnose, is_script};

use crate::corpus::error;

#[test]
fn script_extensions() {
    assert!(is_script(Path::new("a/b.erb")));
    assert!(is_script(Path::new("B.ERH")));
    assert!(!is_script(Path::new("a.txt")));
    assert!(!is_script(Path::new("erb")));
}

#[test]
fn stage_and_kind_display() {
    assert_eq!(Stage::Lex.to_string(), "lex");
    assert_eq!(Stage::Parse.to_string(), "parse");
    assert_eq!(Stage::Check.to_string(), "check");
    let kind = Kind {
        stage: Stage::Parse,
        code: "EB2001".into(),
        message: "oops".into(),
    };
    assert_eq!(kind.to_string(), "[parse] EB2001: oops");
}

#[test]
fn check_stage_adds_semantic_diagnostics() {
    let source = "@F\nBREAK\n@G\n)))\n";
    let stages = |stage| -> Vec<Stage> {
        let diags = diagnose(stage, source);
        diags.into_iter().map(|(stage, _)| stage).collect()
    };
    assert_eq!(stages(Stage::Parse), [Stage::Parse]);
    assert_eq!(stages(Stage::Check), [Stage::Parse, Stage::Check]);
}

#[test]
fn record_uses_span() {
    let index = LineIndex::new("abc\ndef");
    let record = Record::new("a.erb", &index, Stage::Lex, &error::error("bad", 5..7));
    assert_eq!(
        record,
        Record {
            file: "a.erb".into(),
            kind: Kind {
                stage: Stage::Lex,
                code: error::CODE.into(),
                message: "bad".into(),
            },
            line: 2,
            col: 2,
            start: 5,
            end: 7,
            text: "ef".into(),
        }
    );
}

#[test]
fn record_json_is_flat() {
    let index = LineIndex::new("abc");
    let record = Record::new("a.erb", &index, Stage::Parse, &error::error("bad", 1..2));
    assert_eq!(
        serde_json::to_string(&record).unwrap(),
        r#"{"file":"a.erb","stage":"parse","code":"EB9999","message":"bad","line":1,"col":2,"start":1,"end":2,"text":"b"}"#
    );
}
