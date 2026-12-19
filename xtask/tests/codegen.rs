use xtask::codegen::{OUT_PATH, UNGRAM_PATH, generate, workspace_root};

/// `generated.rs` must be what `cargo xtask codegen` writes for the current grammar and codegen.
#[test]
fn generated_is_up_to_date() {
    let root = workspace_root().unwrap();
    let ungram = std::fs::read_to_string(root.join(UNGRAM_PATH)).unwrap();
    let expected = generate(&ungram).unwrap();
    let actual = std::fs::read_to_string(root.join(OUT_PATH)).unwrap();
    // Not `assert_eq!`: printing both files would bury the message.
    assert!(
        actual == expected,
        "{OUT_PATH} is out of date: run `cargo xtask codegen`"
    );
}
