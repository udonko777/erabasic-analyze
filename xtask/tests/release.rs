use xtask::release::{next_version, package_version, release_changelog, set_package_version};

#[test]
fn bumps() {
    assert_eq!(next_version("0.1.9", "patch").unwrap(), "0.1.10");
    assert_eq!(next_version("0.1.9", "minor").unwrap(), "0.2.0");
    assert_eq!(next_version("0.1.9", "major").unwrap(), "1.0.0");
    assert_eq!(next_version("0.1.9", "0.3.0").unwrap(), "0.3.0");
    assert!(next_version("0.1.9", "0.1.9").is_err());
    assert!(next_version("0.1.9", "0.1.8").is_err());
    assert!(next_version("0.1.9", "pach").is_err());
    assert!(next_version("0.1.9", "1.0").is_err());
}

#[test]
fn package_json_version() {
    let json = "{\n  \"name\": \"x\",\n  \"version\": \"0.1.5\",\n  \"devDependencies\": {}\n}\n";
    assert_eq!(package_version(json).unwrap(), "0.1.5");
    assert_eq!(
        set_package_version(json, "0.1.5", "0.1.6").unwrap(),
        json.replace("0.1.5", "0.1.6")
    );
}

#[test]
fn changelog_moves_unreleased_notes() {
    let before = "# Changelog\n\n## Unreleased\n\n### 修正\n\n- a\n\n## 0.1.5\n\n- b\n";
    let after = "# Changelog\n\n## Unreleased\n\n## 0.1.6\n\n### 修正\n\n- a\n\n## 0.1.5\n\n- b\n";
    assert_eq!(release_changelog(before, "0.1.6").unwrap(), after);
}

#[test]
fn changelog_rejects_empty_or_duplicate() {
    let empty = "# Changelog\n\n## Unreleased\n\n\n## 0.1.5\n\n- b\n";
    assert!(release_changelog(empty, "0.1.6").is_err());
    let notes = "## Unreleased\n\n- a\n\n## 0.1.5\n\n- b\n";
    assert!(release_changelog(notes, "0.1.5").is_err());
    assert!(release_changelog("# Changelog\n", "0.1.6").is_err());
}
