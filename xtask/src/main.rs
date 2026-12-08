use clap::Parser as _;
use xtask::{codegen, corpus, dist};

/// Development tasks for erabasic-analyze.
#[derive(clap::Parser)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand)]
enum Command {
    /// Lex/parse every `.erb`/`.erh` file under each project's `ERB/` folder and summarize the diagnostics.
    Corpus(corpus::Args),
    /// Build a VSIX for one platform with the `erabasic-ls` binary bundled (into `target/dist/`).
    Dist(dist::Args),
    /// Generate `crates/ast/src/generated.rs` from `crates/ast/erabasic.ungram`.
    Codegen(codegen::Args),
}

fn main() -> anyhow::Result<std::process::ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Command::Corpus(args) => corpus::run(args),
        Command::Dist(args) => dist::run(args),
        Command::Codegen(args) => codegen::run(args),
    }
}
