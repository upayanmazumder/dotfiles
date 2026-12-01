#!/bin/sh
# Restore reviewed graphics before starting a managed game.
set -eu
if [ "$#" -eq 0 ]; then
    printf 'Usage: %s COMMAND [ARG ...]\n' "$0" >&2
    exit 64
fi
case "${GAME_PRESETS:-on}" in
    on|off) ;;
    *) printf 'GAME_PRESETS must be on or off\n' >&2; exit 64 ;;
esac
app_id=${GAME_PRESET_ID:-${SteamAppId:-}}
if [ "${GAME_PRESETS:-on}" = on ]; then
    case "$app_id" in
        730|1174180|284160|220200|12150|204100|2668510|trespasser)
            script_dir=$(dirname -- "$(readlink -f -- "$0")")
            if python3 "$script_dir/game_presets.py" repair "$app_id"; then
                :
            else
                status=$?
                if command -v notify-send >/dev/null 2>&1; then
                    notify-send -u critical 'Game launch blocked' \
                        'Preset recovery failed. Run game-presets check for details.' || :
                fi
                exit "$status"
            fi
            ;;
    esac
fi
exec gamemoderun mangohud "$@"
