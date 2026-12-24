# skillpurge

[English](README.md) | [Español](README.es.md) | [简体中文](README.zh-CN.md)

**Turn off the skills, MCP servers and plugins your Claude Code never uses.** It reads your local history, shows what was never called and lets you switch it off. Nothing is deleted, and nothing leaves your machine.

![skillpurge listing unused skills, turning three off and restoring them](assets/demo.gif)

## Install

One line, then type `skillpurge` from any folder.

Windows (PowerShell):

```
irm https://raw.githubusercontent.com/magthx/skillpurge/main/install.ps1 | iex
```

Linux and macOS:

```
curl -fsSL https://raw.githubusercontent.com/magthx/skillpurge/main/install.sh | sh
```

To uninstall, delete `skillpurge.exe` from `%LOCALAPPDATA%\Programs\skillpurge` (Windows) or `~/.local/bin/skillpurge` (Linux, macOS). Run `skillpurge off-list` and `on` first if you want your items back.

Or download the archive for your system from the [latest release](https://github.com/magthx/skillpurge/releases/latest), extract it and run `skillpurge`. The binaries are not code-signed: Windows SmartScreen may warn, and on macOS you may need `xattr -d com.apple.quarantine skillpurge`.

Or build it with [Rust](https://rustup.rs):

```
cargo install --git https://github.com/magthx/skillpurge --locked
```

## Use

```
skillpurge                        # pick with arrows and space
skillpurge list                   # show what you never use
skillpurge off <number|name>...   # turn those off (asks first)
skillpurge off-list               # show what is off
skillpurge on <number|name>...    # turn those back on
skillpurge undo                   # restore what the last `off` turned off
```

## What turning off does

- Skills are moved to `~/.claude/skills-off/`.
- MCP servers are taken out of `.claude.json` and kept, **including their environment variables and keys**, in `~/.claude/skillpurge/journal.json`. Do not share that folder.
- Plugins are set to `false` in `settings.json`.

Changes apply to new Claude Code sessions. Close Claude Code before turning off MCP servers, because it rewrites that file while running.

## Limits

- "Never used" means no call found in the history Claude Code still keeps, about 30 days by default ([`cleanupPeriodDays`](https://code.claude.com/docs/en/settings)). Something you use once in a while can show up.
- Plugins with hooks are never listed: their use leaves no trace.
- Not checked: project-level skills, `.mcp.json` and claude.ai connectors.
- Claude Code only.

## License

[MIT](LICENSE)
