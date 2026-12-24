//! `off` then `undo` on a throwaway config must leave it exactly as it was.
use std::{fs, process::Command};

#[test]
fn off_then_undo_restores_everything() {
    let dir = std::env::temp_dir().join(format!("skillpurge-test-{}", std::process::id()));
    for sub in ["projects", "skills/idle", "skills/busy"] {
        fs::create_dir_all(dir.join(sub)).unwrap();
    }
    fs::write(dir.join("skills/idle/SKILL.md"), "idle").unwrap();
    fs::write(dir.join("skills/busy/SKILL.md"), "busy").unwrap();
    fs::write(
        dir.join("projects/a.jsonl"),
        r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Skill","input":{"skill":"busy"}}]}}"#,
    )
    .unwrap();
    let config = serde_json::json!({
        "z": 1,
        "mcpServers": {"old": {"command": "x", "env": {"KEY": "secret"}}},
        "projects": {"C:/p": {"mcpServers": {"old": {"command": "y"}}}}
    });
    let text = serde_json::to_string_pretty(&config).unwrap();
    fs::write(dir.join(".claude.json"), &text).unwrap();

    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_skillpurge"))
            .args(args)
            .env("CLAUDE_CONFIG_DIR", &dir)
            .output()
            .unwrap();
        assert!(
            args[0] != "off" || !String::from_utf8_lossy(&out.stdout).contains("Skills,"),
            "off must not print the report"
        );
        out.status.code()
    };
    assert_eq!(
        run(&["off", "busy", "--yes"]),
        Some(1),
        "used items cannot be turned off"
    );
    assert_eq!(run(&["off", "idle", "old", "--yes"]), Some(0));
    assert!(dir.join("skills-off/idle/SKILL.md").is_file());
    assert!(dir.join("skills/busy").is_dir());
    assert!(
        !fs::read_to_string(dir.join(".claude.json"))
            .unwrap()
            .contains("command")
    );

    assert_eq!(run(&["undo"]), Some(0));
    assert!(dir.join("skills/idle/SKILL.md").is_file());
    assert_eq!(fs::read_to_string(dir.join(".claude.json")).unwrap(), text);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn plugins_turn_off_and_single_items_come_back() {
    let dir = std::env::temp_dir().join(format!("skillpurge-test-on-{}", std::process::id()));
    let plugin = dir.join("plugins/cache/demo");
    for sub in [dir.join("projects"), dir.join("skills/idle"), plugin.join("skills")] {
        fs::create_dir_all(sub).unwrap();
    }
    fs::write(dir.join("skills/idle/SKILL.md"), "idle").unwrap();
    fs::write(dir.join("projects/a.jsonl"), "{}").unwrap();
    let installed = serde_json::json!({"plugins": {"demo@market": [{"installPath": plugin}]}});
    fs::write(dir.join("plugins/installed_plugins.json"), installed.to_string()).unwrap();
    let settings =
        serde_json::to_string_pretty(&serde_json::json!({"z": 1, "enabledPlugins": {"demo@market": true}})).unwrap();
    fs::write(dir.join("settings.json"), &settings).unwrap();

    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_skillpurge"))
            .args(args)
            .env("CLAUDE_CONFIG_DIR", &dir)
            .output()
            .unwrap();
        (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let settings_now = || fs::read_to_string(dir.join("settings.json")).unwrap();

    assert_eq!(run(&["off", "idle", "demo@market", "--yes"]).0, Some(0));
    assert!(settings_now().contains("false"));
    let listed = run(&["off-list"]).1;
    assert!(listed.contains("idle") && listed.contains("demo@market"));

    assert_eq!(run(&["on", "demo@market"]).0, Some(0));
    assert_eq!(settings_now(), settings);
    assert!(dir.join("skills-off/idle").is_dir(), "`on` must not touch the others");
    assert!(!run(&["off-list"]).1.contains("demo@market"));
    assert_eq!(run(&["on", "demo@market"]).0, Some(1), "already on");

    assert_eq!(run(&["undo"]).0, Some(0));
    assert!(dir.join("skills/idle/SKILL.md").is_file());
    assert!(run(&["off-list"]).1.contains("Nothing is turned off"));
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn a_symlinked_settings_file_stays_a_symlink() {
    let dir = std::env::temp_dir().join(format!("skillpurge-test-link-{}", std::process::id()));
    fs::create_dir_all(dir.join("projects")).unwrap();
    fs::create_dir_all(dir.join("plugins/demo/skills")).unwrap();
    fs::write(dir.join("projects/a.jsonl"), "{}").unwrap();
    let installed = serde_json::json!({"plugins": {"demo@m": [{"installPath": dir.join("plugins/demo")}]}});
    fs::write(dir.join("plugins/installed_plugins.json"), installed.to_string()).unwrap();
    fs::write(dir.join("dotfiles.json"), r#"{"enabledPlugins":{"demo@m":true}}"#).unwrap();
    std::os::unix::fs::symlink(dir.join("dotfiles.json"), dir.join("settings.json")).unwrap();

    let status = Command::new(env!("CARGO_BIN_EXE_skillpurge"))
        .args(["off", "demo@m", "--yes"])
        .env("CLAUDE_CONFIG_DIR", &dir)
        .status()
        .unwrap();
    assert!(status.success());
    assert!(
        fs::symlink_metadata(dir.join("settings.json"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(fs::read_to_string(dir.join("dotfiles.json")).unwrap().contains("false"));
    fs::remove_dir_all(&dir).unwrap();
}
