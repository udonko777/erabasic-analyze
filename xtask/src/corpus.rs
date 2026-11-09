//! `cargo xtask corpus`: run the lexer (and optionally the parser) over a real-world
//! corpus of erabasic scripts and summarize which diagnostics show up.
//!
//! Only UTF-8 files are analyzed for now; other encodings (Shift_JIS) are counted and
//! skipped. A UTF-8 BOM is deliberately *not* stripped here: handling it is the job of
//! the lexer itself, so until then it shows up as a diagnostic.

use std::any::Any;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::io::{BufWriter, Write as _};
use std::panic;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use codespan_reporting::diagnostic::{Diagnostic, Label};
use codespan_reporting::files::{Files as _, SimpleFile};
use codespan_reporting::term::{self, Config};
use itertools::Itertools as _;
use lelwel_erabasic_ym::lexer::{Token, tokenize};
use lelwel_erabasic_ym::parser::Parser;
use walkdir::WalkDir;

#[derive(clap::Args)]
pub struct Args {
    /// Root directory to scan recursively [default: external]
    root: Option<PathBuf>,

    /// How far to run the pipeline
    #[arg(long, value_enum, default_value = "lex")]
    stage: Stage,

    /// Number of rendered samples to keep per diagnostic kind
    #[arg(long, default_value_t = 3)]
    samples: usize,

    /// Number of entries shown in "top N" breakdowns (snippets, slowest files)
    #[arg(long, default_value_t = 10)]
    top: usize,

    /// Directory to write the detailed reports into [default: target/corpus]
    #[arg(long)]
    out: Option<PathBuf>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, clap::ValueEnum, serde::Serialize,
)]
#[serde(rename_all = "lowercase")]
enum Stage {
    /// Run only the lexer (`tokenize`)
    Lex,
    /// Run the lexer and the parser
    Parse,
}

impl Stage {
    fn name(self) -> &'static str {
        match self {
            Stage::Lex => "lex",
            Stage::Parse => "parse",
        }
    }
}

/// Diagnostics are grouped by stage and message.
type Kind = (Stage, String);

/// One diagnostic; also the line format of `{stage}-diagnostics.jsonl`.
#[derive(serde::Serialize)]
struct Record {
    file: String,
    stage: Stage,
    message: String,
    line: usize,
    col: usize,
    start: usize,
    end: usize,
    text: String,
}

#[derive(Default)]
struct Report {
    /// (path, analysis time, number of diagnostics)
    analyzed: Vec<(String, Duration, usize)>,
    not_utf8: Vec<String>,
    read_errors: Vec<(String, String)>,
    panics: Vec<(String, String)>,
    records: Vec<Record>,
    samples: HashMap<Kind, Vec<String>>,
}

pub fn run(args: Args) -> anyhow::Result<ExitCode> {
    let ws = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let root = args.root.clone().unwrap_or_else(|| ws.join("external"));
    let out_dir = args.out.clone().unwrap_or_else(|| ws.join("target/corpus"));
    anyhow::ensure!(
        root.is_dir(),
        "corpus root {} is not a directory",
        root.display()
    );

    let start = Instant::now();
    let mut report = Report::default();
    let scripts = WalkDir::new(&root)
        .sort_by_file_name()
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && is_script(e.path()));
    for entry in scripts {
        let rel = entry
            .path()
            .strip_prefix(&root)
            .unwrap()
            .display()
            .to_string();
        report.analyze_file(entry.path(), rel, &args);
    }

    let mut summary = String::new();
    report.write_summary(&mut summary, &root, &args, start.elapsed())?;
    print!("{summary}");
    report
        .write_files(&out_dir, args.stage, &summary)
        .with_context(|| format!("failed to write reports to {}", out_dir.display()))?;
    println!("\ndetailed reports: {}", out_dir.display());

    let ok = report.panics.is_empty() && report.read_errors.is_empty();
    Ok(if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn is_script(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    ext.eq_ignore_ascii_case("erb") || ext.eq_ignore_ascii_case("erh")
}

/// Runs the pipeline up to `stage` and tags each diagnostic with the stage it came from.
fn run_stage(stage: Stage, source: &str) -> Vec<(Stage, Diagnostic<()>)> {
    let mut lex = Vec::from_iter(unhandled_bom(source));
    let mut parse = Vec::new();
    match stage {
        Stage::Lex => drop(tokenize(source, &mut lex)),
        Stage::Parse => drop(Parser::new(source, &mut lex).parse(&mut parse)),
    }
    let lex = lex.into_iter().map(|d| (Stage::Lex, d));
    let parse = parse.into_iter().map(|d| (Stage::Parse, d));
    lex.chain(parse).collect()
}

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "<non-string panic payload>".to_string())
}

impl Report {
    fn analyze_file(&mut self, path: &Path, rel: String, args: &Args) {
        let source = match fs::read(path).map(String::from_utf8) {
            Ok(Ok(source)) => source,
            Ok(Err(_)) => return self.not_utf8.push(rel),
            Err(e) => return self.read_errors.push((rel, e.to_string())),
        };
        // The default panic hook still prints the panic (with its location) to stderr.
        let start = Instant::now();
        let diags = match panic::catch_unwind(|| run_stage(args.stage, &source)) {
            Ok(diags) => diags,
            Err(payload) => return self.panics.push((rel, panic_message(payload))),
        };
        self.analyzed
            .push((rel.clone(), start.elapsed(), diags.len()));

        let file = SimpleFile::new(rel.as_str(), source.as_str());
        for (stage, diag) in diags {
            let span = diag.labels.first().map_or(0..0, |l| l.range.clone());
            let loc = file.location((), span.start).ok();

            let samples = self
                .samples
                .entry((stage, diag.message.clone()))
                .or_default();
            if samples.len() < args.samples {
                samples.push(
                    term::emit_into_string(&Config::default(), &file, &diag)
                        .unwrap_or_else(|e| format!("<failed to render diagnostic: {e}>\n")),
                );
            }

            self.records.push(Record {
                file: rel.clone(),
                stage,
                message: diag.message,
                line: loc.as_ref().map_or(0, |l| l.line_number),
                col: loc.as_ref().map_or(0, |l| l.column_number),
                text: source.get(span.clone()).unwrap_or_default().to_string(),
                start: span.start,
                end: span.end,
            });
        }
    }

    /// Records grouped by kind, most frequent first.
    fn kinds(&self) -> Vec<(Kind, Vec<&Record>)> {
        self.records
            .iter()
            .into_group_map_by(|r| (r.stage, r.message.clone()))
            .into_iter()
            .sorted_by(|a, b| (Reverse(a.1.len()), &a.0).cmp(&(Reverse(b.1.len()), &b.0)))
            .collect()
    }

    fn write_summary(
        &self,
        s: &mut String,
        root: &Path,
        args: &Args,
        total: Duration,
    ) -> std::fmt::Result {
        let (analyzed, skipped) = (self.analyzed.len() + self.panics.len(), self.not_utf8.len());
        let scanned = analyzed + skipped + self.read_errors.len();
        let clean = self.analyzed.iter().filter(|f| f.2 == 0).count();
        let in_analysis: Duration = self.analyzed.iter().map(|f| f.1).sum();

        writeln!(s, "corpus: {}", root.display())?;
        writeln!(s, "stage:  {}\n", args.stage.name())?;
        writeln!(
            s,
            "files:  {scanned} scanned, {analyzed} analyzed, {skipped} skipped (not UTF-8), {} read errors",
            self.read_errors.len()
        )?;
        writeln!(
            s,
            "        {clean} clean, {} with diagnostics, {} panicked",
            self.analyzed.len() - clean,
            self.panics.len()
        )?;
        writeln!(
            s,
            "time:   {total:.2?} total ({in_analysis:.2?} in analysis)"
        )?;

        writeln!(s, "\nslowest files:")?;
        for (file, time, _) in self
            .analyzed
            .iter()
            .sorted_by_key(|f| Reverse(f.1))
            .take(args.top)
        {
            writeln!(s, "  {time:>10.2?}  {file}")?;
        }
        if !self.panics.is_empty() {
            writeln!(s, "\npanics:")?;
            for (file, msg) in &self.panics {
                writeln!(s, "  {file}\n    {msg}")?;
            }
        }
        if !self.read_errors.is_empty() {
            writeln!(s, "\nread errors:")?;
            for (file, msg) in &self.read_errors {
                writeln!(s, "  {file}: {msg}")?;
            }
        }

        let totals = self.records.iter().map(|r| r.stage).counts();
        let totals = totals
            .iter()
            .sorted()
            .map(|(st, n)| format!("{} {n}", st.name()))
            .join(" / ");
        writeln!(
            s,
            "\ndiagnostics: {}",
            if totals.is_empty() { "none" } else { &totals }
        )?;

        for ((stage, msg), records) in self.kinds() {
            let files = records.iter().map(|r| &r.file).unique().count();
            writeln!(s, "\n[{}] {msg}", stage.name())?;
            writeln!(s, "    {} occurrences in {files} files", records.len())?;
            let snippets = records.iter().map(|r| snippet(&r.text)).counts();
            let snippets = snippets
                .iter()
                .sorted_by_key(|&(text, n)| (Reverse(n), text));
            for (text, n) in snippets.clone().take(args.top) {
                writeln!(s, "    {n:>8}  {text}")?;
            }
            if snippets.len() > args.top {
                writeln!(
                    s,
                    "    ... {} more distinct snippets",
                    snippets.len() - args.top
                )?;
            }
        }
        Ok(())
    }

    fn write_files(&self, out_dir: &Path, stage: Stage, summary: &str) -> std::io::Result<()> {
        let path = |name: &str| out_dir.join(format!("{}-{name}", stage.name()));
        fs::create_dir_all(out_dir)?;
        fs::write(path("summary.txt"), summary)?;
        fs::write(
            out_dir.join("not-utf8.txt"),
            self.not_utf8
                .iter()
                .map(|f| format!("{f}\n"))
                .collect::<String>(),
        )?;

        let mut jsonl = BufWriter::new(fs::File::create(path("diagnostics.jsonl"))?);
        for record in &self.records {
            serde_json::to_writer(&mut jsonl, record)?;
            writeln!(jsonl)?;
        }
        jsonl.flush()?;

        let mut samples = BufWriter::new(fs::File::create(path("samples.txt"))?);
        for ((st, msg), records) in self.kinds() {
            writeln!(
                samples,
                "==== [{}] {msg} ({}) ====\n",
                st.name(),
                records.len()
            )?;
            for sample in &self.samples[&(st, msg.clone())] {
                writeln!(samples, "{sample}")?;
            }
        }
        samples.flush()
    }
}

/// The lexer does not handle a leading UTF-8 BOM yet and silently lexes it as an
/// identifier. Report it as a lexer diagnostic until the lexer skips or strips it
/// (i.e. the BOM is covered only by `Whitespace` tokens).
fn unhandled_bom(source: &str) -> Option<Diagnostic<()>> {
    const BOM: char = '\u{feff}';
    if !source.starts_with(BOM) {
        return None;
    }
    let line_end = source.find(['\r', '\n']).unwrap_or(source.len());
    let (tokens, spans) = tokenize(&source[..line_end], &mut Vec::new());
    let handled = tokens
        .iter()
        .zip(&spans)
        .filter(|(_, span)| span.start < BOM.len_utf8() && span.end > 0)
        .all(|(token, _)| *token == Token::Whitespace);
    (!handled).then(|| {
        Diagnostic::error()
            .with_message("UTF-8 BOM is not handled by the lexer")
            .with_label(Label::primary((), 0..BOM.len_utf8()))
    })
}

/// Short, escaped representation of a diagnostic's source text, used as a grouping key.
fn snippet(text: &str) -> String {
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
