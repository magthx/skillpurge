//! skillpurge: list the Claude Code skills, MCP servers and plugins you never use, and turn them off.
use change::Item;
use serde_json::Value;
use std::io::{BufRead, IsTerminal};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{collections::HashSet, env, fs, path::Path, path::PathBuf, time::SystemTime};

/// println! panics when the pipe is closed early (`| head`); just stop instead.
macro_rules! out {
    ($($t:tt)*) => {
        if std::io::Write::write_fmt(&mut std::io::stdout(), format_args!("{}\n", format_args!($($t)*))).is_err() {
            std::process::exit(0);
        }
    };
}

// Declared after `out!` so the module can use it.
mod change;
mod ui;

/// Claude Code turns every other character into `_` in tool names.
fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn skill_key(name: &str) -> String {
    format!("skill:{}", name.trim_start_matches('/'))
}

/// Adds to `used` whatever one transcript line shows as actually invoked.
/// Only real tool calls and typed slash commands count, never text that mentions them.
fn scan_line(line: &str, used: &mut HashSet<String>) {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return;
    };
    let content = &v["message"]["content"];
    if v["type"] == "user"
        && let Some(text) = content.as_str().filter(|t| t.starts_with("<command-"))
        && let Some(rest) = text.split("<command-name>").nth(1)
    {
        used.insert(skill_key(rest.split('<').next().unwrap_or("")));
    }
    if v["type"] != "assistant" {
        return;
    }
    for block in content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "tool_use")
    {
        let name = block["name"].as_str().unwrap_or("");
        if let Some(rest) = name.strip_prefix("mcp__") {
            used.insert(format!("mcp:{}", rest.split("__").next().unwrap_or("")));
        } else if name == "Skill" {
            if let Some(s) = block["input"]["skill"].as_str() {
                used.insert(skill_key(s));
            }
        } else if name == "Read" {
            // Subagents sometimes read a skill file directly instead of calling it.
            let path = block["input"]["file_path"].as_str().unwrap_or("").replace('\\', "/");
            if let Some(dir) = path.strip_suffix("/SKILL.md").and_then(|p| p.rsplit('/').next()) {
                used.insert(skill_key(dir));
            }
        }
    }
}

fn json(path: &Path) -> Value {
    let Ok(text) = fs::read_to_string(path) else {
        return Value::Null;
    };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        eprintln!("warning: cannot read {}: {e}", path.display());
        Value::Null
    })
}

/// Every .jsonl under `dir`.
fn transcripts(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            transcripts(&path, found);
        } else if path.extension().is_some_and(|e| e == "jsonl") {
            found.push(path);
        }
    }
}

fn scan_file(path: &Path, used: &mut HashSet<String>) {
    let Ok(file) = fs::File::open(path) else { return };
    let mut reader = std::io::BufReader::new(file);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => return,
            // Parsing JSON is the slow part: skip lines that cannot hold a call.
            Ok(_) if line.contains("\"tool_use\"") || line.contains("<command-name>") => scan_line(&line, used),
            Ok(_) => {}
            // Not UTF-8: the bytes are consumed, carry on with the next line.
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {}
            Err(_) => return,
        }
    }
}

/// Reads the history on all cores: it can be hundreds of megabytes.
fn scan_history(files: &[PathBuf]) -> HashSet<String> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut used = HashSet::new();
                    while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                        scan_file(path, &mut used);
                    }
                    used
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("history reader panicked"))
            .collect()
    })
}

/// A plugin with hooks, or with nothing that gets "called", leaves no trace of use.
fn measurable(install: &Path) -> bool {
    !install.join("hooks").exists()
        && ["skills", "commands", "agents", ".mcp.json"]
            .iter()
            .any(|p| install.join(p).exists())
}

#[derive(Default)]
pub struct Report {
    /// Unused things that can be turned off, grouped by kind and sorted by name.
    pub items: Vec<Item>,
    /// (label, unused, total) for skills, MCP servers and plugins.
    pub totals: [(&'static str, usize, usize); 3],
    pub days: u64,
}

fn scan(dir: &Path, config_path: &Path) -> Result<Report, String> {
    let mut report = Report::default();
    let mut files = Vec::new();
    transcripts(&dir.join("projects"), &mut files);
    if files.is_empty() {
        return Err(format!(
            "no Claude Code history in {}; cannot tell what is unused",
            dir.display()
        ));
    }
    let oldest = files
        .iter()
        .filter_map(|f| f.metadata().and_then(|m| m.modified()).ok())
        .min();
    let oldest = oldest.unwrap_or_else(SystemTime::now);
    report.days = oldest.elapsed().map_or(0, |d| d.as_secs() / 86_400);

    let used = scan_history(&files);

    let skills: Vec<String> = fs::read_dir(dir.join("skills"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("SKILL.md").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let total = skills.len();
    let mut unused: Vec<_> = skills.into_iter().filter(|s| !used.contains(&skill_key(s))).collect();
    unused.sort();
    report.totals[0] = ("Skills", unused.len(), total);
    report
        .items
        .extend(unused.into_iter().map(|name| Item { kind: "skill", name }));

    let config = json(config_path);
    let mut servers = HashSet::new();
    let scopes = std::iter::once(&config).chain(config["projects"].as_object().into_iter().flat_map(|p| p.values()));
    for scope in scopes {
        servers.extend(
            scope["mcpServers"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.keys().cloned()),
        );
    }
    let total = servers.len();
    let mut unused: Vec<_> = servers
        .into_iter()
        .filter(|s| !used.contains(&format!("mcp:{}", sanitize(s))))
        .collect();
    unused.sort();
    report.totals[1] = ("MCP servers", unused.len(), total);
    report
        .items
        .extend(unused.into_iter().map(|name| Item { kind: "mcp", name }));

    let installed = json(&dir.join("plugins/installed_plugins.json"));
    let settings = json(&dir.join("settings.json"));
    let (mut unused, mut total) = (Vec::new(), 0);
    for (id, on) in settings["enabledPlugins"].as_object().into_iter().flatten() {
        if on != &Value::Bool(true) {
            continue;
        }
        total += 1;
        let name = id.split('@').next().unwrap_or(id);
        let skill = format!("skill:{name}:");
        let mcp = format!("mcp:plugin_{}_", sanitize(name));
        if used.iter().any(|u| u.starts_with(&skill) || u.starts_with(&mcp)) {
            continue;
        }
        match installed["plugins"][id][0]["installPath"].as_str() {
            Some(p) if measurable(Path::new(p)) => unused.push(id.clone()),
            // Use of a plugin with hooks leaves no trace: leave it alone.
            _ => {}
        }
    }
    unused.sort();
    report.totals[2] = ("Plugins", unused.len(), total);
    report
        .items
        .extend(unused.into_iter().map(|name| Item { kind: "plugin", name }));
    Ok(report)
}

const USAGE: &str = "usage: skillpurge                      pick what to turn off, with the arrow keys
       skillpurge list                  just show what you never use
       skillpurge off <number|name>...  turn those off (asks first; --yes skips the question)
       skillpurge off-list              show what is turned off
       skillpurge on <number|name>...   turn those back on
       skillpurge undo                  restore what the last `off` turned off

options:
       -h, --help                       show this help
       -V, --version                    show the version";

fn run(dir: &Path, config: &Path, args: &[String], yes: bool) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => {
            out!("{}\n\n{USAGE}", env!("CARGO_PKG_DESCRIPTION"));
            Ok(())
        }
        Some("-V" | "--version") => {
            out!("skillpurge {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        None if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() => {
            ui::pick(dir, config, &scan(dir, config)?)
        }
        None | Some("list") if args.len() <= 1 => {
            ui::list(dir, &scan(dir, config)?);
            Ok(())
        }
        Some("off") if args.len() > 1 => {
            let report = scan(dir, config)?;
            change::off(dir, config, &change::selected(&report.items, &args[1..])?, yes)
        }
        Some("off-list") if args.len() == 1 => change::off_list(dir),
        Some("on") if args.len() > 1 => change::on(dir, config, &args[1..]),
        Some("undo") if args.len() == 1 => change::undo(dir, config),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

fn main() {
    let Some(home) = env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
    else {
        eprintln!("error: no home directory");
        std::process::exit(1);
    };
    let custom = env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
    let dir = custom.clone().unwrap_or_else(|| home.join(".claude"));
    let config = custom.unwrap_or(home).join(".claude.json");

    let mut args: Vec<String> = env::args().skip(1).collect();
    let yes = args.iter().any(|a| a == "--yes");
    args.retain(|a| a != "--yes");
    if let Err(e) = run(&dir, &config, &args, yes) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_real_calls_and_ignores_mentions() {
        let mut used = HashSet::new();
        for line in [
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"mcp__n8n-local__run","input":{}}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Skill","input":{"skill":"cro"}}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read","input":{"file_path":"C:\\x\\skills\\ads\\SKILL.md"}}]}}"#,
            r#"{"type":"user","message":{"content":"<command-name>/video</command-name>"}}"#,
            r#"{"type":"user","message":{"content":"text quoting <command-name>/nope</command-name>"}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"mcp__fake__x"}]}}"#,
        ] {
            scan_line(line, &mut used);
        }
        let expected = ["mcp:n8n-local", "skill:cro", "skill:ads", "skill:video"].map(String::from);
        assert_eq!(used, HashSet::from(expected));
        assert_eq!(sanitize("my server.io"), "my_server_io");
    }
}
