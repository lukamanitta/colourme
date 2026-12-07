use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "colourme_output_test_{}_{}_{}",
            prefix,
            std::process::id(),
            counter
        ));
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn colourme() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_colourme"));
    command
        .env_remove("COMPLETE")
        .env_remove("COLOURME_CONFIG")
        .env_remove("COLOURME_SCHEMES_DIR")
        .env_remove("XDG_CONFIG_HOME");
    command
}

fn run(command: &mut Command) -> Output {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "command failed: {}\nstderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

struct Fixture {
    schemes: PathBuf,
    config: PathBuf,
    destination: PathBuf,
}

fn render_fixture(dir: &Path) -> Fixture {
    let schemes = dir.join("schemes");
    fs::create_dir(&schemes).unwrap();
    fs::write(
        schemes.join("Gruvbox.toml"),
        "[colors]\nprimary = '#FF0000'\n",
    )
    .unwrap();

    let template = dir.join("template.txt");
    fs::write(&template, "{{hex:colors.primary}}").unwrap();

    let destination = dir.join("out.txt");
    let config = dir.join("config.toml");
    fs::write(
        &config,
        format!(
            "[entry]\ntemplate = \"{}\"\ndestination = \"{}\"\npost_hook = \"echo hook-output\"\n",
            template.display(),
            destination.display()
        ),
    )
    .unwrap();

    Fixture {
        schemes,
        config,
        destination,
    }
}

#[test]
fn list_writes_only_scheme_names_to_stdout() {
    let dir = TempDir::new("list");
    fs::write(dir.path().join("Gruvbox.toml"), "").unwrap();
    fs::write(dir.path().join("Catppuccin.toml"), "").unwrap();
    fs::write(dir.path().join("_template.toml"), "").unwrap();

    let output = run(colourme().args(["--list", "--schemes-dir"]).arg(dir.path()));

    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Catppuccin\nGruvbox\n"
    );
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
}

#[test]
fn dry_run_progress_goes_to_stderr_and_stdout_stays_empty() {
    let dir = TempDir::new("dry-run");
    let fixture = render_fixture(dir.path());

    let output = run(colourme()
        .arg("--config")
        .arg(&fixture.config)
        .arg("--schemes-dir")
        .arg(&fixture.schemes)
        .arg("--dry-run")
        .arg("Gruvbox"));

    assert!(
        output.stdout.is_empty(),
        "stdout: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("[entry] would write"), "stderr: {stderr}");
    assert!(
        stderr.contains("[entry] would run post-hook"),
        "stderr: {stderr}"
    );
    assert!(!fixture.destination.exists());
}

#[test]
fn quiet_suppresses_progress_but_not_errors() {
    let dir = TempDir::new("quiet");
    let fixture = render_fixture(dir.path());

    let output = run(colourme()
        .arg("--config")
        .arg(&fixture.config)
        .arg("--schemes-dir")
        .arg(&fixture.schemes)
        .arg("--dry-run")
        .arg("--quiet")
        .arg("Gruvbox"));
    assert!(output.stdout.is_empty());
    assert!(
        output.stderr.is_empty(),
        "stderr: {:?}",
        String::from_utf8_lossy(&output.stderr)
    );

    let output = colourme()
        .arg("--config")
        .arg(&fixture.config)
        .arg("--schemes-dir")
        .arg(&fixture.schemes)
        .arg("--quiet")
        .arg("Missing")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("Scheme 'Missing' not found"),
        "stderr: {stderr}"
    );
}

#[test]
fn hook_stdout_never_reaches_stdout() {
    let dir = TempDir::new("hook-output");
    let fixture = render_fixture(dir.path());

    let output = run(colourme()
        .arg("--config")
        .arg(&fixture.config)
        .arg("--schemes-dir")
        .arg(&fixture.schemes)
        .arg("Gruvbox"));
    assert!(
        output.stdout.is_empty(),
        "stdout: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        !stderr.lines().any(|line| line == "hook-output"),
        "hook stdout leaked without --verbose: {stderr}"
    );

    let output = run(colourme()
        .arg("--config")
        .arg(&fixture.config)
        .arg("--schemes-dir")
        .arg(&fixture.schemes)
        .arg("--verbose")
        .arg("Gruvbox"));
    assert!(
        output.stdout.is_empty(),
        "stdout: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.lines().any(|line| line == "hook-output"),
        "verbose hook stdout should be relayed to stderr: {stderr}"
    );
}
