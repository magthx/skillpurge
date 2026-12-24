# skillpurge

[English](README.md) | [Español](README.es.md) | [简体中文](README.zh-CN.md)

**关闭 Claude Code 从未使用过的技能（skills）、MCP 服务器和插件。** 它读取本地历史记录，列出从未被调用的项目，并让你将其关闭。不会删除任何内容，数据也不会离开你的电脑。

![skillpurge 列出未使用的技能，关闭三个后再恢复](assets/demo.gif)

## 安装

一行命令安装，之后在任意文件夹输入 `skillpurge` 即可。

Windows（PowerShell）：

```
irm https://raw.githubusercontent.com/magthx/skillpurge/main/install.ps1 | iex
```

Linux 和 macOS：

```
curl -fsSL https://raw.githubusercontent.com/magthx/skillpurge/main/install.sh | sh
```

卸载：删除 `%LOCALAPPDATA%\Programs\skillpurge` 中的 `skillpurge.exe`（Windows）或 `~/.local/bin/skillpurge`（Linux、macOS）。如需恢复已关闭的项目，请先使用 `skillpurge off-list` 和 `on`。

或者从[最新版本](https://github.com/magthx/skillpurge/releases/latest)下载适合你系统的压缩包，解压后运行 `skillpurge`。二进制文件未做代码签名：Windows SmartScreen 可能会提示，macOS 上可能需要执行 `xattr -d com.apple.quarantine skillpurge`。

或使用 [Rust](https://rustup.rs) 编译安装：

```
cargo install --git https://github.com/magthx/skillpurge --locked
```

## 用法

```
skillpurge                        # 用方向键和空格选择
skillpurge list                   # 列出从未使用的项目
skillpurge off <number|name>...   # 关闭所选项目（会先确认）
skillpurge off-list               # 查看已关闭的项目
skillpurge on <number|name>...    # 重新启用
skillpurge undo                   # 撤销最后一次 `off`
```

## 关闭时做了什么

- 技能移动到 `~/.claude/skills-off/`。
- MCP 服务器从 `.claude.json` 中移除，并连同**环境变量和密钥**保存在 `~/.claude/skillpurge/journal.json` 中。请勿分享该文件夹。
- 插件在 `settings.json` 中设为 `false`。

更改在新的 Claude Code 会话中生效。关闭 MCP 服务器前请先退出 Claude Code，因为它运行时会重写该文件。

## 限制

- “从未使用”是指在 Claude Code 保留的历史记录中找不到调用，默认约 30 天（[`cleanupPeriodDays`](https://code.claude.com/docs/en/settings)）。偶尔使用的项目也可能被列出。
- 带 hooks 的插件不会列出：它们的使用不留痕迹。
- 不检查项目级技能、`.mcp.json` 和 claude.ai 连接器。
- 目前仅支持 Claude Code。

## 许可证

[MIT](LICENSE)
