#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export HOME="$work/home" PATH="$work/bin:$PATH" LAUNCH_TRACE="$work/trace"
mkdir -p "$work/bin" "$HOME/Scripts/bin"
for command in gamemoderun mangohud; do
  cat > "$work/bin/$command" <<STUB
#!/bin/sh
printf '%s\n' '$command' >> "\$LAUNCH_TRACE"
exec "\$@"
STUB
done
cat > "$work/bin/wine" <<'STUB'
#!/bin/sh
printf '%s\0' "$PWD" "$WINEPREFIX" "$MANGOHUD_CONFIG" "$@" > "$LAUNCH_TRACE.args"
exit 37
STUB
chmod +x "$work/bin/"*
cat > "$work/bin/python3" <<'STUB'
#!/bin/sh
exit "${PRESET_STATUS:-0}"
STUB
chmod +x "$work/bin/python3"
ln -s "$work/bin/python3" "$work/bin/notify-send"
ln -s "$root/scripts/gaming/game-launch.sh" "$HOME/Scripts/bin/game-launch"
if "$HOME/Scripts/bin/game-launch" >/dev/null 2>&1; then
  echo 'FAIL: empty launch must fail' >&2; exit 1
fi
: > "$LAUNCH_TRACE"
game_dir="$HOME/Games/trespasser-11/drive_c/Program Files (x86)/DreamWorks Interactive/Trespasser"
mkdir -p "$game_dir"
status=0
"$root/scripts/gaming/trespasser.sh" 'argument with spaces' "--literal=\$HOME" || status=$?
[[ "$status" == 37 ]] || { echo 'FAIL: game exit status lost' >&2; exit 1; }
printf 'gamemoderun\nmangohud\n' > "$work/expected-trace"
cmp "$LAUNCH_TRACE" "$work/expected-trace"
printf '%s\0' "$game_dir" "$HOME/Games/trespasser-11" 'read_cfg,fps_limit=0' "$game_dir/trespass.exe" 'argument with spaces' "--literal=\$HOME" > "$work/expected-args"
cmp "$LAUNCH_TRACE.args" "$work/expected-args"
: > "$LAUNCH_TRACE"
status=0
PRESET_STATUS=2 "$root/scripts/gaming/trespasser.sh" || status=$?
[[ "$status" == 2 ]] || { echo 'FAIL: unsafe preset recovery did not block launch' >&2; exit 1; }
[[ ! -s "$LAUNCH_TRACE" ]] || { echo 'FAIL: game started after recovery failed' >&2; exit 1; }
GAME_PRESETS=off PRESET_STATUS=2 "$root/scripts/gaming/trespasser.sh" || status=$?
[[ "$status" == 37 ]] || { echo 'FAIL: explicit preset opt-out did not launch the game' >&2; exit 1; }
printf 'PASS: launch argument boundaries, Wine prefix, working directory, native frame limiter, and game exit status\n'
