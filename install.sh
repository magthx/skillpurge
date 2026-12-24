#!/bin/sh
# Installs the latest skillpurge for the current user and puts it on PATH. No sudo needed.
#   curl -fsSL https://raw.githubusercontent.com/magthx/skillpurge/main/install.sh | sh
# Set SKILLPURGE_DIR to install somewhere else.
set -eu

# Wrapped in a function so a half-downloaded script runs nothing.
main() {
    case "$(uname -s) $(uname -m)" in
        "Linux x86_64") target=x86_64-unknown-linux-musl ;;
        "Darwin arm64") target=aarch64-apple-darwin ;;
        "Darwin x86_64") target=x86_64-apple-darwin ;;
        *) echo "No prebuilt binary for $(uname -s) $(uname -m). Use: cargo install --git https://github.com/magthx/skillpurge --locked" >&2; exit 1 ;;
    esac
    dir=${SKILLPURGE_DIR:-$HOME/.local/bin}
    file=skillpurge-$target.tar.gz
    base=https://github.com/magthx/skillpurge/releases/latest/download
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    curl -fsSL "$base/$file" -o "$tmp/$file"
    curl -fsSL "$base/SHA256SUMS" -o "$tmp/SHA256SUMS"
    if command -v sha256sum >/dev/null; then sum="sha256sum"; else sum="shasum -a 256"; fi
    (cd "$tmp" && grep " $file\$" SHA256SUMS | $sum -c - >/dev/null) || { echo "Checksum mismatch; nothing was installed." >&2; exit 1; }
    tar -xzf "$tmp/$file" -C "$tmp"
    mkdir -p "$dir"
    cp "$tmp/skillpurge" "$dir/skillpurge"
    chmod +x "$dir/skillpurge"
    echo "skillpurge installed in $dir."

    case ":$PATH:" in
        *":$dir:"*) echo "Type: skillpurge" ;;
        *)
            line="export PATH=\"$dir:\$PATH\""
            case "${SHELL:-}" in
                */zsh) rc=$HOME/.zshrc ;;
                */bash) if [ "$(uname -s)" = Darwin ]; then rc=$HOME/.bash_profile; else rc=$HOME/.bashrc; fi ;;
                */fish) rc=$HOME/.config/fish/config.fish; line="fish_add_path \"$dir\"" ;;
                *) rc=$HOME/.profile ;;
            esac
            mkdir -p "$(dirname "$rc")"
            grep -qxF "$line" "$rc" 2>/dev/null || printf '\n%s\n' "$line" >>"$rc"
            echo "Added it to PATH in $rc. Open a new terminal and type: skillpurge"
            ;;
    esac
}
main
