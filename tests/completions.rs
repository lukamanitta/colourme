use std::process::Command;

#[test]
fn completions_exit_successfully_for_bash_zsh_and_fish() {
    for shell in ["bash", "zsh", "fish"] {
        let output = Command::new(env!("CARGO_BIN_EXE_colourme"))
            .args(["--completions", shell])
            .output()
            .unwrap();

        assert!(output.status.success(), "{shell} exited with failure");
        assert!(!output.stdout.is_empty(), "{shell} produced no script");
    }
}
