//! `cargo xtask release <patch|minor|major|X.Y.Z>`: start a release from `dev`.
//!
//! 1. Check that `dev` is checked out, clean, not behind `origin/dev`, and has no open PR to
//!    `master`.
//! 2. Raise `version` in `clients/vscode/package.json`, and turn the `## Unreleased` section of
//!    `clients/vscode/CHANGELOG.md` into `## X.Y.Z` (leaving a new, empty `## Unreleased`).
//! 3. Commit `chore: release vX.Y.Z`, push `dev`, open the `dev` -> `master` PR and turn on
//!    auto-merge (merge commit, so `dev` and `master` keep sharing history).
//!
//! Merging the PR runs `.github/workflows/publish.yml`, which waits for approval before it
//! releases. `--no-push` stops after the commit.

use std::process::ExitCode;

use anyhow::{Context as _, Result, bail, ensure};
use xshell::{Shell, cmd};

use crate::codegen::workspace_root;

const PACKAGE_JSON: &str = "clients/vscode/package.json";
const CHANGELOG: &str = "clients/vscode/CHANGELOG.md";
const UNRELEASED: &str = "## Unreleased";

#[derive(clap::Args)]
pub struct Args {
    /// `patch`, `minor`, `major`, or an explicit version such as `0.2.0`
    bump: String,
    /// Only edit and commit: don't push, open the PR or turn on auto-merge
    #[arg(long)]
    no_push: bool,
}

pub fn run(args: Args) -> Result<ExitCode> {
    let root = workspace_root()?;
    let sh = Shell::new()?;
    sh.change_dir(&root);

    let branch = cmd!(sh, "git branch --show-current").read()?;
    ensure!(branch == "dev", "releases start from `dev` (on `{branch}`)");
    let status = cmd!(sh, "git status --porcelain").read()?;
    ensure!(
        status.is_empty(),
        "the working tree is not clean:\n{status}"
    );
    if !args.no_push {
        cmd!(sh, "git fetch --quiet origin dev").run()?;
        ensure!(
            cmd!(sh, "git merge-base --is-ancestor origin/dev HEAD")
                .quiet()
                .run()
                .is_ok(),
            "`dev` is behind `origin/dev`: pull first"
        );
        let open = cmd!(
            sh,
            "gh pr list --base master --head dev --state open --json url --jq .[].url"
        )
        .read()?;
        ensure!(
            open.is_empty(),
            "a dev -> master PR is already open: {open}"
        );
    }

    let package = sh.read_file(PACKAGE_JSON)?;
    let current = package_version(&package)?;
    let version = next_version(&current, &args.bump)?;
    let tag = format!("v{version}");
    let changelog = sh.read_file(CHANGELOG)?;
    sh.write_file(CHANGELOG, release_changelog(&changelog, &version)?)?;
    sh.write_file(
        PACKAGE_JSON,
        set_package_version(&package, &current, &version)?,
    )?;
    eprintln!("{current} -> {version}");

    let message = format!("chore: release {tag}");
    cmd!(
        sh,
        "git commit --quiet -m {message} -- {PACKAGE_JSON} {CHANGELOG}"
    )
    .run()?;
    if args.no_push {
        eprintln!("committed; push `dev` and open the PR to `master` to release");
        return Ok(ExitCode::SUCCESS);
    }

    cmd!(sh, "git push --quiet origin dev").run()?;
    let notes = cmd!(sh, "bash .github/scripts/release-notes.sh {version}").read()?;
    let title = format!("release: {tag}");
    let url = cmd!(
        sh,
        "gh pr create --base master --head dev --title {title} --body {notes}"
    )
    .read()?;
    eprintln!("{url}");
    if cmd!(sh, "gh pr merge --auto --merge {url}").run().is_err() {
        eprintln!(
            "could not turn on auto-merge (is it allowed in the repository settings?): merge the PR by hand"
        );
    }
    eprintln!("after the merge, approve the `marketplace` deployment of the Publish run");
    Ok(ExitCode::SUCCESS)
}

type Version = (u64, u64, u64);

fn parse_version(s: &str) -> Result<Version> {
    let parts = s
        .split('.')
        .map(|p| p.parse::<u64>())
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .filter(|p| p.len() == 3)
        .with_context(|| format!("`{s}` is not a version of the form X.Y.Z"))?;
    Ok((parts[0], parts[1], parts[2]))
}

/// The version after `current` for a bump of `patch`, `minor`, `major`, or an explicit version
/// (which must be newer than `current`).
pub fn next_version(current: &str, bump: &str) -> Result<String> {
    let (major, minor, patch) = parse_version(current)?;
    let next = match bump {
        "patch" => (major, minor, patch + 1),
        "minor" => (major, minor + 1, 0),
        "major" => (major + 1, 0, 0),
        explicit => {
            let next = parse_version(explicit)?;
            ensure!(
                next > (major, minor, patch),
                "{explicit} is not newer than {current}"
            );
            next
        }
    };
    Ok(format!("{}.{}.{}", next.0, next.1, next.2))
}

/// The top-level `"version"` of a `package.json`.
pub fn package_version(json: &str) -> Result<String> {
    let value: serde_json::Value = serde_json::from_str(json)?;
    value["version"]
        .as_str()
        .map(str::to_owned)
        .context("package.json has no `version`")
}

/// `json` with its `"version": "<old>"` replaced, keeping the rest of the text as it is.
pub fn set_package_version(json: &str, old: &str, new: &str) -> Result<String> {
    let from = format!("\"version\": \"{old}\"");
    ensure!(
        json.matches(&from).count() == 1,
        "expected exactly one `{from}` in package.json"
    );
    Ok(json.replacen(&from, &format!("\"version\": \"{new}\""), 1))
}

/// `changelog` with the notes under `## Unreleased` moved under a new `## <version>` heading.
pub fn release_changelog(changelog: &str, version: &str) -> Result<String> {
    let heading = format!("## {version}");
    if changelog.lines().any(|l| l == heading) {
        bail!("CHANGELOG.md already has a `{heading}` section");
    }
    let mut lines = changelog.lines();
    let mut out = String::new();
    for line in lines.by_ref() {
        out.push_str(line);
        out.push('\n');
        if line == UNRELEASED {
            break;
        }
    }
    ensure!(
        out.lines().last() == Some(UNRELEASED),
        "CHANGELOG.md has no `{UNRELEASED}` section"
    );
    let rest: Vec<&str> = lines.collect();
    let notes_end = rest
        .iter()
        .position(|l| l.starts_with("## "))
        .unwrap_or(rest.len());
    ensure!(
        rest[..notes_end].iter().any(|l| !l.trim().is_empty()),
        "the `{UNRELEASED}` section of CHANGELOG.md is empty: write the release notes first"
    );
    out.push('\n');
    out.push_str(&heading);
    out.push('\n');
    for line in rest {
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}
