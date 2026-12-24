//! Turning things off and back on. Nothing is deleted: every change is journaled first.
use serde_json::{Map, Value, json};
use std::{fs, io, io::Write, path::Path};

pub struct Item {
    pub kind: &'static str,
    pub name: String,
}

type Result<T = ()> = std::result::Result<T, String>;

/// Strict read: a file we cannot parse must never be overwritten.
fn read(path: &Path) -> Result<Value> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("cannot parse {}: {e}", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Value::Null),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// Atomic write, private to the user: these files can hold API keys.
fn write(path: &Path, value: &Value) -> Result {
    let fail = |e: io::Error| format!("cannot write {}: {e}", path.display());
    // Write through a symlink (dotfiles), do not replace the link with a file.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let tmp = target.with_extension("skillpurge-tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    options
        .open(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(fail)?;
    // Keep the permissions the file already had.
    if let Ok(meta) = fs::metadata(&target) {
        fs::set_permissions(&tmp, meta.permissions()).map_err(fail)?;
    }
    fs::rename(&tmp, &target).map_err(fail)
}

/// Keeps a copy of the file as it was before the latest change.
fn backup(dir: &Path, path: &Path) -> Result {
    if let (true, Some(name)) = (path.is_file(), path.file_name()) {
        let copy = dir.join("skillpurge").join(name).with_extension("json.bak");
        fs::copy(path, &copy).map_err(|e| format!("cannot back up {}: {e}", path.display()))?;
    }
    Ok(())
}

/// The `mcpServers` map of the user scope, or of one project.
fn servers<'a>(config: &'a mut Value, project: &Value) -> Option<&'a mut Map<String, Value>> {
    let scope = match project.as_str() {
        Some(p) => config.get_mut("projects")?.get_mut(p)?,
        None => config,
    };
    scope
        .as_object_mut()?
        .entry("mcpServers")
        .or_insert_with(|| json!({}))
        .as_object_mut()
}

pub fn selected<'a>(items: &'a [Item], wanted: &[String]) -> Result<Vec<&'a Item>> {
    let mut picked: Vec<&Item> = Vec::new();
    for w in wanted {
        let matches: Vec<&Item> = match w.parse::<usize>() {
            Ok(n) => items.get(n.wrapping_sub(1)).into_iter().collect(),
            Err(_) => items.iter().filter(|i| &i.name == w).collect(),
        };
        if matches.is_empty() {
            return Err(format!("`{w}` is not in the unused list; nothing was changed"));
        }
        for item in matches {
            if !picked.iter().any(|p| std::ptr::eq(*p, item)) {
                picked.push(item);
            }
        }
    }
    Ok(picked)
}

pub fn off(dir: &Path, config_path: &Path, picked: &[&Item], yes: bool) -> Result {
    out!("\nTurning off:");
    for item in picked {
        out!("  {:<7}{}", item.kind, item.name);
    }
    if !yes {
        // Claude Code rewrites .claude.json while open; the other changes are safe.
        if picked.iter().any(|i| i.kind == "mcp") {
            out!("\nClose Claude Code first: it can overwrite MCP changes.");
        }
        out!("\nContinue? [y/N]");
        let mut answer = String::new();
        io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
        if !matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
            out!("Nothing was changed.");
            return Ok(());
        }
    }

    let settings_path = dir.join("settings.json");
    let (mut config, mut settings) = (read(config_path)?, read(&settings_path)?);
    let (mut entries, mut moves) = (Vec::new(), Vec::new());
    for item in picked {
        match item.kind {
            "skill" => {
                let (from, to) = (
                    dir.join("skills").join(&item.name),
                    dir.join("skills-off").join(&item.name),
                );
                if to.exists() {
                    return Err(format!("{} already exists; nothing was changed", to.display()));
                }
                moves.push((from, to));
                entries.push(json!({"kind": "skill", "name": item.name}));
            }
            "mcp" => {
                let projects = config["projects"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, _)| json!(k));
                for project in std::iter::once(Value::Null).chain(projects).collect::<Vec<_>>() {
                    let scope = project.as_str().map_or(&config, |p| &config["projects"][p]);
                    if scope["mcpServers"].get(&item.name).is_none() {
                        continue;
                    }
                    let value = servers(&mut config, &project).and_then(|m| m.shift_remove(&item.name));
                    entries.push(json!({"kind": "mcp", "name": item.name, "project": project, "value": value}));
                }
            }
            _ => {
                settings["enabledPlugins"][&item.name] = json!(false);
                entries.push(json!({"kind": "plugin", "name": item.name}));
            }
        }
    }

    fs::create_dir_all(dir.join("skillpurge")).map_err(|e| e.to_string())?;
    let mut journal = read_journal(dir)?;
    journal.push(Value::Array(entries.clone()));
    // Journal before touching anything, so `undo` works even if a later step fails.
    write_journal(dir, journal)?;

    if entries.iter().any(|e| e["kind"] == "mcp") {
        backup(dir, config_path)?;
        write(config_path, &config)?;
    }
    if entries.iter().any(|e| e["kind"] == "plugin") {
        backup(dir, &settings_path)?;
        write(&settings_path, &settings)?;
    }
    for (from, to) in moves {
        fs::create_dir_all(dir.join("skills-off")).map_err(|e| e.to_string())?;
        fs::rename(&from, &to).map_err(|e| format!("cannot move {}: {e}. Run `skillpurge undo`", from.display()))?;
    }
    out!("Done. It applies to new Claude Code sessions. Undo with: skillpurge undo");
    Ok(())
}

fn read_journal(dir: &Path) -> Result<Vec<Value>> {
    Ok(read(&dir.join("skillpurge/journal.json"))?
        .as_array()
        .cloned()
        .unwrap_or_default())
}

fn write_journal(dir: &Path, journal: Vec<Value>) -> Result {
    write(&dir.join("skillpurge/journal.json"), &Value::Array(journal))
}

fn matches(entry: &Value, kind: &str, name: &str) -> bool {
    entry["kind"] == kind && entry["name"] == name
}

/// What is off right now according to the journal, sorted and without repeats.
fn turned_off(journal: &[Value]) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = journal
        .iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|e| Some((e["kind"].as_str()?.to_string(), e["name"].as_str()?.to_string())))
        .collect();
    // Same order as the main list: skills, MCP servers, plugins.
    all.sort_by_key(|(kind, name)| (["skill", "mcp", "plugin"].iter().position(|k| k == kind), name.clone()));
    all.dedup();
    all
}

/// Puts the entries back, newest first. The journal is left to the caller.
fn restore(dir: &Path, config_path: &Path, entries: &[Value]) -> Result {
    let settings_path = dir.join("settings.json");
    let (mut config, mut settings) = (read(config_path)?, read(&settings_path)?);
    let (mut config_changed, mut settings_changed) = (false, false);
    let mut done: Vec<(&str, &str)> = Vec::new();
    for entry in entries.iter().rev() {
        let (kind, name) = (
            entry["kind"].as_str().unwrap_or(""),
            entry["name"].as_str().unwrap_or(""),
        );
        match kind {
            "skill" => {
                let (from, to) = (dir.join("skills-off").join(name), dir.join("skills").join(name));
                // Missing source: it was never moved, or is already back.
                if fs::symlink_metadata(&from).is_ok() {
                    if to.exists() {
                        return Err(format!("{} already exists; move it away and retry", to.display()));
                    }
                    fs::rename(&from, &to).map_err(|e| format!("cannot restore {name}: {e}"))?;
                }
            }
            "mcp" => {
                let map = servers(&mut config, &entry["project"])
                    .ok_or_else(|| format!("the project of MCP server {name} is gone from the config"))?;
                // A server added again since then wins over the old one.
                map.entry(name).or_insert_with(|| entry["value"].clone());
                config_changed = true;
            }
            "plugin" => {
                settings["enabledPlugins"][name] = json!(true);
                settings_changed = true;
            }
            _ => return Err(format!("unknown entry in the journal: {entry}")),
        }
        if !done.contains(&(kind, name)) {
            done.push((kind, name));
            out!("Restored {name}");
        }
    }
    if config_changed {
        backup(dir, config_path)?;
        write(config_path, &config)?;
    }
    if settings_changed {
        backup(dir, &settings_path)?;
        write(&settings_path, &settings)?;
    }
    Ok(())
}

pub fn undo(dir: &Path, config_path: &Path) -> Result {
    let mut journal = read_journal(dir)?;
    let Some(last) = journal.pop() else {
        out!("Nothing to undo.");
        return Ok(());
    };
    restore(dir, config_path, last.as_array().map_or(&[][..], Vec::as_slice))?;
    write_journal(dir, journal)
}

pub fn off_list(dir: &Path) -> Result {
    let off = turned_off(&read_journal(dir)?);
    if off.is_empty() {
        out!("Nothing is turned off.");
        return Ok(());
    }
    out!("Turned off ({})\n", off.len());
    for (i, (kind, name)) in off.iter().enumerate() {
        out!("{:>4}  {kind:<7}{name}", i + 1);
    }
    out!("\nTurn back on: skillpurge on <number|name>");
    Ok(())
}

/// Restores only the named items, wherever they are in the journal.
pub fn on(dir: &Path, config_path: &Path, wanted: &[String]) -> Result {
    let mut journal = read_journal(dir)?;
    let off = turned_off(&journal);
    let mut picked: Vec<&(String, String)> = Vec::new();
    for w in wanted {
        let found: Vec<_> = match w.parse::<usize>() {
            Ok(n) => off.get(n.wrapping_sub(1)).into_iter().collect(),
            Err(_) => off.iter().filter(|(_, name)| name == w).collect(),
        };
        if found.is_empty() {
            return Err(format!("`{w}` is not turned off; nothing was changed"));
        }
        picked.extend(found);
    }
    let is_picked = |e: &Value| picked.iter().any(|(kind, name)| matches(e, kind, name));
    let entries: Vec<Value> = journal
        .iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|e| is_picked(e))
        .cloned()
        .collect();
    restore(dir, config_path, &entries)?;
    for batch in journal.iter_mut().filter_map(Value::as_array_mut) {
        batch.retain(|e| !is_picked(e));
    }
    journal.retain(|batch| batch.as_array().is_some_and(|b| !b.is_empty()));
    write_journal(dir, journal)
}
