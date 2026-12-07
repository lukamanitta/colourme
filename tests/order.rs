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
            "colourme_order_test_{}_{}_{}",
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

fn scheme_file(dir: &Path) -> PathBuf {
    let schemes = dir.join("schemes");
    fs::create_dir(&schemes).unwrap();
    fs::write(
        schemes.join("Gruvbox.toml"),
        "[colors]\nprimary = '#FF0000'\n",
    )
    .unwrap();
    schemes
}

fn template_file(dir: &Path) -> PathBuf {
    let template = dir.join("template.txt");
    fs::write(&template, "{{hex:colors.primary}}").unwrap();
    template
}

fn default_args(config: &Path, schemes: &Path) -> Vec<std::ffi::OsString> {
    vec![
        "--config".into(),
        config.into(),
        "--schemes-dir".into(),
        schemes.into(),
    ]
}

#[test]
fn hooks_run_in_declaration_order_not_alphabetical() {
    let dir = TempDir::new("hooks-order");
    let schemes = scheme_file(dir.path());
    let template = template_file(dir.path());
    let log = dir.path().join("hooks.log");

    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "[zulu]\ntemplate = \"{t}\"\ndestination = \"{dz}\"\npost_hook = 'echo zulu >> \"{log}\"'\n\n\
             [alpha]\ntemplate = \"{t}\"\ndestination = \"{da}\"\npost_hook = 'echo alpha >> \"{log}\"'\n\n\
             [mike]\ntemplate = \"{t}\"\ndestination = \"{dm}\"\npost_hook = 'echo mike >> \"{log}\"'\n",
            t = template.display(),
            dz = dir.path().join("zulu.txt").display(),
            da = dir.path().join("alpha.txt").display(),
            dm = dir.path().join("mike.txt").display(),
            log = log.display(),
        ),
    )
    .unwrap();

    let mut command = colourme();
    command.args(default_args(&config, &schemes)).arg("Gruvbox");
    run(&mut command);

    let log_content = fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = log_content.lines().collect();
    assert_eq!(lines, ["zulu", "alpha", "mike"]);
}

#[test]
fn dry_run_reports_all_writes_before_all_hook_messages_in_declaration_order() {
    let dir = TempDir::new("dry-run-order");
    let schemes = scheme_file(dir.path());
    let template = template_file(dir.path());

    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "[zulu]\ntemplate = \"{t}\"\ndestination = \"{dz}\"\npost_hook = \"echo zulu\"\n\n\
             [alpha]\ntemplate = \"{t}\"\ndestination = \"{da}\"\npost_hook = \"echo alpha\"\n",
            t = template.display(),
            dz = dir.path().join("zulu.txt").display(),
            da = dir.path().join("alpha.txt").display(),
        ),
    )
    .unwrap();

    let mut command = colourme();
    command
        .args(default_args(&config, &schemes))
        .arg("--dry-run")
        .arg("Gruvbox");
    let output = run(&mut command);

    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    let lines: Vec<&str> = stderr.lines().collect();

    let write_lines: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.contains("] would write"))
        .collect();
    assert_eq!(write_lines.len(), 2, "stderr: {stderr}");
    assert!(write_lines[0].starts_with("[zulu]"), "stderr: {stderr}");
    assert!(write_lines[1].starts_with("[alpha]"), "stderr: {stderr}");

    let hook_lines: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.contains("] would run post-hook"))
        .collect();
    assert_eq!(hook_lines.len(), 2, "stderr: {stderr}");
    assert!(hook_lines[0].starts_with("[zulu]"), "stderr: {stderr}");
    assert!(hook_lines[1].starts_with("[alpha]"), "stderr: {stderr}");

    let last_write = lines
        .iter()
        .rposition(|line| line.contains("] would write"))
        .unwrap();
    let first_hook = lines
        .iter()
        .position(|line| line.contains("] would run post-hook"))
        .unwrap();
    assert!(
        last_write < first_hook,
        "all writes must be reported before any hook: {stderr}"
    );
}

#[test]
fn all_files_exist_before_the_first_hook_runs() {
    let dir = TempDir::new("all-written");
    let schemes = scheme_file(dir.path());
    let template = template_file(dir.path());
    let marker = dir.path().join("marker");
    let later_destination = dir.path().join("later.txt");

    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "[first]\ntemplate = \"{t}\"\ndestination = \"{first}\"\n\
             post_hook = 'if [ -f \"{later}\" ]; then echo yes > \"{marker}\"; else echo no > \"{marker}\"; fi'\n\n\
             [later]\ntemplate = \"{t}\"\ndestination = \"{later}\"\n",
            t = template.display(),
            first = dir.path().join("first.txt").display(),
            later = later_destination.display(),
            marker = marker.display(),
        ),
    )
    .unwrap();

    let mut command = colourme();
    command.args(default_args(&config, &schemes)).arg("Gruvbox");
    run(&mut command);

    assert_eq!(
        fs::read_to_string(&marker).unwrap().trim(),
        "yes",
        "the first hook ran before a later entry was written"
    );
}

#[test]
fn write_failure_aborts_remaining_writes_and_runs_no_hooks() {
    let dir = TempDir::new("write-fail-fast");
    let schemes = scheme_file(dir.path());
    let template = template_file(dir.path());
    let sentinel = dir.path().join("sentinel");
    let broken_destination = dir.path().join("broken");
    fs::create_dir(&broken_destination).unwrap();
    let third_destination = dir.path().join("third.txt");

    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "[first]\ntemplate = \"{t}\"\ndestination = \"{first}\"\npost_hook = 'touch \"{sentinel}\"'\n\n\
             [broken]\ntemplate = \"{t}\"\ndestination = \"{broken}\"\n\n\
             [third]\ntemplate = \"{t}\"\ndestination = \"{third}\"\n",
            t = template.display(),
            first = dir.path().join("first.txt").display(),
            broken = broken_destination.display(),
            third = third_destination.display(),
            sentinel = sentinel.display(),
        ),
    )
    .unwrap();

    let mut command = colourme();
    command.args(default_args(&config, &schemes)).arg("Gruvbox");
    let output = command.output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(dir.path().join("first.txt").exists(), "earlier writes stay");
    assert!(!third_destination.exists(), "writes stop at the failure");
    assert!(!sentinel.exists(), "no hooks run after a write failure");
}

#[test]
fn failed_hook_does_not_stop_later_hooks() {
    let dir = TempDir::new("hook-aggregate");
    let schemes = scheme_file(dir.path());
    let template = template_file(dir.path());
    let sentinel = dir.path().join("sentinel");

    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "[alpha]\ntemplate = \"{t}\"\ndestination = \"{da}\"\npost_hook = \"exit 1\"\n\n\
             [beta]\ntemplate = \"{t}\"\ndestination = \"{db}\"\npost_hook = 'touch \"{sentinel}\"'\n",
            t = template.display(),
            da = dir.path().join("alpha.txt").display(),
            db = dir.path().join("beta.txt").display(),
            sentinel = sentinel.display(),
        ),
    )
    .unwrap();

    let mut command = colourme();
    command.args(default_args(&config, &schemes)).arg("Gruvbox");
    let output = command.output().unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("post-hook(s) failed"), "stderr: {stderr}");
    assert!(sentinel.exists(), "a failed hook must not stop later hooks");
}
