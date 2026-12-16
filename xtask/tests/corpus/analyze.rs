use std::path::Path;

use diagnostics::Diagnostic;
use diagnostics::files::SimpleFile;
use xtask::corpus::analyze::{Kind, Record, Stage, is_script};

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
    let kind = Kind {
        stage: Stage::Parse,
        code: None,
        message: "oops".into(),
    };
    assert_eq!(kind.to_string(), "[parse] oops");
    let kind = Kind {
        code: Some("EB2001".into()),
        ..kind
    };
    assert_eq!(kind.to_string(), "[parse] EB2001: oops");
}

#[test]
fn record_uses_first_label() {
    let file = SimpleFile::new("a.erb", "abc\ndef");
    let record = Record::new(&file, Stage::Lex, &error::error("bad", 5..7));
    assert_eq!(
        record,
        Record {
            file: "a.erb".into(),
            kind: Kind {
                stage: Stage::Lex,
                code: None,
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
fn record_without_label_points_at_start() {
    let file = SimpleFile::new("a.erb", "abc");
    let record = Record::new(&file, Stage::Lex, &Diagnostic::error().with_message("bad"));
    assert_eq!(
        (
            record.line,
            record.col,
            record.start,
            record.end,
            record.text.as_str()
        ),
        (1, 1, 0, 0, "")
    );
}

#[test]
fn record_json_is_flat() {
    let file = SimpleFile::new("a.erb", "abc");
    let record = Record::new(&file, Stage::Parse, &error::error("bad", 1..2));
    assert_eq!(
        serde_json::to_string(&record).unwrap(),
        r#"{"file":"a.erb","stage":"parse","code":null,"message":"bad","line":1,"col":2,"start":1,"end":2,"text":"b"}"#
    );
}
