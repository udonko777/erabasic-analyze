use xtask::corpus::analyze::Stage;
use xtask::corpus::render::{
    encodings, snippet, write_diagnostics, write_failures, write_jsonl, write_samples,
};
use xtask::corpus::report::Report;

use crate::corpus::error;

#[test]
fn snippets() {
    assert_eq!(snippet(""), "<empty>");
    assert_eq!(snippet("abc"), r#""abc""#);
    assert_eq!(snippet("a\"b"), r#""a\"b""#);
    assert_eq!(snippet("ab\ncd"), r#""ab…""#);
    assert_eq!(snippet("0123456789abcdef"), r#""0123456789abcdef""#);
    assert_eq!(snippet("0123456789abcdefg"), r#""0123456789abcdef…""#);
}

fn sample_report(max_samples: usize) -> Report {
    let mut r = Report::new(max_samples);
    r.add("a.erb".into(), Ok(b"xy".to_vec()), |_| {
        vec![
            (Stage::Lex, error::error("bad", 0..1)),
            (Stage::Parse, error::error("worse", 1..2)),
        ]
    });
    r.add("b.erb".into(), Ok(b"xz".to_vec()), |_| {
        vec![
            (Stage::Lex, error::error("bad", 0..1)),
            (Stage::Lex, error::error("bad", 1..2)),
        ]
    });
    r
}

#[test]
fn diagnostics_section() {
    let report = sample_report(0);
    let mut s = String::new();
    write_diagnostics(&mut s, &report.kinds(), 1).unwrap();
    assert_eq!(
        s,
        "
diagnostics: lex 3 / parse 1

[lex] EB9999: bad
    3 occurrences in 2 files
           2  \"x\"
    ... 1 more distinct snippets

[parse] EB9999: worse
    1 occurrences in 1 files
           1  \"y\"
"
    );
}

#[test]
fn diagnostics_section_without_diagnostics() {
    let mut s = String::new();
    write_diagnostics(&mut s, &[], 10).unwrap();
    assert_eq!(s, "\ndiagnostics: none\n");
}

#[test]
fn failures_section() {
    let mut r = Report::new(0);
    r.add("ok.erb".into(), Ok(b"".to_vec()), |_| vec![]);
    let mut s = String::new();
    write_failures(&mut s, &r).unwrap();
    assert_eq!(s, "");

    r.add("boom.erb".into(), Ok(b"".to_vec()), |_| panic!("boom"));
    r.add(
        "gone.erb".into(),
        Err(std::io::Error::other("gone")),
        |_| unreachable!(),
    );
    write_failures(&mut s, &r).unwrap();
    assert_eq!(
        s,
        "\npanics:\n  boom.erb\n    boom\n\nread errors:\n  gone.erb: gone\n"
    );
}

#[test]
fn jsonl_one_record_per_line() {
    let report = sample_report(0);
    let mut out = Vec::new();
    write_jsonl(&mut out, report.records()).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert_eq!(out.lines().count(), 4);
    assert!(out.ends_with('\n'));
    assert!(out.starts_with(r#"{"file":"a.erb","stage":"lex","code":"EB9999","message":"bad","#));
}

#[test]
fn samples_under_kind_headers() {
    let report = sample_report(1);
    let mut out = Vec::new();
    write_samples(&mut out, &report.kinds()).unwrap();
    let out = String::from_utf8(out).unwrap();
    let headers: Vec<_> = out.lines().filter(|l| l.starts_with("====")).collect();
    assert_eq!(
        headers,
        [
            "==== [lex] EB9999: bad (3) ====",
            "==== [parse] EB9999: worse (1) ===="
        ]
    );
}

#[test]
fn encodings_one_line_per_readable_file() {
    let mut r = Report::new(0);
    r.add("a.erb".into(), Ok(b"x".to_vec()), |_| vec![]);
    r.add("b.erb".into(), Ok(b"\xEF\xBB\xBF\x82".to_vec()), |_| vec![]);
    r.add("c.erb".into(), Ok(vec![0x82, 0xa0]), |_| vec![]);
    r.add(
        "gone.erb".into(),
        Err(std::io::Error::other("gone")),
        |_| unreachable!(),
    );
    assert_eq!(
        encodings(&r),
        "Utf8\ta.erb\nUtf8 bom malformed\tb.erb\nShiftJis\tc.erb\n"
    );
}
