use clap::Parser as _;
use xtask::corpus;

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
}

fn main() -> anyhow::Result<std::process::ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Command::Corpus(args) => corpus::run(args),
    }
}
