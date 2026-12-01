#!/bin/sh
set -eu
script_dir=$(dirname -- "$(readlink -f -- "$0")")
exec python3 "$script_dir/game_presets.py" "$@"
