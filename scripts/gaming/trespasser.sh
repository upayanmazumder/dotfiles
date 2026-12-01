#!/bin/sh
# Use the existing patched installation and its renderer's own frame limit.
set -eu
export WINEPREFIX="$HOME/Games/trespasser-11"
game_dir="$WINEPREFIX/drive_c/Program Files (x86)/DreamWorks Interactive/Trespasser"
cd "$game_dir"
export MANGOHUD_CONFIG=read_cfg,fps_limit=0
export GAME_PRESET_ID=trespasser
exec "$HOME/Scripts/bin/game-launch" wine "$game_dir/trespass.exe" "$@"
