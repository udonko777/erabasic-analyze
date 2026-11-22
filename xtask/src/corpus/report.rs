//! Collecting per-file results and grouping diagnostics by kind.

use std::any::Any;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::time::{Duration, Instant};

use codespan_reporting::diagnostic::Diagnostic;
use codespan_reporting::files::SimpleFile;
use codespan_reporting::term;
use erabasic_analyze::SourceEncoding;
use itertools::Itertools as _;

use super::analyze::{Kind, Record, Stage};

/// What happened to one scanned file.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The pipeline ran to completion.
    Analyzed {
        time: Duration,
        diagnostics: usize,
    },
    ReadError(String),
    /// The pipeline panicked; holds the panic message.
    Panicked(String),
}

/// How a file's bytes were decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decoding {
    pub encoding: SourceEncoding,
    pub bom: bool,
    /// Malformed sequences were replaced with U+FFFD.
    pub had_errors: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FileResult {
    pub path: String,
    /// `None` if the file could not be read.
    pub decoding: Option<Decoding>,
    pub outcome: Outcome,
}

/// File counts by [`Outcome`].
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub scanned: usize,
    pub clean: usize,
    pub with_diagnostics: usize,
    pub panicked: usize,
    pub read_errors: usize,
    pub utf8: usize,
    pub utf16: usize,
    pub shift_jis: usize,
    pub with_bom: usize,
    pub with_decode_errors: usize,
}

impl Counts {
    /// Files the pipeline was run on, including the ones it panicked on.
    pub fn analyzed(&self) -> usize {
        self.clean + self.with_diagnostics + self.panicked
    }
}

/// All records of one [`Kind`], plus the rendered samples kept for it.
pub struct KindStats<'a> {
    pub kind: &'a Kind,
    pub records: Vec<&'a Record>,
    pub samples: &'a [String],
}

impl KindStats<'_> {
    /// Number of distinct files this kind occurs in.
    pub fn files(&self) -> usize {
        self.records.iter().map(|r| &r.file).unique().count()
    }
}

pub struct Report {
    max_samples: usize,
    files: Vec<FileResult>,
    records: Vec<Record>,
    samples: HashMap<Kind, Vec<String>>,
}

impl Report {
    /// `max_samples` is the number of rendered diagnostics kept per kind.
    pub fn new(max_samples: usize) -> Self {
        Self {
            max_samples,
            files: Vec::new(),
            records: Vec::new(),
            samples: HashMap::new(),
        }
    }

    /// Runs `diagnose` on the file's `contents` (as read by `fs::read`) and records the result.
    /// A panic in `diagnose` is caught and recorded as [`Outcome::Panicked`].
    pub fn add(
        &mut self,
        path: String,
        contents: io::Result<Vec<u8>>,
        diagnose: impl FnOnce(&str) -> Vec<(Stage, Diagnostic<()>)>,
    ) {
        let (decoding, outcome) = match contents {
            Ok(bytes) => {
                let decoded = erabasic_analyze::decode(bytes);
                let decoding = Decoding {
                    encoding: decoded.encoding,
                    bom: decoded.bom_len > 0,
                    had_errors: decoded.had_errors,
                };
                let outcome = self.analyze(&path, &decoded.text, diagnose);
                (Some(decoding), outcome)
            }
            Err(e) => (None, Outcome::ReadError(e.to_string())),
        };
        self.files.push(FileResult {
            path,
            decoding,
            outcome,
        });
    }

    fn analyze(
        &mut self,
        path: &str,
        source: &str,
        diagnose: impl FnOnce(&str) -> Vec<(Stage, Diagnostic<()>)>,
    ) -> Outcome {
        // The default panic hook still prints the panic (with its location) to stderr.
        let start = Instant::now();
        let diags = match panic::catch_unwind(AssertUnwindSafe(|| diagnose(source))) {
            Ok(diags) => diags,
            Err(payload) => return Outcome::Panicked(panic_message(payload)),
        };
        let time = start.elapsed();

        let file = SimpleFile::new(path, source);
        for (stage, diag) in &diags {
            let record = Record::new(&file, *stage, diag);
            let samples = self.samples.entry(record.kind.clone()).or_default();
            if samples.len() < self.max_samples {
                samples.push(
                    term::emit_into_string(&term::Config::default(), &file, diag)
                        .unwrap_or_else(|e| format!("<failed to render diagnostic: {e}>\n")),
                );
            }
            self.records.push(record);
        }
        Outcome::Analyzed {
            time,
            diagnostics: diags.len(),
        }
    }

    pub fn files(&self) -> &[FileResult] {
        &self.files
    }

    pub fn records(&self) -> &[Record] {
        &self.records
    }

    pub fn counts(&self) -> Counts {
        let mut c = Counts {
            scanned: self.files.len(),
            ..Counts::default()
        };
        for f in &self.files {
            match f.outcome {
                Outcome::Analyzed { diagnostics: 0, .. } => c.clean += 1,
                Outcome::Analyzed { .. } => c.with_diagnostics += 1,
                Outcome::Panicked(_) => c.panicked += 1,
                Outcome::ReadError(_) => c.read_errors += 1,
            }
            if let Some(d) = f.decoding {
                match d.encoding {
                    SourceEncoding::Utf8 => c.utf8 += 1,
                    SourceEncoding::Utf16Le | SourceEncoding::Utf16Be => c.utf16 += 1,
                    SourceEncoding::ShiftJis => c.shift_jis += 1,
                }
                c.with_bom += usize::from(d.bom);
                c.with_decode_errors += usize::from(d.had_errors);
            }
        }
        c
    }

    /// The run counts as failed if any file could not be read or made the pipeline panic.
    pub fn is_ok(&self) -> bool {
        let c = self.counts();
        c.panicked == 0 && c.read_errors == 0
    }

    /// `(path, analysis time, number of diagnostics)` of every analyzed file.
    pub fn analyzed(&self) -> impl Iterator<Item = (&str, Duration, usize)> {
        self.files.iter().filter_map(|f| match f.outcome {
            Outcome::Analyzed { time, diagnostics } => Some((f.path.as_str(), time, diagnostics)),
            _ => None,
        })
    }

    /// `(path, panic message)`
    pub fn panics(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files.iter().filter_map(|f| match &f.outcome {
            Outcome::Panicked(msg) => Some((f.path.as_str(), msg.as_str())),
            _ => None,
        })
    }

    /// `(path, error message)`
    pub fn read_errors(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files.iter().filter_map(|f| match &f.outcome {
            Outcome::ReadError(msg) => Some((f.path.as_str(), msg.as_str())),
            _ => None,
        })
    }

    /// `(path, decoding)` of every file that could be read.
    pub fn decodings(&self) -> impl Iterator<Item = (&str, Decoding)> {
        self.files
            .iter()
            .filter_map(|f| Some((f.path.as_str(), f.decoding?)))
    }

    /// Records grouped by kind, most frequent first (ties broken by kind).
    pub fn kinds(&self) -> Vec<KindStats<'_>> {
        self.records
            .iter()
            .into_group_map_by(|r| &r.kind)
            .into_iter()
            .map(|(kind, records)| KindStats {
                kind,
                records,
                samples: self
                    .samples
                    .get(kind)
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
            })
            .sorted_by_key(|k| (Reverse(k.records.len()), k.kind))
            .collect()
    }
}

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "<non-string panic payload>".to_string())
}
