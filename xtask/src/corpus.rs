//! `cargo xtask corpus`: run the lexer (and optionally the parser) over a real-world
//! corpus of erabasic scripts and summarize which diagnostics show up.
//!
//! Only UTF-8 files are analyzed for now; other encodings (Shift_JIS) are counted and
//! skipped. A UTF-8 BOM is deliberately *not* stripped here: handling it is the job of
//! the lexer itself, so until then it shows up as a diagnostic.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use codespan_reporting::diagnostic::{Diagnostic, Label};
use codespan_reporting::files::{Files as _, SimpleFile};
use codespan_reporting::term::{self, Config};
use lelwel_erabasic_ym::lexer::{Token, tokenize};
use lelwel_erabasic_ym::parser::Parser;

#[derive(clap::Args)]
pub struct Args {
    /// Root directory to scan recursively [default: external/eratohotw-release]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum)]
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

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under the workspace root")
        .to_path_buf()
}

pub fn run(args: Args) -> ExitCode {
    let ws = workspace_root();
    let root = args
        .root
        .clone()
        .unwrap_or_else(|| ws.join("external"));
    let out_dir = args.out.clone().unwrap_or_else(|| ws.join("target/corpus"));

    if !root.is_dir() {
        eprintln!("error: corpus root {} is not a directory", root.display());
        return ExitCode::FAILURE;
    }

    let mut paths = Vec::new();
    collect_scripts(&root, &mut paths);
    paths.sort();

    let mut report = Report::new(args.stage, args.samples);
    let hook = install_quiet_panic_hook();
    let total_start = Instant::now();
    for path in &paths {
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .display()
            .to_string();
        report.analyze_file(path, rel);
    }
    let total = total_start.elapsed();
    panic::set_hook(hook);

    let summary = report.summary(&root, total, args.top);
    print!("{summary}");

    if let Err(e) = report.write_files(&out_dir, &summary) {
        eprintln!(
            "error: failed to write reports to {}: {e}",
            out_dir.display()
        );
        return ExitCode::FAILURE;
    }
    println!("\ndetailed reports: {}", out_dir.display());

    if report.panics.is_empty() && report.read_errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn collect_scripts(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ty) = entry.file_type() else { continue };
        if ty.is_dir() {
            collect_scripts(&path, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("erb") || e.eq_ignore_ascii_case("erh"))
        {
            out.push(path);
        }
    }
}

thread_local! {
    static PANIC_INFO: RefCell<Option<String>> = const { RefCell::new(None) };
}

type PanicHook = Box<dyn Fn(&panic::PanicHookInfo<'_>) + Sync + Send + 'static>;

/// Replaces the panic hook with one that records the message instead of printing it,
/// so panics inside the lexer/parser end up in the report. Returns the previous hook.
fn install_quiet_panic_hook() -> PanicHook {
    let prev = panic::take_hook();
    panic::set_hook(Box::new(|info| {
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "<non-string panic payload>".to_string()
        };
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        PANIC_INFO.with(|p| *p.borrow_mut() = Some(format!("{msg} (at {loc})")));
    }));
    prev
}

#[derive(Default)]
struct KindStats {
    count: usize,
    files: HashSet<usize>,
    snippets: HashMap<String, usize>,
    samples: Vec<String>,
}

struct Report {
    stage: Stage,
    max_samples: usize,

    files: Vec<String>,
    analyzed: usize,
    clean: usize,
    not_utf8: Vec<String>,
    read_errors: Vec<(String, String)>,
    panics: Vec<(String, String)>,
    timings: Vec<(Duration, usize)>,

    kinds: BTreeMap<(Stage, String), KindStats>,
    stage_totals: BTreeMap<Stage, usize>,
    jsonl: String,
}

impl Report {
    fn new(stage: Stage, max_samples: usize) -> Self {
        Self {
            stage,
            max_samples,
            files: Vec::new(),
            analyzed: 0,
            clean: 0,
            not_utf8: Vec::new(),
            read_errors: Vec::new(),
            panics: Vec::new(),
            timings: Vec::new(),
            kinds: BTreeMap::new(),
            stage_totals: BTreeMap::new(),
            jsonl: String::new(),
        }
    }

    fn analyze_file(&mut self, path: &Path, rel: String) {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.read_errors.push((rel, e.to_string()));
                return;
            }
        };
        let Ok(source) = String::from_utf8(bytes) else {
            self.not_utf8.push(rel);
            return;
        };

        let file_idx = self.files.len();
        self.files.push(rel.clone());
        self.analyzed += 1;

        let stage = self.stage;
        let start = Instant::now();
        let result = panic::catch_unwind(AssertUnwindSafe(|| {
            let mut diags = Vec::new();
            let lex_count = match stage {
                Stage::Lex => {
                    let _ = tokenize(&source, &mut diags);
                    diags.len()
                }
                Stage::Parse => {
                    let parser = Parser::new(&source, &mut diags);
                    let lex_count = diags.len();
                    let _ = parser.parse(&mut diags);
                    lex_count
                }
            };
            if let Some(bom) = unhandled_bom(&source) {
                diags.insert(0, bom);
                return (diags, lex_count + 1);
            }
            (diags, lex_count)
        }));
        self.timings.push((start.elapsed(), file_idx));

        let (diags, lex_count) = match result {
            Ok(r) => r,
            Err(_) => {
                let msg = PANIC_INFO
                    .with(|p| p.borrow_mut().take())
                    .unwrap_or_else(|| "<unknown panic>".to_string());
                self.panics.push((rel, msg));
                return;
            }
        };

        if diags.is_empty() {
            self.clean += 1;
            return;
        }

        let file = SimpleFile::new(rel.as_str(), source.as_str());
        let config = Config::default();
        for (i, diag) in diags.iter().enumerate() {
            let diag_stage = if i < lex_count {
                Stage::Lex
            } else {
                Stage::Parse
            };
            self.record(file_idx, &file, &config, diag_stage, diag);
        }
    }

    fn record(
        &mut self,
        file_idx: usize,
        file: &SimpleFile<&str, &str>,
        config: &Config,
        stage: Stage,
        diag: &Diagnostic<()>,
    ) {
        let source = *file.source();
        let span = diag.labels.first().map(|l| l.range.clone()).unwrap_or(0..0);
        let text = source.get(span.clone()).unwrap_or("");
        let (line, col) = file
            .location((), span.start)
            .map(|l| (l.line_number, l.column_number))
            .unwrap_or((0, 0));

        *self.stage_totals.entry(stage).or_default() += 1;
        let stats = self.kinds.entry((stage, diag.message.clone())).or_default();
        stats.count += 1;
        stats.files.insert(file_idx);
        *stats.snippets.entry(snippet(text)).or_default() += 1;
        if stats.samples.len() < self.max_samples {
            let rendered = term::emit_into_string(config, file, diag)
                .unwrap_or_else(|e| format!("<failed to render diagnostic: {e}>\n"));
            stats.samples.push(rendered);
        }

        let record = serde_json::json!({
            "file": file.name(),
            "stage": stage.name(),
            "message": diag.message,
            "line": line,
            "col": col,
            "start": span.start,
            "end": span.end,
            "text": text,
        });
        self.jsonl.push_str(&record.to_string());
        self.jsonl.push('\n');
    }

    fn summary(&self, root: &Path, total: Duration, top: usize) -> String {
        let mut s = String::new();
        let scanned = self.analyzed + self.not_utf8.len() + self.read_errors.len();
        let with_errors = self.analyzed - self.clean - self.panics.len();

        let _ = writeln!(s, "corpus: {}", root.display());
        let _ = writeln!(s, "stage:  {}", self.stage.name());
        let _ = writeln!(s);
        let _ = writeln!(
            s,
            "files:  {scanned} scanned, {} analyzed, {} skipped (not UTF-8), {} read errors",
            self.analyzed,
            self.not_utf8.len(),
            self.read_errors.len()
        );
        let _ = writeln!(
            s,
            "        {} clean, {with_errors} with diagnostics, {} panicked",
            self.clean,
            self.panics.len()
        );

        let analysis: Duration = self.timings.iter().map(|(d, _)| *d).sum();
        let _ = writeln!(
            s,
            "time:   {:.2?} total ({:.2?} in analysis)",
            total, analysis
        );

        let mut slowest = self.timings.clone();
        slowest.sort_by_key(|t| std::cmp::Reverse(t.0));
        let _ = writeln!(s, "\nslowest files:");
        for (d, idx) in slowest.iter().take(top) {
            let _ = writeln!(s, "  {:>10.2?}  {}", d, self.files[*idx]);
        }

        if !self.panics.is_empty() {
            let _ = writeln!(s, "\npanics:");
            for (file, msg) in &self.panics {
                let _ = writeln!(s, "  {file}\n    {msg}");
            }
        }
        if !self.read_errors.is_empty() {
            let _ = writeln!(s, "\nread errors:");
            for (file, msg) in &self.read_errors {
                let _ = writeln!(s, "  {file}: {msg}");
            }
        }

        let totals: Vec<String> = self
            .stage_totals
            .iter()
            .map(|(st, n)| format!("{} {n}", st.name()))
            .collect();
        let _ = writeln!(
            s,
            "\ndiagnostics: {}",
            if totals.is_empty() {
                "none".to_string()
            } else {
                totals.join(" / ")
            }
        );

        let mut kinds: Vec<_> = self.kinds.iter().collect();
        kinds.sort_by(|a, b| b.1.count.cmp(&a.1.count).then_with(|| a.0.cmp(b.0)));
        for ((stage, msg), stats) in kinds {
            let _ = writeln!(
                s,
                "\n[{}] {msg}\n    {} occurrences in {} files",
                stage.name(),
                stats.count,
                stats.files.len()
            );
            let mut snippets: Vec<_> = stats.snippets.iter().collect();
            snippets.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
            for (text, n) in snippets.iter().take(top) {
                let _ = writeln!(s, "    {n:>8}  {text}");
            }
            if snippets.len() > top {
                let _ = writeln!(s, "    ... {} more distinct snippets", snippets.len() - top);
            }
        }
        s
    }

    fn write_files(&self, out_dir: &Path, summary: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(out_dir)?;
        let stage = self.stage.name();

        std::fs::write(out_dir.join(format!("{stage}-summary.txt")), summary)?;
        std::fs::write(
            out_dir.join(format!("{stage}-diagnostics.jsonl")),
            &self.jsonl,
        )?;

        let mut samples = std::fs::File::create(out_dir.join(format!("{stage}-samples.txt")))?;
        let mut kinds: Vec<_> = self.kinds.iter().collect();
        kinds.sort_by(|a, b| b.1.count.cmp(&a.1.count).then_with(|| a.0.cmp(b.0)));
        for ((st, msg), stats) in kinds {
            writeln!(
                samples,
                "==== [{}] {msg} ({}) ====\n",
                st.name(),
                stats.count
            )?;
            for sample in &stats.samples {
                writeln!(samples, "{sample}")?;
            }
        }

        let mut skipped = String::new();
        for f in &self.not_utf8 {
            let _ = writeln!(skipped, "{f}");
        }
        std::fs::write(out_dir.join("not-utf8.txt"), skipped)?;
        Ok(())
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
