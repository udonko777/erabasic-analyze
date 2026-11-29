//! `cargo xtask dist`: build a platform-specific VSIX with `erabasic-ls` bundled.
//!
//! 1. `cargo build --release` the language server (for `--target`'s Rust triple if given).
//! 2. Stage the binary into `clients/vscode/server/` and the license files next to the manifest
//!    (all gitignored; `.vscodeignore` is an allowlist that picks them up), and generate the
//!    license texts of the linked crates into `server/THIRD-PARTY-LICENSES.txt` with
//!    `cargo about` (config and template: `xtask/about/`).
//! 3. `pnpm install --frozen-lockfile` + `pnpm build` in `clients/`. The build also writes the
//!    license texts of the bundled npm packages to `dist/THIRD-PARTY-LICENSES.txt`.
//! 4. `vsce package --target <platform>` into `target/dist/erabasic-analyze-<platform>.vsix`.
//!
//! Cross-compiling needs the Rust target and a suitable linker installed; the intended way to
//! get other platforms is to run this on a native CI runner for each.

use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

use anyhow::{Context as _, bail};

#[derive(clap::Args)]
pub struct Args {
    /// VS Code platform to package for [default: the host platform]
    #[arg(long, value_enum)]
    target: Option<Platform>,
}

/// A VS Code platform target (`vsce package --target`) we can build a server for.
#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Platform {
    Win32X64,
    Win32Arm64,
    LinuxX64,
    LinuxArm64,
    DarwinX64,
    DarwinArm64,
}

impl Platform {
    fn host() -> anyhow::Result<Self> {
        use std::env::consts::{ARCH, OS};
        Ok(match (OS, ARCH) {
            ("windows", "x86_64") => Self::Win32X64,
            ("windows", "aarch64") => Self::Win32Arm64,
            ("linux", "x86_64") => Self::LinuxX64,
            ("linux", "aarch64") => Self::LinuxArm64,
            ("macos", "x86_64") => Self::DarwinX64,
            ("macos", "aarch64") => Self::DarwinArm64,
            _ => bail!("unsupported host platform {OS}-{ARCH}; pass --target explicitly"),
        })
    }

    /// The name `vsce` and the Marketplace use.
    fn vscode_name(self) -> &'static str {
        match self {
            Self::Win32X64 => "win32-x64",
            Self::Win32Arm64 => "win32-arm64",
            Self::LinuxX64 => "linux-x64",
            Self::LinuxArm64 => "linux-arm64",
            Self::DarwinX64 => "darwin-x64",
            Self::DarwinArm64 => "darwin-arm64",
        }
    }

    fn rust_triple(self) -> &'static str {
        match self {
            Self::Win32X64 => "x86_64-pc-windows-msvc",
            Self::Win32Arm64 => "aarch64-pc-windows-msvc",
            Self::LinuxX64 => "x86_64-unknown-linux-gnu",
            Self::LinuxArm64 => "aarch64-unknown-linux-gnu",
            Self::DarwinX64 => "x86_64-apple-darwin",
            Self::DarwinArm64 => "aarch64-apple-darwin",
        }
    }

    fn server_exe(self) -> &'static str {
        match self {
            Self::Win32X64 | Self::Win32Arm64 => "erabasic-ls.exe",
            _ => "erabasic-ls",
        }
    }
}

/// Files copied from the repository root into the extension so they ship in the VSIX.
const LICENSE_FILES: &[&str] = &[
    "LICENSE-MIT.txt",
    "LICENSE-APACHE.txt",
    "THIRD-PARTY-NOTICES.txt",
];

pub fn run(args: Args) -> anyhow::Result<ExitCode> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("xtask has no parent directory")?
        .to_path_buf();
    let clients = root.join("clients");
    let extension = clients.join("vscode");
    let platform = match args.target {
        Some(platform) => platform,
        None => Platform::host()?,
    };

    // 1. Language server.
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cargo.current_dir(&root).args([
        "build",
        "--release",
        "--package",
        "ide",
        "--bin",
        "erabasic-ls",
    ]);
    let release_dir = if args.target.is_some() {
        cargo.args(["--target", platform.rust_triple()]);
        root.join("target")
            .join(platform.rust_triple())
            .join("release")
    } else {
        root.join("target").join("release")
    };
    run_command(&mut cargo)?;

    // 2. Stage into the extension directory. `server/` is recreated so a binary for another
    // platform from an earlier run cannot end up in this package.
    let server_dir = extension.join("server");
    if server_dir.exists() {
        fs::remove_dir_all(&server_dir)
            .with_context(|| format!("removing {}", server_dir.display()))?;
    }
    fs::create_dir_all(&server_dir)?;
    copy(
        &release_dir.join(platform.server_exe()),
        &server_dir.join(platform.server_exe()),
    )?;
    for name in LICENSE_FILES {
        copy(&root.join(name), &extension.join(name))?;
    }
    // License texts of the crates linked into the server (the npm side is written by tsdown's
    // license plugin during `pnpm build`).
    run_command(
        Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
            .current_dir(&root)
            .args(["about", "generate", "xtask/about/about.hbs", "--config", "xtask/about/about.toml"])
            .args(["--manifest-path", "crates/ide/Cargo.toml", "--output-file"])
            .arg(server_dir.join("THIRD-PARTY-LICENSES.txt")),
    )
    .context("generating Rust license texts (install with `cargo install --locked cargo-about --features cli`)")?;

    // 3. Extension bundle.
    run_command(pnpm(&clients).args(["install", "--frozen-lockfile"]))?;
    run_command(pnpm(&clients).arg("build"))?;

    // 4. VSIX.
    let dist_dir = root.join("target").join("dist");
    fs::create_dir_all(&dist_dir)?;
    let vsix = dist_dir.join(format!("erabasic-analyze-{}.vsix", platform.vscode_name()));
    run_command(
        pnpm(&extension)
            .args(["exec", "vsce", "package"])
            .args([
                // The extension is bundled by tsdown, so node_modules must not be collected
                // (vsce's dependency walk also does not understand pnpm's layout).
                "--no-dependencies",
                // The license is shipped as LICENSE-MIT.txt / LICENSE-APACHE.txt, which vsce does not
                // recognize as a LICENSE file.
                "--skip-license",
                "--target",
                platform.vscode_name(),
                "--out",
            ])
            .arg(&vsix),
    )?;

    println!("wrote {}", vsix.display());
    Ok(ExitCode::SUCCESS)
}

fn pnpm(dir: &Path) -> Command {
    // On Windows pnpm 12 is a native `pnpm.exe`, which `Command` finds as `pnpm`; an older
    // npm-installed pnpm is a `.cmd` shim, which it only finds with the extension spelled out.
    let program = if cfg!(windows) && !on_path("pnpm.exe") {
        "pnpm.cmd"
    } else {
        "pnpm"
    };
    let mut command = Command::new(program);
    command.current_dir(dir);
    command
}

fn on_path(file: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(file).is_file()))
}

fn run_command(command: &mut Command) -> anyhow::Result<()> {
    let status = command
        .status()
        .with_context(|| format!("failed to start {command:?}"))?;
    if !status.success() {
        bail!("{command:?} exited with {status}");
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> anyhow::Result<()> {
    fs::copy(from, to)
        .with_context(|| format!("copying {} to {}", from.display(), to.display()))?;
    Ok(())
}
