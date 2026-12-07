mod config;
mod engine;
mod output;
mod parser;
mod paths;

use engine::TemplateEngine;

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::exit;

use clap::{CommandFactory, Parser, ValueHint};
use clap_complete::engine::{ArgValueCompleter, CompletionCandidate};
use regex::Regex;
use similar::TextDiff;
use toml::Table;

use config::Config;

const TEMPLATE_EXPR_REGEX_STR: &str = r"\{\{(.*?)\}\}";

/// Render a colour scheme into the files declared in a config.
#[derive(Parser, Debug)]
#[command(
    name = "colourme",
    version,
    about = "Render colour scheme templates into config files",
    disable_help_subcommand = true
)]
struct Cli {
    /// Scheme name to render.
    #[arg(
        value_name = "SCHEME",
        required_unless_present = "list",
        add = ArgValueCompleter::new(complete_scheme)
    )]
    scheme: Option<String>,

    /// List available schemes instead of rendering one.
    #[arg(long, conflicts_with = "scheme")]
    list: bool,

    /// Config TOML to use.
    #[arg(
        long,
        value_name = "PATH",
        env = "COLOURME_CONFIG",
        value_hint = ValueHint::FilePath
    )]
    config: Option<PathBuf>,

    /// Directory of `<scheme>.toml` files.
    #[arg(
        long = "schemes-dir",
        value_name = "DIR",
        env = "COLOURME_SCHEMES_DIR",
        value_hint = ValueHint::DirPath
    )]
    schemes_dir: Option<PathBuf>,

    /// Re-root `$HOME`-based destinations under this directory.
    #[arg(long = "dest-root", value_name = "DIR", value_hint = ValueHint::DirPath)]
    dest_root: Option<PathBuf>,

    /// Render and write, but run no post-hook commands.
    #[arg(long = "no-hooks")]
    no_hooks: bool,

    /// Resolve and render everything, but run nothing and write nothing.
    #[arg(long = "dry-run")]
    dry_run: bool,

    /// Print a unified diff of each change to stdout (implies `--dry-run`).
    #[arg(long)]
    diff: bool,

    /// Print the output of post-hook commands.
    #[arg(long)]
    verbose: bool,

    /// Suppress progress messages (warnings and errors still print).
    #[arg(long)]
    quiet: bool,
}

struct ColourDefinition {
    label: String,
    colour_str: String,
}

/// Everything needed to render a scheme, with all input paths resolved.
struct RunOptions {
    config_path: PathBuf,
    schemes_dir: PathBuf,
    dest_root: Option<PathBuf>,
    home: PathBuf,
    cwd: PathBuf,
    no_hooks: bool,
    dry_run: bool,
    diff: bool,
    verbose: bool,
    quiet: bool,
}

impl RunOptions {
    fn from_cli(cli: &Cli) -> Result<Self, String> {
        let home = paths::home_dir()?;
        let cwd = paths::current_dir()?;
        let xdg_env = env::var("XDG_CONFIG_HOME").ok();
        let xdg = paths::xdg_config_home(xdg_env.as_deref(), &home);

        Ok(Self {
            config_path: paths::resolve_config_path(cli.config.as_deref(), &home, &xdg),
            schemes_dir: paths::resolve_schemes_dir(cli.schemes_dir.as_deref(), &home, &xdg),
            dest_root: cli
                .dest_root
                .as_deref()
                .map(|root| paths::resolve_dest_root(root, &cwd)),
            home,
            cwd,
            no_hooks: cli.no_hooks,
            // --diff inspects the rendered content, so it must never write or
            // run hooks either.
            dry_run: cli.dry_run || cli.diff,
            diff: cli.diff,
            verbose: cli.verbose,
            quiet: cli.quiet,
        })
    }

    fn config_dir(&self) -> &Path {
        self.config_path.parent().unwrap_or_else(|| Path::new("."))
    }
}

fn resolve_post_hook(
    post_hook: &str,
    engine: &TemplateEngine,
    colour_definitions: &mut Vec<ColourDefinition>,
    template_expr_regex: &Regex,
) -> Result<String, String> {
    let mut resolved_post_hook = post_hook.to_string();

    let post_hook_expr_matches: Vec<String> = template_expr_regex
        .find_iter(post_hook)
        .map(|m| m.as_str().to_string())
        .collect();

    for template_expr in post_hook_expr_matches {
        if let Some(existing) = colour_definitions
            .iter()
            .find(|def| def.label == template_expr)
        {
            resolved_post_hook = resolved_post_hook.replace(&existing.label, &existing.colour_str);
            continue;
        }

        let stripped_expr = template_expr.trim_matches(|c| c == '{' || c == '}').trim();

        let resolved_colour_str = engine.resolve_block(stripped_expr).map_err(|e| {
            format!(
                "Error resolving post-hook expression '{}': {}",
                template_expr, e
            )
        })?;

        colour_definitions.push(ColourDefinition {
            label: template_expr.clone(),
            colour_str: resolved_colour_str.clone(),
        });

        resolved_post_hook = resolved_post_hook.replace(&template_expr, &resolved_colour_str);
    }

    Ok(resolved_post_hook)
}

fn load_colorscheme_from_path(colourscheme_path: &Path) -> Result<Table, String> {
    let content = fs::read_to_string(colourscheme_path).map_err(|why| {
        format!(
            "Couldn't read file {}: {}",
            colourscheme_path.display(),
            why
        )
    })?;
    content
        .parse::<Table>()
        .map_err(|e| format!("Failed to parse {}: {}", colourscheme_path.display(), e))
}

fn load_config_from_path(config_path: &Path) -> Result<Config, String> {
    let content = fs::read_to_string(config_path)
        .map_err(|why| format!("Couldn't read file {}: {}", config_path.display(), why))?;
    Config::new(&content)
}

fn collect_colour_definitions(
    template_content: &str,
    engine: &TemplateEngine,
    colour_definitions: &mut Vec<ColourDefinition>,
    regex: &Regex,
) -> Result<(), String> {
    for template_expr in regex.find_iter(template_content) {
        if colour_definitions
            .iter()
            .any(|def| def.label == template_expr.as_str())
        {
            continue;
        }

        let stripped_expr = template_expr
            .as_str()
            .trim_matches(|c| c == '{' || c == '}')
            .trim();

        let resolved_colour_str = engine.resolve_block(stripped_expr).map_err(|e| {
            format!(
                "Error resolving expression '{}': {}",
                template_expr.as_str(),
                e
            )
        })?;

        colour_definitions.push(ColourDefinition {
            label: template_expr.as_str().to_string(),
            colour_str: resolved_colour_str,
        });
    }

    Ok(())
}

fn replace_colour_definitions(
    template_content: &str,
    colour_definitions: &[ColourDefinition],
) -> String {
    let mut result = template_content.to_string();
    for colour_definition in colour_definitions {
        result = result.replace(&colour_definition.label, &colour_definition.colour_str);
    }
    result.replace(r"\{", r"{").replace(r"\}", r"}")
}

fn process_template_content(
    template_content: &str,
    engine: &TemplateEngine,
    colour_definitions: &mut Vec<ColourDefinition>,
    regex: &Regex,
) -> Result<String, String> {
    collect_colour_definitions(template_content, engine, colour_definitions, regex)?;
    Ok(replace_colour_definitions(
        template_content,
        colour_definitions,
    ))
}

fn render_template_file(
    template_path: &Path,
    engine: &TemplateEngine,
    colour_definitions: &mut Vec<ColourDefinition>,
    regex: &Regex,
) -> Result<String, String> {
    let template_content = fs::read_to_string(template_path)
        .map_err(|why| format!("Couldn't read file {}: {}", template_path.display(), why))?;
    process_template_content(&template_content, engine, colour_definitions, regex)
}

/// Print a progress message to stderr unless `--quiet` is set.
///
/// stdout is reserved for machine-readable output, so status never goes there.
fn progress(quiet: bool, message: std::fmt::Arguments<'_>) {
    if !quiet {
        eprintln!("{}", message);
    }
}

/// Label a destination for a unified diff header. Absolute paths drop their
/// leading `/` after the prefix so headers read `a/tmp/x`, not `a//tmp/x`.
fn diff_label(prefix: &str, path: &Path) -> String {
    let display = path.display().to_string();
    format!("{}/{}", prefix, display.trim_start_matches('/'))
}

/// Print a unified diff between a destination's current contents and the newly
/// rendered content.
///
/// A missing destination is diffed from `/dev/null`, so a new file shows only
/// additions. If the destination exists but cannot be read as UTF-8, warn on
/// stderr and use the same new-file representation instead of failing the run.
/// Nothing is ever written here.
fn print_diff(entry_name: &str, destination: &Path, rendered: &str) {
    let (current, old_label, new_label) = match fs::read(destination) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => (
                text,
                diff_label("a", destination),
                diff_label("b", destination),
            ),
            Err(_) => {
                eprintln!(
                    "warning: [{}] {} is not valid UTF-8; showing rendered content as a new file",
                    entry_name,
                    destination.display()
                );
                (
                    String::new(),
                    "/dev/null".to_string(),
                    destination.display().to_string(),
                )
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (
            String::new(),
            "/dev/null".to_string(),
            destination.display().to_string(),
        ),
        Err(e) => {
            eprintln!(
                "warning: [{}] couldn't read {} for diff ({}); showing rendered content as a new file",
                entry_name,
                destination.display(),
                e
            );
            (
                String::new(),
                "/dev/null".to_string(),
                destination.display().to_string(),
            )
        }
    };

    let diff = TextDiff::from_lines(current.as_str(), rendered)
        .unified_diff()
        .context_radius(3)
        .header(&old_label, &new_label)
        .to_string();

    print!("{}", diff);
}

fn run_post_hook(
    entry_name: &str,
    post_hook: &str,
    engine: &TemplateEngine,
    colour_definitions: &mut Vec<ColourDefinition>,
    regex: &Regex,
    verbose: bool,
    quiet: bool,
) -> Result<(), String> {
    let resolved_post_hook = resolve_post_hook(post_hook, engine, colour_definitions, regex)?;

    progress(
        quiet,
        format_args!(
            "[{}] Executing post-hook: {}",
            entry_name, resolved_post_hook
        ),
    );

    let mut command = std::process::Command::new("sh");
    command.arg("-c").arg(&resolved_post_hook);

    // Hook stdout must never reach colourme's stdout, which carries only
    // machine-readable data. With --verbose, relay it to stderr so it stays
    // visible without corrupting pipes; otherwise discard it. Hook stderr stays
    // inherited so failures are visible either way.
    if verbose {
        command.stdout(std::process::Stdio::piped());
    } else {
        command.stdout(std::process::Stdio::null());
    }

    let mut child = command.spawn().map_err(|e| {
        format!(
            "[{}] Failed to execute post-hook command '{}': {}",
            entry_name, resolved_post_hook, e
        )
    })?;

    if verbose {
        if let Some(mut hook_stdout) = child.stdout.take() {
            let mut stderr = std::io::stderr().lock();
            std::io::copy(&mut hook_stdout, &mut stderr)
                .map_err(|e| format!("[{}] Failed to read post-hook output: {}", entry_name, e))?;
        }
    }

    let status = child.wait().map_err(|e| {
        format!(
            "[{}] Failed to execute post-hook command '{}': {}",
            entry_name, resolved_post_hook, e
        )
    })?;

    if !status.success() {
        return Err(format!(
            "[{}] Post-hook command exited with non-zero status {}: {}",
            entry_name, status, resolved_post_hook
        ));
    }

    Ok(())
}

/// Warn about scheme keys referenced by a template that are entirely absent,
/// skipping any block that uses `||` fallbacks (where the author has already
/// opted into optional keys). This surfaces a genuinely missing key before the
/// render-time error and without changing fallback behaviour. See REVIEW O8.
fn missing_scheme_keys(
    engine: &TemplateEngine,
    config: &Config,
    options: &RunOptions,
    regex: &Regex,
) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut warned = std::collections::HashSet::new();

    for entry in &config.entries {
        let template_path =
            paths::resolve_template(&entry.template, options.config_dir(), &options.home);
        let Ok(content) = fs::read_to_string(&template_path) else {
            continue;
        };

        for captures in regex.captures_iter(&content) {
            let source = captures[1].trim();
            let Some(references) = engine.references(source) else {
                continue;
            };
            if references.has_fallback {
                continue;
            }

            for path in references.identifiers {
                if engine.path_exists(&path) {
                    continue;
                }
                let key = path.join(".");
                if warned.insert((entry.name.clone(), key.clone())) {
                    warnings.push(format!(
                        "[{}] scheme has no key '{}' referenced by {}",
                        entry.name,
                        key,
                        template_path.display()
                    ));
                }
            }
        }
    }

    warnings
}

/// A post-hook deferred until every entry has been written.
struct PendingHook {
    entry_name: String,
    post_hook: String,
}

/// Render and write every entry in `config`, in declaration order.
///
/// All writes happen here and any write error aborts the run, so callers only
/// reach the hook phase when every destination was written successfully. Hooks
/// are returned in declaration order rather than run inline: a hook may depend
/// on a file written by a later entry.
fn write_entries(
    config: &Config,
    engine: &TemplateEngine,
    colour_definitions: &mut Vec<ColourDefinition>,
    regex: &Regex,
    options: &RunOptions,
) -> Result<Vec<PendingHook>, String> {
    let mut pending_hooks = Vec::new();

    for entry in config.entries.iter() {
        let template_path =
            paths::resolve_template(&entry.template, options.config_dir(), &options.home);
        let destination = paths::resolve_destination(
            &entry.destination,
            options.dest_root.as_deref(),
            &options.home,
            &options.cwd,
        );

        let resolved_content =
            render_template_file(&template_path, engine, colour_definitions, regex)?;

        if options.dry_run {
            progress(
                options.quiet,
                format_args!(
                    "[{}] would write {} ({} bytes)",
                    entry.name,
                    destination.display(),
                    resolved_content.len()
                ),
            );
            if options.diff {
                print_diff(&entry.name, &destination, &resolved_content);
            }
        } else {
            progress(
                options.quiet,
                format_args!("[{}] Writing to {}...", entry.name, destination.display()),
            );
            output::write_atomically(&destination, &resolved_content)?;
        }

        if let Some(post_hook) = &entry.post_hook {
            pending_hooks.push(PendingHook {
                entry_name: entry.name.clone(),
                post_hook: post_hook.clone(),
            });
        }
    }

    Ok(pending_hooks)
}

/// Run (or report) pending hooks in declaration order.
///
/// Hook resolution and execution failures are collected rather than aborting,
/// so one broken hook cannot prevent later hooks from running. Callers report
/// the aggregate once the phase finishes.
fn run_post_hooks(
    pending_hooks: Vec<PendingHook>,
    engine: &TemplateEngine,
    colour_definitions: &mut Vec<ColourDefinition>,
    regex: &Regex,
    options: &RunOptions,
    failures: &mut Vec<String>,
) {
    for PendingHook {
        entry_name,
        post_hook,
    } in pending_hooks
    {
        if options.dry_run {
            match resolve_post_hook(&post_hook, engine, colour_definitions, regex) {
                Ok(resolved) => progress(
                    options.quiet,
                    format_args!("[{}] would run post-hook: {}", entry_name, resolved),
                ),
                Err(e) => failures.push(e),
            }
        } else if options.no_hooks {
            progress(
                options.quiet,
                format_args!("[{}] skipping post-hook (--no-hooks)", entry_name),
            );
        } else if let Err(e) = run_post_hook(
            &entry_name,
            &post_hook,
            engine,
            colour_definitions,
            regex,
            options.verbose,
            options.quiet,
        ) {
            failures.push(e);
        }
    }
}

/// Render every entry in `config` using an already-loaded scheme file.
fn run_scheme_file(options: &RunOptions, colourscheme_path: &Path) -> Result<(), String> {
    let colourscheme_table = load_colorscheme_from_path(colourscheme_path)?;
    let config = load_config_from_path(&options.config_path)?;

    // Colour definitions are cached by the exact literal template text (e.g.
    // "{{hex:colors.primary}}") for the whole run, across every entry. This is
    // what makes random_select repeatable: the same expression reused in
    // several templates draws once and then reuses that value. Changing the
    // whitespace or argument order of an expression changes its key and thus
    // produces an independent draw (REVIEW O9).
    let mut colour_definitions: Vec<ColourDefinition> = Vec::new();
    let engine = TemplateEngine::new(&colourscheme_table);
    let template_expr_regex = Regex::new(TEMPLATE_EXPR_REGEX_STR).unwrap();

    for warning in missing_scheme_keys(&engine, &config, options, &template_expr_regex) {
        eprintln!("warning: {}", warning);
    }

    let pending_hooks = write_entries(
        &config,
        &engine,
        &mut colour_definitions,
        &template_expr_regex,
        options,
    )?;

    let mut hook_failures: Vec<String> = Vec::new();
    run_post_hooks(
        pending_hooks,
        &engine,
        &mut colour_definitions,
        &template_expr_regex,
        options,
        &mut hook_failures,
    );

    if !hook_failures.is_empty() {
        return Err(format!(
            "{} post-hook(s) failed:\n{}",
            hook_failures.len(),
            hook_failures.join("\n")
        ));
    }

    Ok(())
}

fn available_schemes(schemes_dir: &Path) -> Result<Vec<String>, String> {
    let read_dir = fs::read_dir(schemes_dir).map_err(|e| {
        format!(
            "Couldn't read schemes directory {}: {}",
            schemes_dir.display(),
            e
        )
    })?;

    let mut names = Vec::new();
    for entry in read_dir {
        let entry = entry.map_err(|e| {
            format!(
                "Couldn't read schemes directory {}: {}",
                schemes_dir.display(),
                e
            )
        })?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem.starts_with('_') {
            continue;
        }
        names.push(stem.to_string());
    }

    names.sort();
    Ok(names)
}

/// Complete scheme names for the positional argument.
fn complete_scheme(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(schemes_dir) = completion_schemes_dir() else {
        return Vec::new();
    };

    scheme_candidates(&current.to_string_lossy(), &schemes_dir)
}

fn scheme_candidates(current: &str, schemes_dir: &Path) -> Vec<CompletionCandidate> {
    available_schemes(schemes_dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|name| name.starts_with(current))
        .map(CompletionCandidate::new)
        .collect()
}

/// The schemes directory to read while completing. Completion runs before
/// `Cli::parse`, so this resolves the environment and raw command line itself.
fn completion_schemes_dir() -> Option<PathBuf> {
    let home = paths::home_dir().ok()?;
    let xdg_env = env::var("XDG_CONFIG_HOME").ok();
    let xdg = paths::xdg_config_home(xdg_env.as_deref(), &home);

    // Match clap's precedence: a flag beats the environment variable.
    let explicit = schemes_dir_from_args(env::args_os()).or_else(|| {
        env::var_os("COLOURME_SCHEMES_DIR")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    });

    Some(paths::resolve_schemes_dir(explicit.as_deref(), &home, &xdg))
}

/// Recover `--schemes-dir` from the words the shell passed for completion.
fn schemes_dir_from_args(args: impl Iterator<Item = OsString>) -> Option<PathBuf> {
    let mut args = args;
    while let Some(arg) = args.next() {
        let arg = arg.to_string_lossy();
        if let Some(value) = arg.strip_prefix("--schemes-dir=") {
            if !value.is_empty() {
                return Some(PathBuf::from(value));
            }
        } else if arg == "--schemes-dir" {
            return args
                .next()
                .filter(|value| !value.is_empty())
                .map(PathBuf::from);
        }
    }

    None
}

fn list_schemes(schemes_dir: &Path) -> Result<(), String> {
    for name in available_schemes(schemes_dir)? {
        println!("{}", name);
    }
    Ok(())
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();

    for (i, a_char) in a.iter().enumerate() {
        let mut current = vec![i + 1; b.len() + 1];
        for (j, b_char) in b.iter().enumerate() {
            let substitution_cost = usize::from(a_char != b_char);
            current[j + 1] = (previous[j + 1] + 1)
                .min(current[j] + 1)
                .min(previous[j] + substitution_cost);
        }
        previous = current;
    }

    previous[b.len()]
}

fn suggest_scheme_names(name: &str, available: &[String]) -> Vec<String> {
    let needle = name.to_lowercase();
    let max_distance = (needle.chars().count() / 3).max(2);
    let mut scored: Vec<(usize, &String)> = available
        .iter()
        .map(|candidate| (levenshtein(&needle, &candidate.to_lowercase()), candidate))
        .filter(|(distance, _)| *distance <= max_distance)
        .collect();

    scored.sort_by(|(a_distance, a_name), (b_distance, b_name)| {
        a_distance
            .cmp(b_distance)
            .then_with(|| a_name.to_lowercase().cmp(&b_name.to_lowercase()))
    });

    scored
        .into_iter()
        .take(3)
        .map(|(_, candidate)| candidate.clone())
        .collect()
}

fn scheme_not_found_message(name: &str, schemes_dir: &Path, scheme_path: &Path) -> String {
    let available = available_schemes(schemes_dir).unwrap_or_default();
    let suggestions = suggest_scheme_names(name, &available);

    let mut message = format!(
        "Scheme '{}' not found (looked for {} in {}).",
        name,
        scheme_path.display(),
        schemes_dir.display()
    );

    if !suggestions.is_empty() {
        message.push_str(&format!("\nDid you mean: {}?", suggestions.join(", ")));
    } else if !available.is_empty() && available.len() <= 10 {
        message.push_str(&format!("\nAvailable schemes: {}", available.join(", ")));
    }

    message.push_str("\nRun `colourme --list` to see available schemes.");
    message
}

fn run_with_options(options: &RunOptions, colourscheme_name: &str) -> Result<(), String> {
    if !options.schemes_dir.is_dir() {
        return Err(format!(
            "Schemes directory '{}' does not exist or is not a directory.\n\
             Pass --schemes-dir or create it before rendering '{}'.",
            options.schemes_dir.display(),
            colourscheme_name
        ));
    }

    let colourscheme_path = options
        .schemes_dir
        .join(format!("{}.toml", colourscheme_name));

    if !colourscheme_path.exists() {
        return Err(scheme_not_found_message(
            colourscheme_name,
            &options.schemes_dir,
            &colourscheme_path,
        ));
    }

    run_scheme_file(options, &colourscheme_path)
}

fn execute(cli: &Cli) -> Result<(), String> {
    let options = RunOptions::from_cli(cli)?;

    if cli.list {
        list_schemes(&options.schemes_dir)
    } else {
        let scheme = cli
            .scheme
            .as_deref()
            .expect("clap requires a scheme unless --list is set");
        run_with_options(&options, scheme)
    }
}

/// Build the command used for completion. Flag candidates are hidden unless the
/// current word starts with `-`, so an empty word completes scheme names only.
fn completion_command() -> clap::Command {
    let mut command = Cli::command();
    command.build();

    if let Some(current) = completion_current_word() {
        if !current.to_string_lossy().starts_with('-') {
            let option_ids: Vec<String> = command
                .get_arguments()
                .filter(|arg| arg.get_index().is_none())
                .map(|arg| arg.get_id().to_string())
                .collect();

            for id in option_ids {
                command = command.mut_arg(id, |arg| arg.hide(true));
            }
        }
    }

    command
}

/// The word currently being completed, as passed by the shell after `--`.
fn completion_current_word() -> Option<OsString> {
    let args: Vec<OsString> = env::args_os().collect();
    let escape = args.iter().position(|arg| arg == OsStr::new("--"))?;
    args.get(escape + 1..)?.last().cloned()
}

fn main() {
    clap_complete::CompleteEnv::with_factory(completion_command).complete();

    let cli = Cli::parse();

    if let Err(e) = execute(&cli) {
        eprintln!("{}", e);
        exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_toml() -> Table {
        let toml_str = r#"
            [colors]
            primary = '#FF0000'
            secondary = '#00FF00'
        "#;
        toml_str.parse::<Table>().unwrap()
    }

    fn write_temp_file(contents: &str) -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("colourme_test_{}_{}", std::process::id(), counter));
        std::fs::write(&path, contents).unwrap();
        path
    }

    fn test_options(config_path: &Path) -> RunOptions {
        RunOptions {
            config_path: config_path.to_path_buf(),
            schemes_dir: PathBuf::new(),
            dest_root: None,
            home: paths::home_dir().unwrap(),
            cwd: paths::current_dir().unwrap(),
            no_hooks: false,
            dry_run: false,
            diff: false,
            verbose: false,
            quiet: false,
        }
    }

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

    #[test]
    fn test_post_hook_resolves_single_expression() {
        let toml_table = test_toml();
        let engine = TemplateEngine::new(&toml_table);
        let mut colour_definitions = Vec::new();
        let regex = Regex::new(TEMPLATE_EXPR_REGEX_STR).unwrap();

        let post_hook = "swaymsg output * bg {{hex:colors.primary}}";
        let resolved =
            resolve_post_hook(post_hook, &engine, &mut colour_definitions, &regex).unwrap();

        assert_eq!(resolved, "swaymsg output * bg FF0000");
        assert_eq!(colour_definitions.len(), 1);
        assert_eq!(colour_definitions[0].label, "{{hex:colors.primary}}");
        assert_eq!(colour_definitions[0].colour_str, "FF0000");
    }

    #[test]
    fn test_post_hook_reuses_existing_definition() {
        let toml_table = test_toml();
        let engine = TemplateEngine::new(&toml_table);
        let mut colour_definitions = vec![ColourDefinition {
            label: "{{hex:colors.primary}}".to_string(),
            colour_str: "FF0000".to_string(),
        }];
        let regex = Regex::new(TEMPLATE_EXPR_REGEX_STR).unwrap();

        let post_hook = "notify-send {{hex:colors.primary}}";
        let resolved =
            resolve_post_hook(post_hook, &engine, &mut colour_definitions, &regex).unwrap();

        assert_eq!(resolved, "notify-send FF0000");
        assert_eq!(colour_definitions.len(), 1); // No new definition added
    }

    #[test]
    fn test_post_hook_resolves_multiple_and_new() {
        let toml_table = test_toml();
        let engine = TemplateEngine::new(&toml_table);
        let mut colour_definitions = vec![ColourDefinition {
            label: "{{hex:colors.primary}}".to_string(),
            colour_str: "FF0000".to_string(),
        }];
        let regex = Regex::new(TEMPLATE_EXPR_REGEX_STR).unwrap();

        let post_hook = "{{hex:colors.primary}} and {{hex:colors.secondary}}";
        let resolved =
            resolve_post_hook(post_hook, &engine, &mut colour_definitions, &regex).unwrap();

        assert_eq!(resolved, "FF0000 and 00FF00");
        assert_eq!(colour_definitions.len(), 2);
        assert_eq!(colour_definitions[1].label, "{{hex:colors.secondary}}");
        assert_eq!(colour_definitions[1].colour_str, "00FF00");
    }

    #[test]
    fn test_post_hook_error_on_invalid_expression() {
        let toml_table = test_toml();
        let engine = TemplateEngine::new(&toml_table);
        let mut colour_definitions = Vec::new();
        let regex = Regex::new(TEMPLATE_EXPR_REGEX_STR).unwrap();

        let post_hook = "cmd {{hex:colors.missing}}";
        let result = resolve_post_hook(post_hook, &engine, &mut colour_definitions, &regex);

        assert!(result.is_err());
    }

    #[test]
    fn test_collect_colour_definitions_adds_and_skips_existing() {
        let toml_table = test_toml();
        let engine = TemplateEngine::new(&toml_table);
        let regex = Regex::new(TEMPLATE_EXPR_REGEX_STR).unwrap();
        let mut definitions = vec![ColourDefinition {
            label: "{{hex:colors.primary}}".to_string(),
            colour_str: "FF0000".to_string(),
        }];

        let template = "{{hex:colors.primary}} and {{hex:colors.secondary}}";
        collect_colour_definitions(template, &engine, &mut definitions, &regex).unwrap();

        assert_eq!(definitions.len(), 2);
        assert_eq!(definitions[1].label, "{{hex:colors.secondary}}");
        assert_eq!(definitions[1].colour_str, "00FF00");
    }

    #[test]
    fn test_replace_colour_definitions_replaces_and_unescapes() {
        let definitions = vec![
            ColourDefinition {
                label: "{{hex:colors.primary}}".to_string(),
                colour_str: "FF0000".to_string(),
            },
            ColourDefinition {
                label: "{{hex:colors.secondary}}".to_string(),
                colour_str: "00FF00".to_string(),
            },
        ];
        let template = r"\{ {{hex:colors.primary}} and {{hex:colors.secondary}} \}";
        let result = replace_colour_definitions(template, &definitions);
        assert_eq!(result, "{ FF0000 and 00FF00 }");
    }

    #[test]
    fn test_process_template_content_resolves_and_updates_definitions() {
        let toml_table = test_toml();
        let engine = TemplateEngine::new(&toml_table);
        let regex = Regex::new(TEMPLATE_EXPR_REGEX_STR).unwrap();
        let mut definitions = Vec::new();

        let template = r"\{ {{hex:colors.primary}} and {{hex:colors.secondary}} \}";
        let result = process_template_content(template, &engine, &mut definitions, &regex).unwrap();

        assert_eq!(result, "{ FF0000 and 00FF00 }");
        assert_eq!(definitions.len(), 2);
    }

    #[test]
    fn test_run_scheme_file_renders_templates_and_writes_output() {
        let scheme_path = write_temp_file(
            r#"
            [colors]
            primary = '#FF0000'
            secondary = '#00FF00'
            "#,
        );

        let template_path = write_temp_file("{{hex:colors.primary}} and {{hex:colors.secondary}}");
        let dest_path = write_temp_file("");

        let config_content = format!(
            "[entry]\ntemplate = \"{}\"\ndestination = \"{}\"\npost_hook = \"true\"\n",
            template_path.display(),
            dest_path.display()
        );
        let config_path = write_temp_file(&config_content);

        let options = test_options(&config_path);
        run_scheme_file(&options, &scheme_path).unwrap();

        let output = std::fs::read_to_string(&dest_path).unwrap();
        assert_eq!(output, "FF0000 and 00FF00");

        std::fs::remove_file(&scheme_path).ok();
        std::fs::remove_file(&template_path).ok();
        std::fs::remove_file(&config_path).ok();
        std::fs::remove_file(&dest_path).ok();
    }

    #[test]
    fn test_relative_template_resolves_against_config_dir() {
        let config_dir = std::env::temp_dir().join(format!(
            "colourme_rel_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let templates_dir = config_dir.join("t");
        fs::create_dir_all(&templates_dir).unwrap();

        let scheme_path = config_dir.join("scheme.toml");
        fs::write(&scheme_path, "[colors]\nprimary = '#FF0000'\n").unwrap();

        fs::write(templates_dir.join("out.txt"), "{{hex:colors.primary}}").unwrap();

        let dest_path = config_dir.join("dest.txt");
        let config_path = config_dir.join("config.toml");
        fs::write(
            &config_path,
            format!(
                "[entry]\ntemplate = \"t/out.txt\"\ndestination = \"{}\"\n",
                dest_path.display()
            ),
        )
        .unwrap();

        let options = test_options(&config_path);
        run_scheme_file(&options, &scheme_path).unwrap();

        assert_eq!(fs::read_to_string(&dest_path).unwrap(), "FF0000");

        fs::remove_dir_all(&config_dir).ok();
    }

    #[test]
    fn test_cli_parses_flags_and_scheme() {
        let cli = Cli::try_parse_from([
            "colourme",
            "--config",
            "/tmp/c.toml",
            "--schemes-dir",
            "/tmp/s",
            "--dest-root",
            "/out",
            "--dry-run",
            "--diff",
            "--verbose",
            "--quiet",
            "Gruvbox",
        ])
        .unwrap();

        assert_eq!(cli.scheme.as_deref(), Some("Gruvbox"));
        assert_eq!(cli.config.as_deref(), Some(Path::new("/tmp/c.toml")));
        assert_eq!(cli.schemes_dir.as_deref(), Some(Path::new("/tmp/s")));
        assert_eq!(cli.dest_root.as_deref(), Some(Path::new("/out")));
        assert!(cli.dry_run);
        assert!(cli.diff);
        assert!(cli.verbose);
        assert!(cli.quiet);
    }

    #[test]
    fn test_diff_implies_dry_run() {
        let cli = Cli::try_parse_from(["colourme", "--diff", "Gruvbox"]).unwrap();
        assert!(cli.diff);
        assert!(!cli.dry_run);

        let options = RunOptions::from_cli(&cli).unwrap();
        assert!(options.dry_run);
        assert!(options.diff);
    }

    #[test]
    fn test_cli_parses_list_without_a_scheme() {
        let cli = Cli::try_parse_from(["colourme", "--list"]).unwrap();
        assert!(cli.list);
        assert_eq!(cli.scheme, None);
    }

    #[test]
    fn test_cli_rejects_list_with_a_scheme() {
        assert!(Cli::try_parse_from(["colourme", "--list", "Gruvbox"]).is_err());
    }

    #[test]
    fn test_list_is_a_valid_scheme_name() {
        let cli = Cli::try_parse_from(["colourme", "list"]).unwrap();
        assert_eq!(cli.scheme.as_deref(), Some("list"));
        assert!(!cli.list);
    }

    #[test]
    fn test_cli_requires_a_scheme() {
        assert!(Cli::try_parse_from(["colourme"]).is_err());
    }

    #[test]
    fn test_cli_help_and_version_are_display_errors() {
        use clap::error::ErrorKind;
        let help = Cli::try_parse_from(["colourme", "--help"]).unwrap_err();
        assert_eq!(help.kind(), ErrorKind::DisplayHelp);
        let version = Cli::try_parse_from(["colourme", "--version"]).unwrap_err();
        assert_eq!(version.kind(), ErrorKind::DisplayVersion);
    }

    #[test]
    fn test_from_cli_uses_explicit_paths() {
        let cli = Cli::try_parse_from([
            "colourme",
            "--config",
            "/tmp/c.toml",
            "--schemes-dir",
            "/tmp/s",
            "X",
        ])
        .unwrap();

        let options = RunOptions::from_cli(&cli).unwrap();
        assert_eq!(options.config_path, PathBuf::from("/tmp/c.toml"));
        assert_eq!(options.schemes_dir, PathBuf::from("/tmp/s"));
    }

    #[test]
    fn test_available_schemes_sorted_and_filtered() {
        let dir = unique_temp_dir("list");
        fs::write(dir.join("Gruvbox.toml"), "").unwrap();
        fs::write(dir.join("Catppuccin.toml"), "").unwrap();
        fs::write(dir.join("_template.toml"), "").unwrap();
        fs::write(dir.join("notes.txt"), "").unwrap();

        let names = available_schemes(&dir).unwrap();
        assert_eq!(names, vec!["Catppuccin", "Gruvbox"]);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_available_schemes_errors_on_missing_dir() {
        let missing = unique_temp_dir("missing").join("nope");
        assert!(available_schemes(&missing).is_err());
    }

    #[test]
    fn test_scheme_candidates_filter_and_skip_underscored() {
        let dir = unique_temp_dir("candidates");
        fs::write(dir.join("Gruvbox.toml"), "").unwrap();
        fs::write(dir.join("Catppuccin.toml"), "").unwrap();
        fs::write(dir.join("_template.toml"), "").unwrap();
        fs::write(dir.join("notes.txt"), "").unwrap();

        let candidates = |current: &str| {
            scheme_candidates(current, &dir)
                .into_iter()
                .map(|candidate| candidate.get_value().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };

        assert_eq!(candidates("Gr"), vec!["Gruvbox".to_string()]);
        assert_eq!(
            candidates(""),
            vec!["Catppuccin".to_string(), "Gruvbox".to_string()]
        );
        assert!(candidates("Nope").is_empty());

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_schemes_dir_from_completion_args() {
        let args = |values: &[&str]| {
            values
                .iter()
                .copied()
                .map(OsString::from)
                .collect::<Vec<_>>()
        };

        assert_eq!(
            schemes_dir_from_args(
                args(&[
                    "colourme",
                    "--",
                    "colourme",
                    "--schemes-dir",
                    "/tmp/s",
                    "Gr"
                ])
                .into_iter()
            ),
            Some(PathBuf::from("/tmp/s"))
        );
        assert_eq!(
            schemes_dir_from_args(args(&["colourme", "--schemes-dir=/tmp/s"]).into_iter()),
            Some(PathBuf::from("/tmp/s"))
        );
        assert_eq!(
            schemes_dir_from_args(args(&["colourme", "Gruvbox"]).into_iter()),
            None
        );
    }

    #[test]
    fn test_dest_root_re_roots_home_destinations() {
        let dir = unique_temp_dir("destroot");
        let home = dir.join("home");
        let out = dir.join("out");
        fs::create_dir_all(&home).unwrap();

        let scheme_path = dir.join("scheme.toml");
        fs::write(&scheme_path, "[colors]\nprimary = '#FF0000'\n").unwrap();

        let template_path = dir.join("template.txt");
        fs::write(&template_path, "{{hex:colors.primary}}").unwrap();

        let config_path = dir.join("config.toml");
        fs::write(
            &config_path,
            format!(
                "[entry]\ntemplate = \"{}\"\ndestination = \"~/.config/x/out.txt\"\n",
                template_path.display()
            ),
        )
        .unwrap();

        let options = RunOptions {
            config_path,
            schemes_dir: PathBuf::new(),
            dest_root: Some(out.clone()),
            home,
            cwd: dir.clone(),
            no_hooks: false,
            dry_run: false,
            diff: false,
            verbose: false,
            quiet: false,
        };
        run_scheme_file(&options, &scheme_path).unwrap();

        assert_eq!(
            fs::read_to_string(out.join(".config/x/out.txt")).unwrap(),
            "FF0000"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_dry_run_writes_nothing_and_runs_no_hook() {
        let dir = unique_temp_dir("dryrun");
        let sentinel = dir.join("sentinel");

        let scheme_path = dir.join("scheme.toml");
        fs::write(&scheme_path, "[colors]\nprimary = '#FF0000'\n").unwrap();

        let template_path = dir.join("template.txt");
        fs::write(&template_path, "{{hex:colors.primary}}").unwrap();

        let dest_path = dir.join("out.txt");
        let config_path = dir.join("config.toml");
        fs::write(
            &config_path,
            format!(
                "[entry]\ntemplate = \"{}\"\ndestination = \"{}\"\npost_hook = \"touch {}\"\n",
                template_path.display(),
                dest_path.display(),
                sentinel.display()
            ),
        )
        .unwrap();

        let mut options = test_options(&config_path);
        options.dry_run = true;
        run_scheme_file(&options, &scheme_path).unwrap();

        assert!(!dest_path.exists(), "dry-run must not write output");
        assert!(!sentinel.exists(), "dry-run must not run post-hooks");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_no_hooks_writes_output_but_skips_hook() {
        let dir = unique_temp_dir("nohooks");
        let sentinel = dir.join("sentinel");

        let scheme_path = dir.join("scheme.toml");
        fs::write(&scheme_path, "[colors]\nprimary = '#FF0000'\n").unwrap();

        let template_path = dir.join("template.txt");
        fs::write(&template_path, "{{hex:colors.primary}}").unwrap();

        let dest_path = dir.join("out.txt");
        let config_path = dir.join("config.toml");
        fs::write(
            &config_path,
            format!(
                "[entry]\ntemplate = \"{}\"\ndestination = \"{}\"\npost_hook = \"touch {}\"\n",
                template_path.display(),
                dest_path.display(),
                sentinel.display()
            ),
        )
        .unwrap();

        let mut options = test_options(&config_path);
        options.no_hooks = true;
        run_scheme_file(&options, &scheme_path).unwrap();

        assert_eq!(fs::read_to_string(&dest_path).unwrap(), "FF0000");
        assert!(!sentinel.exists(), "--no-hooks must not run post-hooks");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_hooks_run_by_default() {
        let dir = unique_temp_dir("hooks");
        let sentinel = dir.join("sentinel");

        let scheme_path = dir.join("scheme.toml");
        fs::write(&scheme_path, "[colors]\nprimary = '#FF0000'\n").unwrap();

        let template_path = dir.join("template.txt");
        fs::write(&template_path, "{{hex:colors.primary}}").unwrap();

        let dest_path = dir.join("out.txt");
        let config_path = dir.join("config.toml");
        fs::write(
            &config_path,
            format!(
                "[entry]\ntemplate = \"{}\"\ndestination = \"{}\"\npost_hook = \"touch {}\"\n",
                template_path.display(),
                dest_path.display(),
                sentinel.display()
            ),
        )
        .unwrap();

        let options = test_options(&config_path);
        run_scheme_file(&options, &scheme_path).unwrap();

        assert!(sentinel.exists(), "post-hook should run without --no-hooks");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_run_post_hook_reports_failure() {
        let table = test_toml();
        let engine = TemplateEngine::new(&table);
        let mut definitions = Vec::new();
        let regex = Regex::new(TEMPLATE_EXPR_REGEX_STR).unwrap();

        let err = run_post_hook(
            "entry",
            "exit 3",
            &engine,
            &mut definitions,
            &regex,
            false,
            false,
        )
        .unwrap_err();
        assert!(err.contains("non-zero"), "got: {}", err);
    }

    #[test]
    fn test_run_scheme_file_continues_after_hook_failure() {
        let dir = unique_temp_dir("hookfail");

        let scheme_path = dir.join("scheme.toml");
        fs::write(&scheme_path, "[colors]\nprimary = '#FF0000'\n").unwrap();

        let template_path = dir.join("template.txt");
        fs::write(&template_path, "{{hex:colors.primary}}").unwrap();

        let dest_a = dir.join("a.txt");
        let dest_b = dir.join("b.txt");
        let config_path = dir.join("config.toml");
        fs::write(
            &config_path,
            format!(
                "[alpha]\ntemplate = \"{t}\"\ndestination = \"{a}\"\npost_hook = \"exit 1\"\n\n\
                 [beta]\ntemplate = \"{t}\"\ndestination = \"{b}\"\n",
                t = template_path.display(),
                a = dest_a.display(),
                b = dest_b.display(),
            ),
        )
        .unwrap();

        let options = test_options(&config_path);
        let result = run_scheme_file(&options, &scheme_path);

        assert!(
            result.is_err(),
            "a failed post-hook must surface as an error"
        );
        assert!(dest_a.exists(), "entry before the failure still written");
        assert!(dest_b.exists(), "entry after the failure still written");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_missing_scheme_keys_warns_without_fallbacks_only() {
        let dir = unique_temp_dir("schemecheck");
        let config_path = dir.join("config.toml");
        fs::write(
            &config_path,
            format!(
                "[single]\ntemplate = \"{single}\"\ndestination = \"/tmp/x\"\n\n\
                 [fallback]\ntemplate = \"{fallback}\"\ndestination = \"/tmp/y\"\n",
                single = dir.join("single.txt").display(),
                fallback = dir.join("fallback.txt").display(),
            ),
        )
        .unwrap();
        fs::write(dir.join("single.txt"), "{{hex:colors.accent}}").unwrap();
        fs::write(
            dir.join("fallback.txt"),
            "{{hex:colors.accent || hex:colors.primary}}",
        )
        .unwrap();

        let scheme = "[colors]\nprimary = '#FF0000'\n".parse::<Table>().unwrap();
        let engine = TemplateEngine::new(&scheme);
        let config = load_config_from_path(&config_path).unwrap();
        let options = test_options(&config_path);
        let regex = Regex::new(TEMPLATE_EXPR_REGEX_STR).unwrap();

        let warnings = missing_scheme_keys(&engine, &config, &options, &regex);

        assert_eq!(warnings.len(), 1, "got: {:?}", warnings);
        assert!(
            warnings[0].contains("colors.accent"),
            "got: {}",
            warnings[0]
        );
        assert!(warnings[0].contains("[single]"), "got: {}", warnings[0]);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_levenshtein_distance() {
        assert_eq!(levenshtein("", ""), 0);
        assert_eq!(levenshtein("gruvbox", "gruvbox"), 0);
        assert_eq!(levenshtein("kitten", "sitting"), 3);
        assert_eq!(levenshtein("gruvbo", "gruvbox"), 1);
    }

    #[test]
    fn test_suggest_scheme_names_prefers_close_matches() {
        let available = vec![
            "Catppuccin".to_string(),
            "Gruvbox".to_string(),
            "Tokyo Night".to_string(),
        ];

        assert_eq!(
            suggest_scheme_names("gruvbo", &available),
            vec!["Gruvbox".to_string()]
        );
        assert_eq!(
            suggest_scheme_names("catppucin", &available),
            vec!["Catppuccin".to_string()]
        );
        assert!(suggest_scheme_names("completely-different", &available).is_empty());
    }

    #[test]
    fn test_scheme_not_found_message_includes_suggestion_and_list_hint() {
        let dir = unique_temp_dir("schemesuggest");
        fs::write(dir.join("Gruvbox.toml"), "").unwrap();
        fs::write(dir.join("Catppuccin.toml"), "").unwrap();

        let message = scheme_not_found_message("Gruvbo", &dir, &dir.join("Gruvbo.toml"));

        assert!(
            message.contains("Scheme 'Gruvbo' not found"),
            "got: {message}"
        );
        assert!(message.contains("Did you mean: Gruvbox?"), "got: {message}");
        assert!(message.contains("colourme --list"), "got: {message}");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_run_with_options_reports_missing_schemes_dir() {
        let dir = unique_temp_dir("noschemesdir");
        let mut options = test_options(&dir.join("config.toml"));
        options.schemes_dir = dir.join("missing");

        let error = run_with_options(&options, "Gruvbox").unwrap_err();
        assert!(error.contains("Schemes directory"), "got: {error}");
        assert!(error.contains("--schemes-dir"), "got: {error}");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_run_with_options_reports_missing_scheme_with_suggestion() {
        let dir = unique_temp_dir("missingscheme");
        fs::write(dir.join("Gruvbox.toml"), "").unwrap();

        let mut options = test_options(&dir.join("config.toml"));
        options.schemes_dir = dir.clone();

        let error = run_with_options(&options, "Gruvbo").unwrap_err();
        assert!(error.contains("Did you mean: Gruvbox?"), "got: {error}");

        fs::remove_dir_all(&dir).ok();
    }
}
