# skillpurge

[English](README.md) | [Español](README.es.md) | [简体中文](README.zh-CN.md)

**Apaga las skills, servidores MCP y plugins que tu Claude Code nunca usa.** Lee tu historial local, muestra lo que nunca se ha llamado y te deja apagarlo. No borra nada y nada sale de tu equipo.

![skillpurge muestra las skills sin usar, apaga tres y las restaura](assets/demo.gif)

## Instalación

Una línea, y después escribe `skillpurge` desde cualquier carpeta.

Windows (PowerShell):

```
irm https://raw.githubusercontent.com/magthx/skillpurge/main/install.ps1 | iex
```

Linux y macOS:

```
curl -fsSL https://raw.githubusercontent.com/magthx/skillpurge/main/install.sh | sh
```

Para desinstalar, borra `skillpurge.exe` de `%LOCALAPPDATA%\Programs\skillpurge` (Windows) o `~/.local/bin/skillpurge` (Linux, macOS). Antes usa `skillpurge off-list` y `on` si quieres recuperar lo apagado.

O descarga el archivo para tu sistema desde la [última versión](https://github.com/magthx/skillpurge/releases/latest), descomprímelo y ejecuta `skillpurge`. Los binarios no están firmados: Windows SmartScreen puede avisar, y en macOS puede hacer falta `xattr -d com.apple.quarantine skillpurge`.

O compílalo con [Rust](https://rustup.rs):

```
cargo install --git https://github.com/magthx/skillpurge --locked
```

## Uso

```
skillpurge                        # elegir con flechas y espacio
skillpurge list                   # ver lo que nunca usas
skillpurge off <number|name>...   # apagarlos (pregunta antes)
skillpurge off-list               # ver lo apagado
skillpurge on <number|name>...    # volver a encenderlos
skillpurge undo                   # deshacer el último `off`
```

## Qué hace al apagar

- Las skills se mueven a `~/.claude/skills-off/`.
- Los servidores MCP se quitan de `.claude.json` y se guardan, **con sus variables de entorno y claves**, en `~/.claude/skillpurge/journal.json`. No compartas esa carpeta.
- Los plugins quedan en `false` en `settings.json`.

Los cambios se aplican en las sesiones nuevas. Cierra Claude Code antes de apagar servidores MCP, porque reescribe ese archivo mientras está abierto.

## Límites

- "Sin usar" significa que no hay ninguna llamada en el historial que Claude Code conserva, unos 30 días por defecto ([`cleanupPeriodDays`](https://code.claude.com/docs/en/settings)). Puede aparecer algo que usas de vez en cuando.
- Los plugins con hooks no se listan: su uso no deja rastro.
- No revisa las skills de proyecto, `.mcp.json` ni los conectores de claude.ai.
- Solo Claude Code.

## Licencia

[MIT](LICENSE)
