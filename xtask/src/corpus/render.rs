//! The printed summary and the detailed reports written to the output directory.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, BufWriter, Write as _};
use std::path::Path;
use std::time::Duration;

use itertools::Itertools as _;

use super::analyze::{Record, Stage};
use super::report::{KindStats, Report};

/// The human-readable summary; printed and written to `{stage}-summary.txt`.
pub struct Summary<'a> {
    pub root: &'a Path,
    pub stage: Stage,
    /// Number of entries shown in "top N" breakdowns.
    pub top: usize,
    /// Wall time of the whole scan.
    pub total: Duration,
    pub report: &'a Report,
    pub kinds: &'a [KindStats<'a>],
}

impl fmt::Display for Summary<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "corpus: {}", self.root.display())?;
        writeln!(f, "stage:  {}\n", self.stage)?;
        write_counts(f, self.report, self.total)?;
        write_slowest(f, self.report, self.top)?;
        write_failures(f, self.report)?;
        write_diagnostics(f, self.kinds, self.top)
    }
}

pub fn write_counts(w: &mut impl fmt::Write, report: &Report, total: Duration) -> fmt::Result {
    let c = report.counts();
    let in_analysis: Duration = report.analyzed().map(|(_, time, _)| time).sum();
    writeln!(
        w,
        "files:  {} scanned, {} analyzed, {} read errors",
        c.scanned,
        c.analyzed(),
        c.read_errors
    )?;
    writeln!(
        w,
        "        {} clean, {} with diagnostics, {} panicked",
        c.clean, c.with_diagnostics, c.panicked
    )?;
    writeln!(
        w,
        "encoding: {} UTF-8, {} Shift_JIS, {} UTF-16 ({} with BOM, {} with malformed bytes)",
        c.utf8, c.shift_jis, c.utf16, c.with_bom, c.with_decode_errors
    )?;
    writeln!(
        w,
        "time:   {total:.2?} total ({in_analysis:.2?} in analysis)"
    )
}

pub fn write_slowest(w: &mut impl fmt::Write, report: &Report, top: usize) -> fmt::Result {
    writeln!(w, "\nslowest files:")?;
    for (file, time, _) in report
        .analyzed()
        .sorted_by_key(|&(_, time, _)| Reverse(time))
        .take(top)
    {
        writeln!(w, "  {time:>10.2?}  {file}")?;
    }
    Ok(())
}

pub fn write_failures(w: &mut impl fmt::Write, report: &Report) -> fmt::Result {
    let panics = report.panics().collect_vec();
    if !panics.is_empty() {
        writeln!(w, "\npanics:")?;
        for (file, msg) in panics {
            writeln!(w, "  {file}\n    {msg}")?;
        }
    }
    let read_errors = report.read_errors().collect_vec();
    if !read_errors.is_empty() {
        writeln!(w, "\nread errors:")?;
        for (file, msg) in read_errors {
            writeln!(w, "  {file}: {msg}")?;
        }
    }
    Ok(())
}

/// Per-stage totals, then each kind with its most frequent snippets.
pub fn write_diagnostics(w: &mut impl fmt::Write, kinds: &[KindStats], top: usize) -> fmt::Result {
    let mut totals = BTreeMap::<Stage, usize>::new();
    for k in kinds {
        *totals.entry(k.kind.stage).or_default() += k.records.len();
    }
    let totals = totals
        .iter()
        .map(|(stage, n)| format!("{stage} {n}"))
        .join(" / ");
    writeln!(
        w,
        "\ndiagnostics: {}",
        if totals.is_empty() { "none" } else { &totals }
    )?;

    for k in kinds {
        writeln!(w, "\n{}", k.kind)?;
        writeln!(
            w,
            "    {} occurrences in {} files",
            k.records.len(),
            k.files()
        )?;
        let snippets = k.records.iter().map(|r| snippet(&r.text)).counts();
        let snippets = snippets
            .iter()
            .sorted_by_key(|&(text, n)| (Reverse(n), text))
            .collect_vec();
        for (text, n) in snippets.iter().take(top) {
            writeln!(w, "    {n:>8}  {text}")?;
        }
        if snippets.len() > top {
            writeln!(w, "    ... {} more distinct snippets", snippets.len() - top)?;
        }
    }
    Ok(())
}

/// Short, escaped representation of a diagnostic's source text, used as a grouping key.
pub fn snippet(text: &str) -> String {
    const MAX_CHARS: usize = 16;
    if text.is_empty() {
        return "<empty>".to_string();
    }
    let line = text.lines().next().unwrap_or("");
    let mut out: String = line.chars().take(MAX_CHARS).collect();
    if line.chars().count() > MAX_CHARS || line.len() < text.len() {
        out.push('…');
    }
    format!("{out:?}")
}

/// Writes `{stage}-summary.txt`, `{stage}-diagnostics.jsonl`, `{stage}-samples.txt`
/// and the stage-independent `encodings.txt` into `out_dir`.
pub fn write_files(
    out_dir: &Path,
    stage: Stage,
    summary: &str,
    report: &Report,
    kinds: &[KindStats],
) -> io::Result<()> {
    let path = |name: &str| out_dir.join(format!("{stage}-{name}"));
    fs::create_dir_all(out_dir)?;
    fs::write(path("summary.txt"), summary)?;
    fs::write(out_dir.join("encodings.txt"), encodings(report))?;

    let mut jsonl = BufWriter::new(fs::File::create(path("diagnostics.jsonl"))?);
    write_jsonl(&mut jsonl, report.records())?;
    jsonl.flush()?;

    let mut samples = BufWriter::new(fs::File::create(path("samples.txt"))?);
    write_samples(&mut samples, kinds)?;
    samples.flush()
}

/// One `{encoding}[ bom][ malformed]\t{path}` line per file that could be read.
pub fn encodings(report: &Report) -> String {
    report
        .decodings()
        .map(|(path, d)| {
            let bom = if d.bom { " bom" } else { "" };
            let malformed = if d.had_errors { " malformed" } else { "" };
            format!("{:?}{bom}{malformed}\t{path}\n", d.encoding)
        })
        .collect()
}

/// One JSON object per line.
pub fn write_jsonl(mut w: impl io::Write, records: &[Record]) -> io::Result<()> {
    for record in records {
        serde_json::to_writer(&mut w, record)?;
        writeln!(w)?;
    }
    Ok(())
}

/// The rendered samples of each kind under a `==== [stage] message (count) ====` header.
pub fn write_samples(mut w: impl io::Write, kinds: &[KindStats]) -> io::Result<()> {
    for k in kinds {
        writeln!(w, "==== {} ({}) ====\n", k.kind, k.records.len())?;
        for sample in k.samples {
            writeln!(w, "{sample}")?;
        }
    }
    Ok(())
}
