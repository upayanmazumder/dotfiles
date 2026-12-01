#!/bin/sh
# Install only the reviewed gaming integration and glass update timer.
set -eu
script_dir=$(dirname -- "$(readlink -f -- "$0")")
root=$(CDPATH='' cd -- "$script_dir/../.." && pwd)
# The installer refuses active games or a running Steam client.
python3 "$script_dir/game_presets.py" install-launch-options
"$root/apply.sh" --scripts
for name in game-launch game-presets trespasser glass-update; do
    case "$name" in
        glass-update) target="$root/scripts/desktop/$name.sh" ;;
        *) target="$root/scripts/gaming/$name.sh" ;;
    esac
    [ "$(readlink -f -- "$HOME/Scripts/bin/$name")" = "$target" ] || {
        printf 'Review conflicting command link: %s\n' "$name" >&2
        exit 1
    }
done
units="$HOME/.config/systemd/user"
mkdir -p "$units"
for name in glass-update.service glass-update.timer; do
    source="$root/home/.config/systemd/user/$name"
    target="$units/$name"
    [ ! -L "$target" ] || { printf 'Refusing symlink unit: %s\n' "$target" >&2; exit 1; }
    if [ -f "$target" ] && ! cmp -s "$source" "$target"; then
        backup=$(mktemp -d "${XDG_STATE_HOME:-$HOME/.local/state}/gaming-unit-backup.XXXXXX")
        cp -p "$target" "$backup/$name"
    fi
    install -m 644 "$source" "$target"
done
systemctl --user daemon-reload
systemctl --user enable --now glass-update.timer
printf 'Gaming guards installed. Start Steam normally.\n'
