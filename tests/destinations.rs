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
            "colourme_dest_test_{}_{}_{}",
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
    config_dir: PathBuf,
}

/// Build a config whose template and destination are both relative, so
/// resolving either against the CWD rather than the config directory would be
/// visible.
fn fixture(dir: &Path) -> Fixture {
    let schemes = dir.join("schemes");
    fs::create_dir(&schemes).unwrap();
    fs::write(
        schemes.join("Gruvbox.toml"),
        "[colors]\nprimary = '#FF0000'\n",
    )
    .unwrap();

    let config_dir = dir.join("config");
    fs::create_dir(&config_dir).unwrap();
    fs::write(config_dir.join("template.txt"), "{{hex:colors.primary}}").unwrap();

    let config = config_dir.join("config.toml");
    fs::write(
        &config,
        "[entry]\ntemplate = \"template.txt\"\ndestination = \"out/theme.conf\"\n",
    )
    .unwrap();

    Fixture {
        schemes,
        config,
        config_dir,
    }
}

fn render(fixture: &Fixture, cwd: &Path) -> Command {
    let mut command = colourme();
    command
        .current_dir(cwd)
        .arg("--config")
        .arg(&fixture.config)
        .arg("--schemes-dir")
        .arg(&fixture.schemes)
        .arg("Gruvbox");
    command
}

#[test]
fn relative_destination_is_the_same_from_two_working_directories() {
    let dir = TempDir::new("two-cwds");
    let fixture = fixture(dir.path());
    let cwd_a = dir.path().join("cwd-a");
    let cwd_b = dir.path().join("cwd-b");
    fs::create_dir(&cwd_a).unwrap();
    fs::create_dir(&cwd_b).unwrap();

    let destination = fixture.config_dir.join("out/theme.conf");

    run(&mut render(&fixture, &cwd_a));
    assert_eq!(fs::read_to_string(&destination).unwrap(), "FF0000");
    assert!(!cwd_a.join("out/theme.conf").exists());

    // Remove the output so the second run has to create it somewhere. If it
    // created the same config-relative destination, the content reappears there.
    fs::remove_file(&destination).unwrap();
    run(&mut render(&fixture, &cwd_b));

    assert_eq!(
        fs::read_to_string(&destination).unwrap(),
        "FF0000",
        "the destination must not move with the process CWD"
    );
    assert!(
        !cwd_a.join("out/theme.conf").exists(),
        "run from cwd-a must not write under cwd-a"
    );
    assert!(
        !cwd_b.join("out/theme.conf").exists(),
        "run from cwd-b must not write under cwd-b"
    );
}

#[test]
fn dest_root_still_overrides_relative_destinations() {
    let dir = TempDir::new("dest-root");
    let fixture = fixture(dir.path());
    let cwd = dir.path().join("cwd");
    fs::create_dir(&cwd).unwrap();

    let mut command = render(&fixture, &cwd);
    command.arg("--dest-root").arg("build");
    run(&mut command);

    assert_eq!(
        fs::read_to_string(cwd.join("build/out/theme.conf")).unwrap(),
        "FF0000"
    );
    assert!(!fixture.config_dir.join("out/theme.conf").exists());
}

#[test]
fn tilde_destination_ignores_the_working_directory() {
    let dir = TempDir::new("tilde");
    let fixture = fixture(dir.path());
    let home = dir.path().join("home");
    let cwd = dir.path().join("cwd");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&cwd).unwrap();

    // Point the config at a tilde destination. Keep template resolution
    // relative to the config directory.
    fs::write(
        &fixture.config,
        "[entry]\ntemplate = \"template.txt\"\ndestination = \"~/theme.conf\"\n",
    )
    .unwrap();

    let mut command = render(&fixture, &cwd);
    command.env("HOME", &home);
    run(&mut command);

    assert_eq!(
        fs::read_to_string(home.join("theme.conf")).unwrap(),
        "FF0000"
    );
    assert!(!cwd.join("theme.conf").exists());
}
