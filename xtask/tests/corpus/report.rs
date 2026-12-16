use std::io;

use erabasic_analyze::SourceEncoding;
use xtask::corpus::analyze::Stage;
use xtask::corpus::report::{Counts, Decoding, Report};

use crate::corpus::error;

#[test]
fn outcomes_are_counted() {
    let mut r = Report::new(3);
    r.add("clean.erb".into(), Ok(b"x".to_vec()), |_| vec![]);
    r.add("diag.erb".into(), Ok(b"abc".to_vec()), |_| {
        vec![(Stage::Lex, error::error("bad", 0..1))]
    });
    r.add("sjis.erb".into(), Ok(vec![0x82, 0xa0]), |source| {
        assert_eq!(source, "あ");
        vec![]
    });
    r.add(
        "gone.erb".into(),
        Err(io::Error::other("gone")),
        |_| unreachable!(),
    );
    r.add("boom.erb".into(), Ok(b"".to_vec()), |_| panic!("boom"));

    assert_eq!(
        r.counts(),
        Counts {
            scanned: 5,
            clean: 2,
            with_diagnostics: 1,
            panicked: 1,
            read_errors: 1,
            utf8: 3,
            utf16: 0,
            shift_jis: 1,
            with_bom: 0,
            with_decode_errors: 0,
        }
    );
    assert_eq!(r.counts().analyzed(), 4);
    assert!(!r.is_ok());
    assert_eq!(r.read_errors().collect::<Vec<_>>(), [("gone.erb", "gone")]);
    assert_eq!(r.panics().collect::<Vec<_>>(), [("boom.erb", "boom")]);
    assert_eq!(
        r.analyzed().map(|(f, _, n)| (f, n)).collect::<Vec<_>>(),
        [("clean.erb", 0), ("diag.erb", 1), ("sjis.erb", 0)]
    );
}

#[test]
fn decoding_is_recorded() {
    let mut r = Report::new(3);
    r.add("bom.erb".into(), Ok(b"\xEF\xBB\xBFx".to_vec()), |source| {
        assert_eq!(source, "x", "the BOM is stripped");
        vec![]
    });
    r.add("broken.erb".into(), Ok(vec![b'x', 0x82]), |_| vec![]);
    r.add(
        "gone.erb".into(),
        Err(io::Error::other("gone")),
        |_| unreachable!(),
    );

    let decoding = |encoding, bom, had_errors| Decoding {
        encoding,
        bom,
        had_errors,
    };
    assert_eq!(
        r.decodings().collect::<Vec<_>>(),
        [
            ("bom.erb", decoding(SourceEncoding::Utf8, true, false)),
            (
                "broken.erb",
                decoding(SourceEncoding::ShiftJis, false, true)
            ),
        ]
    );
    let c = r.counts();
    assert_eq!((c.with_bom, c.with_decode_errors), (1, 1));
}

#[test]
fn kinds_most_frequent_first() {
    let mut r = Report::new(3);
    r.add("a.erb".into(), Ok(b"xy".to_vec()), |_| {
        vec![
            (Stage::Parse, error::error("rare", 0..1)),
            (Stage::Lex, error::error("common", 0..1)),
        ]
    });
    r.add("b.erb".into(), Ok(b"xy".to_vec()), |_| {
        vec![
            (Stage::Lex, error::error("common", 1..2)),
            (Stage::Lex, error::error("also rare", 1..2)),
        ]
    });

    let kinds = r.kinds();
    let summary: Vec<_> = kinds
        .iter()
        .map(|k| (k.kind.to_string(), k.records.len(), k.files()))
        .collect();
    assert_eq!(
        summary,
        [
            ("[lex] EB9999: common".to_string(), 2, 2),
            // Ties are ordered by kind: stage first, then message.
            ("[lex] EB9999: also rare".to_string(), 1, 1),
            ("[parse] EB9999: rare".to_string(), 1, 1),
        ]
    );
}

#[test]
fn samples_are_capped_per_kind() {
    let mut r = Report::new(2);
    for name in ["a.erb", "b.erb", "c.erb"] {
        r.add(name.into(), Ok(b"x".to_vec()), |_| {
            vec![(Stage::Lex, error::error("bad", 0..1))]
        });
    }
    let kinds = r.kinds();
    assert_eq!(kinds[0].records.len(), 3);
    assert_eq!(kinds[0].samples.len(), 2);
    assert!(kinds[0].samples[0].contains("a.erb"));
    assert!(kinds[0].samples[1].contains("b.erb"));
}

#[test]
fn no_samples_when_disabled() {
    let mut r = Report::new(0);
    r.add("a.erb".into(), Ok(b"x".to_vec()), |_| {
        vec![(Stage::Lex, error::error("bad", 0..1))]
    });
    assert!(r.kinds()[0].samples.is_empty());
}
