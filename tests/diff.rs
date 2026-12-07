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
            "colourme_diff_test_{}_{}_{}",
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

/// Build a one-entry config. `template` is rendered for every entry; the
/// destination may or may not exist.
fn fixture(dir: &Path, template: &str, hook: Option<&Path>) -> Fixture {
    let schemes = dir.join("schemes");
    fs::create_dir(&schemes).unwrap();
    fs::write(
        schemes.join("Gruvbox.toml"),
        "[colors]\nprimary = '#FF0000'\n",
    )
    .unwrap();

    let template_path = dir.join("template.txt");
    fs::write(&template_path, template).unwrap();

    let destination = dir.join("out.txt");
    let config = dir.join("config.toml");
    let post_hook = hook
        .map(|sentinel| format!("post_hook = \"touch {}\"\n", sentinel.display()))
        .unwrap_or_default();
    fs::write(
        &config,
        format!(
            "[entry]\ntemplate = \"{}\"\ndestination = \"{}\"\n{}",
            template_path.display(),
            destination.display(),
            post_hook
        ),
    )
    .unwrap();

    Fixture {
        schemes,
        config,
        destination,
    }
}

fn diff(fixture: &Fixture) -> Command {
    let mut command = colourme();
    command
        .arg("--config")
        .arg(&fixture.config)
        .arg("--schemes-dir")
        .arg(&fixture.schemes)
        .arg("--diff");
    command
}

#[test]
fn changed_line_shows_removal_and_addition_on_stdout() {
    let dir = TempDir::new("changed");
    let fixture = fixture(dir.path(), "new\n", None);
    fs::write(&fixture.destination, "old\n").unwrap();

    let output = run(diff(&fixture).arg("Gruvbox"));

    let stdout = String::from_utf8(output.stdout).unwrap();
    let label = fixture
        .destination
        .display()
        .to_string()
        .trim_start_matches('/')
        .to_string();
    assert!(stdout.contains("-old"), "stdout: {stdout}");
    assert!(stdout.contains("+new"), "stdout: {stdout}");
    assert!(
        stdout.contains(&format!("--- a/{}", label)),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains(&format!("+++ b/{}", label)),
        "stdout: {stdout}"
    );
    assert_eq!(fs::read_to_string(&fixture.destination).unwrap(), "old\n");
}

#[test]
fn missing_destination_shows_additions_only() {
    let dir = TempDir::new("missing");
    let fixture = fixture(dir.path(), "new\n", None);

    let output = run(diff(&fixture).arg("Gruvbox"));

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("--- /dev/null"), "stdout: {stdout}");
    assert!(stdout.contains("+new"), "stdout: {stdout}");
    assert!(
        !stdout
            .lines()
            .any(|line| line.starts_with('-') && !line.starts_with("---")),
        "missing destination must not show removals: {stdout}"
    );
    assert!(!fixture.destination.exists());
}

#[test]
fn diff_writes_no_file_and_runs_no_hook() {
    let dir = TempDir::new("no-write");
    let sentinel = dir.path().join("sentinel");
    let fixture = fixture(dir.path(), "new\n", Some(&sentinel));

    let output = run(diff(&fixture).arg("Gruvbox"));

    assert!(!fixture.destination.exists(), "diff must not write output");
    assert!(!sentinel.exists(), "diff must not run post-hooks");
    assert!(
        String::from_utf8(output.stdout).unwrap().contains("+new"),
        "diff data must still print"
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("[entry] would write"), "stderr: {stderr}");
}

#[test]
fn diff_implies_dry_run_without_the_dry_run_flag() {
    let dir = TempDir::new("implies-dry-run");
    let sentinel = dir.path().join("sentinel");
    let fixture = fixture(dir.path(), "new\n", Some(&sentinel));

    let output = run(colourme()
        .arg("--config")
        .arg(&fixture.config)
        .arg("--schemes-dir")
        .arg(&fixture.schemes)
        .arg("--diff")
        .arg("Gruvbox"));

    assert!(!fixture.destination.exists());
    assert!(!sentinel.exists());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("[entry] would write"), "stderr: {stderr}");
    assert!(
        stderr.contains("[entry] would run post-hook"),
        "stderr: {stderr}"
    );
}

#[test]
fn plain_dry_run_still_leaves_stdout_empty() {
    let dir = TempDir::new("plain-dry-run");
    let fixture = fixture(dir.path(), "new\n", None);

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
}

#[test]
fn quiet_does_not_suppress_the_diff() {
    let dir = TempDir::new("quiet");
    let fixture = fixture(dir.path(), "new\n", None);

    let output = run(diff(&fixture).arg("--quiet").arg("Gruvbox"));

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("+new"), "stdout: {stdout}");
    assert!(
        output.stderr.is_empty(),
        "stderr: {:?}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn non_utf8_destination_falls_back_to_new_file_with_warning() {
    let dir = TempDir::new("non-utf8");
    let fixture = fixture(dir.path(), "new\n", None);
    fs::write(&fixture.destination, [0xff, 0xfe, 0x00]).unwrap();

    let output = run(diff(&fixture).arg("Gruvbox"));

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("--- /dev/null"), "stdout: {stdout}");
    assert!(stdout.contains("+new"), "stdout: {stdout}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("not valid UTF-8"), "stderr: {stderr}");
    assert_eq!(
        fs::read(&fixture.destination).unwrap(),
        [0xff, 0xfe, 0x00],
        "diff must not rewrite the destination"
    );
}

#[test]
fn multiple_entries_print_diffs_in_processing_order() {
    let dir = TempDir::new("multiple");
    let schemes = dir.path().join("schemes");
    fs::create_dir(&schemes).unwrap();
    fs::write(
        schemes.join("Gruvbox.toml"),
        "[colors]\nprimary = '#FF0000'\n",
    )
    .unwrap();

    let template = dir.path().join("template.txt");
    fs::write(&template, "new\n").unwrap();

    let first = dir.path().join("first.txt");
    let second = dir.path().join("second.txt");
    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "[first]\ntemplate = \"{template}\"\ndestination = \"{first}\"\n\n\
             [second]\ntemplate = \"{template}\"\ndestination = \"{second}\"\n",
            template = template.display(),
            first = first.display(),
            second = second.display(),
        ),
    )
    .unwrap();

    let output = run(colourme()
        .arg("--config")
        .arg(&config)
        .arg("--schemes-dir")
        .arg(&schemes)
        .arg("--diff")
        .arg("Gruvbox"));

    let stdout = String::from_utf8(output.stdout).unwrap();
    let first_at = stdout.find(&first.display().to_string()).unwrap();
    let second_at = stdout.find(&second.display().to_string()).unwrap();
    assert!(first_at < second_at, "stdout: {stdout}");
    assert_eq!(stdout.matches("+new").count(), 2, "stdout: {stdout}");
}
