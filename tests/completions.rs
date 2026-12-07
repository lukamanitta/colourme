use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn unique_temp_dir(prefix: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!(
        "colourme_{}_{}_{}",
        prefix,
        std::process::id(),
        counter
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn registration(shell: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_colourme"))
        .env("COMPLETE", shell)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{shell} registration failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn complete(shell: &str, schemes_dir: Option<&Path>, words: &[&OsStr], index: usize) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_colourme"));
    command
        .env("COMPLETE", shell)
        .env("_CLAP_IFS", "\n")
        .env("_CLAP_COMPLETE_INDEX", index.to_string())
        .env_remove("COLOURME_SCHEMES_DIR")
        .args(["--"])
        .args(words);

    if let Some(dir) = schemes_dir {
        command.env("COLOURME_SCHEMES_DIR", dir);
    }

    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{shell} completion failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn registration_scripts_are_emitted_for_supported_shells() {
    for shell in ["bash", "zsh", "fish"] {
        let script = registration(shell);
        assert!(!script.is_empty(), "{shell} registration is empty");
        assert!(
            script.contains("colourme"),
            "{shell} registration does not mention colourme"
        );
    }
}

#[test]
fn scheme_names_are_completed_for_supported_shells() {
    let dir = unique_temp_dir("completions");
    fs::write(dir.join("Gruvbox.toml"), "").unwrap();
    fs::write(dir.join("Catppuccin.toml"), "").unwrap();
    fs::write(dir.join("_template.toml"), "").unwrap();

    let words = [OsStr::new("colourme"), OsStr::new("Gr")];
    for shell in ["bash", "zsh", "fish"] {
        let stdout = complete(shell, Some(&dir), &words, 1);
        assert_eq!(stdout.trim(), "Gruvbox", "{shell}");
    }

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn flags_are_completed_only_after_a_dash() {
    let dir = unique_temp_dir("completions-flags");
    fs::write(dir.join("Gruvbox.toml"), "").unwrap();

    let empty = [OsStr::new("colourme"), OsStr::new("")];
    let stdout = complete("bash", Some(&dir), &empty, 1);
    assert!(stdout.contains("Gruvbox"), "schemes should still complete");
    assert!(
        !stdout.lines().any(|line| line.starts_with('-')),
        "flags should stay hidden for an empty word: {stdout:?}"
    );

    let dash = [OsStr::new("colourme"), OsStr::new("--")];
    let stdout = complete("bash", None, &dash, 1);
    assert!(
        stdout.lines().any(|line| line == "--schemes-dir"),
        "flags should complete after a dash: {stdout:?}"
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn schemes_dir_flag_is_used_for_completion() {
    let dir = unique_temp_dir("completions-flag");
    fs::write(dir.join("Gruvbox.toml"), "").unwrap();

    let env_dir = unique_temp_dir("completions-env");
    fs::write(env_dir.join("Green.toml"), "").unwrap();

    let dir_arg = dir.to_str().unwrap();
    let words = [
        OsStr::new("colourme"),
        OsStr::new("--schemes-dir"),
        OsStr::new(dir_arg),
        OsStr::new("Gr"),
    ];
    // The flag should win over COLOURME_SCHEMES_DIR, as it does for a normal run.
    let stdout = complete("bash", Some(&env_dir), &words, 3);

    assert_eq!(stdout.trim(), "Gruvbox");

    fs::remove_dir_all(&dir).ok();
    fs::remove_dir_all(&env_dir).ok();
}
