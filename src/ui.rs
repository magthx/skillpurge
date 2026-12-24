//! What the terminal shows. Keep it short: a count, the names, how to undo.
use crate::{Report, change};
use crossterm::terminal;
use inquire::{InquireError, MultiSelect, list_option::ListOption};
use std::path::Path;

/// A few words from a skill description: what it is for, without the trigger phrasing.
fn gist(description: &str) -> String {
    let text = description.trim().trim_matches(['"', '\'']);
    let text = [
        "When the user wants to ",
        "When the user wants ",
        "Use this skill when ",
        "Use when ",
    ]
    .iter()
    .find_map(|p| text.strip_prefix(p))
    .unwrap_or(text);
    let end = [", or asks", ". ", ": ", " — "]
        .iter()
        .filter_map(|stop| text.find(stop))
        .min()
        .unwrap_or(text.len());
    let mut short: String = text[..end].trim_end_matches('.').chars().take(50).collect();
    if short.chars().count() < text[..end].trim_end_matches('.').chars().count() {
        // Do not cut a word in half.
        short.truncate(short.rfind(' ').unwrap_or(short.len()));
        short.push('…');
    }
    let mut chars = short.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

fn about(dir: &Path, item: &change::Item) -> String {
    match item.kind {
        "mcp" => "Connection to another app (MCP server)".into(),
        "plugin" => "Plugin".into(),
        _ => {
            let text =
                std::fs::read_to_string(dir.join("skills").join(&item.name).join("SKILL.md")).unwrap_or_default();
            let mut lines = text.lines();
            let value = lines.find_map(|l| l.strip_prefix("description:")).unwrap_or("").trim();
            // `>` and `|` put the text on the following line.
            gist(if value.starts_with(['>', '|']) {
                lines.next().unwrap_or("")
            } else {
                value
            })
        }
    }
}

/// One line per item, cut to the window so it never wraps.
fn row(dir: &Path, item: &change::Item) -> String {
    let width = terminal::size().map_or(100, |(w, _)| w as usize).saturating_sub(10);
    format!("{:<26} {}", item.name, about(dir, item))
        .chars()
        .take(width)
        .collect()
}

/// "Unused in the last 29 days: 60 skills, 3 MCP servers"
fn headline(report: &Report) -> String {
    let counts: Vec<String> = report
        .totals
        .iter()
        .filter(|t| t.1 > 0)
        .map(|&(label, unused, _)| {
            let noun = if label == "MCP servers" {
                label.to_string()
            } else {
                label.to_lowercase()
            };
            let noun = if unused == 1 { noun.trim_end_matches('s') } else { &noun };
            format!("{unused} {noun}")
        })
        .collect();
    let what = if counts.is_empty() {
        "nothing".to_string()
    } else {
        counts.join(", ")
    };
    format!("Unused in the last {} days: {what}", report.days)
}

pub fn list(dir: &Path, report: &Report) {
    out!("{}", headline(report));
    let mut next = 1;
    for (label, unused, total) in report.totals.into_iter().filter(|t| t.1 > 0) {
        out!("\n{label} ({unused} of {total})");
        for item in &report.items[next - 1..next - 1 + unused] {
            out!("{next:>4}  {}", row(dir, item));
            next += 1;
        }
    }
    if !report.items.is_empty() {
        out!("\nTurn off: skillpurge off <number|name>");
    }
}

pub fn pick(dir: &Path, config: &Path, report: &Report) -> Result<(), String> {
    out!("{}", headline(report));
    if report.items.is_empty() {
        return Ok(());
    }
    let height = terminal::size().map_or(30, |(_, h)| h as usize);
    let count = |picked: &[ListOption<&String>]| format!("{} selected", picked.len());
    let answer = MultiSelect::new(
        "Which ones do you want to turn off?",
        report.items.iter().map(|i| row(dir, i)).collect(),
    )
    .with_page_size(height.saturating_sub(6).clamp(5, 15))
    .with_help_message("space select · → all · type to search · enter ok · esc quit")
    .with_formatter(&count)
    .raw_prompt();
    let picked: Vec<&change::Item> = match answer {
        Ok(options) => options.iter().map(|o| &report.items[o.index]).collect(),
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => Vec::new(),
        Err(e) => return Err(e.to_string()),
    };
    if picked.is_empty() {
        out!("Nothing was changed.");
        return Ok(());
    }
    change::off(dir, config, &picked, false)
}

#[cfg(test)]
mod tests {
    #[test]
    fn headline_names_what_is_counted() {
        let mut report = crate::Report {
            days: 29,
            ..Default::default()
        };
        report.totals = [("Skills", 60, 62), ("MCP servers", 1, 5), ("Plugins", 0, 2)];
        assert_eq!(
            super::headline(&report),
            "Unused in the last 29 days: 60 skills, 1 MCP server"
        );
    }

    #[test]
    fn gist_keeps_only_the_purpose() {
        let long = "When the user wants to plan, run, or read A/B tests, or asks a judgement call";
        assert_eq!(super::gist(long), "Plan, run, or read A/B tests");
        assert_eq!(super::gist(""), "");
    }
}
