#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export HOME="$work" XDG_CONFIG_HOME="$work/.config" XDG_DATA_HOME="$work/.local/share" XDG_RUNTIME_DIR="$work/run"
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME/easyeffects/autoload/output" "$XDG_DATA_HOME/easyeffects/output"
# shellcheck source=../home/.local/bin/lib/audio-output-routing.sh
source "$ROOT_DIR/home/.local/bin/lib/audio-output-routing.sh"

speaker=$SPEAKER_SINK
usb=alsa_output.usb-Test_DAC.analog-stereo
bt=bluez_output.AA_BB_CC_DD_EE_FF.1
soundbar=bluez_output.11_22_33_44_55_66.2
sinks='[]'
streams='[]'
default_sink=$speaker
animations='{"bool":true}'
feral=inactive
ee_loaded=Speakers-Night
ee_pid=123
sink_volume=12
calls="$work/calls"
: > "$calls"

# Isolate all system interaction. No real device, volume, or process changes.
timeout() { shift; "$@"; }
pactl() {
  case "$*" in
    '-f json list sinks') printf '%s\n' "$sinks" ;;
    '-f json list sink-inputs') printf '%s\n' "$streams" ;;
    'get-default-sink') printf '%s\n' "$default_sink" ;;
    'get-sink-volume '*) printf 'Volume: front-left: 65536 / %s%% / 0.00 dB\n' "$sink_volume" ;;
    'set-sink-volume '*) printf '%s\n' "$*" >> "$calls" ;;
    *) printf 'Unexpected pactl call: %s\n' "$*" >&2; return 1 ;;
  esac
}
hyprctl() { printf '%s\n' "$animations"; }
gamemoded() { printf 'gamemode is %s\n' "$feral"; }
pgrep() { printf '%s\n' "$ee_pid"; }
easyeffects() {
  case "$*" in
    '--last-loaded-preset output') printf '%s\n' "$ee_loaded" ;;
    '--load-preset '*) printf '%s\n' "$*" >> "$calls" ;;
    *) return 1 ;;
  esac
}
expect() { [[ "$1" == "$2" ]] || { printf 'FAIL: %s: got <%s>, wanted <%s>\n' "$3" "$1" "$2" >&2; exit 1; }; }

for preset in Speakers-Night Speakers-Game DAC-Transparent Soundbar-2.1; do
  printf '{}\n' > "$XDG_DATA_HOME/easyeffects/output/$preset.json"
done
printf '{"device":"bluez_output.11_22_33_44_55_66.1","preset-name":"Soundbar-2.1"}\n' > "$XDG_DATA_HOME/easyeffects/autoload/output/soundbar.json"

sinks=$(jq -cn --arg s "$speaker" '[{name:$s,properties:{"device.bus":"pci"}}]')
expect "$(desired_sink_name)" "$speaker" 'speaker fallback'
sinks=$(jq -cn --arg s "$speaker" --arg b "$bt" --arg u "$usb" '[{name:$s},{name:$u,properties:{"device.bus":"usb"}},{name:$b},{name:"easyeffects_sink"},{name:"alsa_output.pci-gpu.pro-output-3"}]')
expect "$(desired_sink_name)" "$bt" 'automatic Bluetooth priority'
set_override speaker
expect "$(desired_sink_name)" "$speaker" 'manual speaker pin beats connected outputs'
set_override "device:$usb"
expect "$(desired_sink_name)" "$usb" 'explicit USB device survives automatic Bluetooth policy'
sinks='[]'
expect "$(desired_sink_name)" "$speaker" 'disconnected pinned device has a safe fallback'
expect "$(get_override)" "device:$usb" 'disconnect preserves device intent'
sinks=$(jq -cn --arg u "$usb" '[{name:$u,properties:{"device.bus":"usb"}}]')
expect "$(desired_sink_name)" "$usb" 'pinned USB reconnect'
set_override headphones
expect "$(desired_sink_name)" "$usb" 'external shortcut accepts USB headphones'
clear_override
expect "$(desired_sink_name)" "$usb" 'automatic USB output without Bluetooth'
expect "$(route_label_for_sink "$usb")" headphones 'USB never gets speaker gain class'

expect "$(desired_output_preset "$soundbar")" Soundbar-2.1 'autoload mapping survives Bluetooth node suffix changes'
expect "$(desired_output_preset "$bt")" DAC-Transparent 'unknown device never inherits speaker processing'
expect "$(desired_output_preset "$speaker")" Speakers-Night 'normal speaker profile'
animations='{"bool":false}'
expect "$(desired_output_preset "$speaker")" Speakers-Game 'Quickshell Game mode selects gaming DSP'
animations='{"bool":true}'
feral=active
expect "$(desired_output_preset "$speaker")" Speakers-Game 'Feral active status, not its exit code'
feral=inactive
streams='[{"corked":false,"properties":{"media.role":"Game"}}]'
expect "$(desired_output_preset "$speaker")" Speakers-Game 'playing tagged game stream'
streams='[{"corked":true,"properties":{"media.role":"Game"}}]'
expect "$(desired_output_preset "$speaker")" Speakers-Night 'paused game stream does not hold gaming DSP'
streams='[]'

ee_loaded=Manual-Choice
last_preset_context=''
sync_output_preset "$usb"
expect "$(wc -l < "$calls")" 1 'device transition loads its preset once'
sync_output_preset "$usb"
expect "$(wc -l < "$calls")" 1 'manual preset remains on a stable route'
sync_output_preset alsa_output.usb-Second_DAC.analog-stereo
expect "$(wc -l < "$calls")" 2 'different DAC reloads the same neutral preset'
ee_pid=456
sync_output_preset alsa_output.usb-Second_DAC.analog-stereo
expect "$(wc -l < "$calls")" 3 'EasyEffects restart restores the device preset'
ee_loaded=''
last_preset_context=''
sync_output_preset "$speaker"
expect "${last_preset_context:-}" '' 'failed or empty preset query is not cached'

: > "$calls"
sink_volume=140
ensure_sink_volume_limit "$usb"
expect "$(cat "$calls")" "set-sink-volume $usb 100%" 'external hardware volume is clamped, never boosted'
: > "$calls"
sink_volume=12
ensure_sink_volume_limit "$usb"
ensure_sink_volume_limit "$speaker"
expect "$(cat "$calls")" '' 'existing low volume stays unchanged'

# The speaker gain is applied after DSP. Reserve headroom at the actual UI cap.
for preset in Speakers-Night Speakers-Game; do
  file="$ROOT_DIR/home/.local/share/easyeffects/output/$preset.json"
  jq -e '.output["limiter#0"] | .["gain-boost"] == false and .threshold <= -12' "$file" >/dev/null
  ceiling=$(jq -r '.output["limiter#0"].threshold' "$file")
  awk -v ceiling="$ceiling" 'BEGIN { exit !(ceiling + 60 * log(1.53) / log(10) < 0) }'
done
for preset in DAC-Transparent Headphones-Flat Headphones-Reference; do
  jq -e '.output["limiter#0"] | .["gain-boost"] == false and .threshold <= -1 and .lookahead == 2' \
    "$ROOT_DIR/home/.local/share/easyeffects/output/$preset.json" >/dev/null
done
printf 'PASS: device routing, pins, autoload, game-mode DSP, manual preset persistence, and volume safety\n'
