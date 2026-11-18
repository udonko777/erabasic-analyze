//! `cargo xtask corpus`: run the lexer (and optionally the parser) over a real-world
//! corpus of erabasic scripts and summarize which diagnostics show up.
//!
//! Only UTF-8 files are analyzed for now; other encodings (e.g. Shift_JIS) are counted and
//! skipped. Each direct subdirectory of the root is one project, and only the scripts under
//! its `ERB/` folder are analyzed: projects also ship `.erb` files as documentation or
//! patches elsewhere, which are not necessarily valid erabasic and only add noise.
//!
//! A UTF-8 BOM is deliberately *not* stripped here: handling it is the job of
//! the lexer itself, so until then it shows up as a diagnostic.
//!
//! - [`analyze`]: running the pipeline on one source and describing its diagnostics.
//! - [`report`]: collecting per-file results and grouping diagnostics by kind.
//! - [`render`]: the printed summary and the files written to the output directory.

pub mod analyze;
pub mod render;
pub mod report;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use anyhow::Context as _;
use walkdir::WalkDir;

use analyze::{Stage, diagnose, is_script};
use render::Summary;
use report::Report;

#[derive(clap::Args)]
pub struct Args {
    /// Directory whose subdirectories are the projects to scan; only each project's
    /// `ERB/` folder is analyzed [default: external]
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

/// [`Args`] with defaults filled in and validated.
pub struct Config {
    pub root: PathBuf,
    pub out_dir: PathBuf,
    pub stage: Stage,
    pub samples: usize,
    pub top: usize,
}

impl Args {
    pub fn resolve(self) -> anyhow::Result<Config> {
        let ws = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask is a workspace member");
        let root = self.root.unwrap_or_else(|| ws.join("external"));
        anyhow::ensure!(
            root.is_dir(),
            "corpus root {} is not a directory",
            root.display()
        );
        Ok(Config {
            root,
            out_dir: self.out.unwrap_or_else(|| ws.join("target/corpus")),
            stage: self.stage,
            samples: self.samples,
            top: self.top,
        })
    }
}

pub fn run(args: Args) -> anyhow::Result<ExitCode> {
    let cfg = args.resolve()?;

    let start = Instant::now();
    let mut report = Report::new(cfg.samples);
    for path in scripts(&cfg.root) {
        let rel = path.strip_prefix(&cfg.root).unwrap().display().to_string();
        report.add(rel, fs::read(&path), |source| diagnose(cfg.stage, source));
    }
    let total = start.elapsed();

    let kinds = report.kinds();
    let summary = Summary {
        root: &cfg.root,
        stage: cfg.stage,
        top: cfg.top,
        total,
        report: &report,
        kinds: &kinds,
    }
    .to_string();
    print!("{summary}");
    render::write_files(&cfg.out_dir, cfg.stage, &summary, &report, &kinds)
        .with_context(|| format!("failed to write reports to {}", cfg.out_dir.display()))?;
    println!("\ndetailed reports: {}", cfg.out_dir.display());

    Ok(if report.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Every `.erb`/`.erh` file under `<project>/ERB/` for each project directly under
/// `root`, in a stable order. Projects without an `ERB/` folder are reported and skipped.
fn scripts(root: &Path) -> impl Iterator<Item = PathBuf> {
    WalkDir::new(root)
        .min_depth(1)
        .max_depth(1)
        .sort_by_file_name()
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_dir())
        .filter_map(|project| {
            let erb = project.path().join("ERB");
            if erb.is_dir() {
                Some(erb)
            } else {
                eprintln!(
                    "warning: {} has no ERB/ folder; skipped",
                    project.path().display()
                );
                None
            }
        })
        .flat_map(|erb| {
            WalkDir::new(erb)
                .sort_by_file_name()
                .into_iter()
                .filter_map(Result::ok)
                .filter(|e| e.file_type().is_file() && is_script(e.path()))
                .map(walkdir::DirEntry::into_path)
        })
}
