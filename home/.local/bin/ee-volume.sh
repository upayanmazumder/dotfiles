#!/usr/bin/env bash
# Control the hardware output receiving EasyEffects' processed signal.
# The system default remains the hardware sink. While the DSP chain is
# idle, use the intended route from lib/audio-output-routing.sh.
#
# Only the internal speaker allows 153%, about +11.08 dB of gain after
# DSP. Both Speakers-* presets reserve this with gain-boost disabled
# and a -12 dBFS limiter ceiling. External hardware stays at 100%.
# Keep MAX_SPEAKER_PCT and those limiter ceilings consistent.
#
# Quickshell displays the hardware default's volume. Mirror the same
# percentage to the virtual sink for compatibility, not as a gain target.

set -u

source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/lib/audio-output-routing.sh"

target_sink() {
  local linked
  linked=$(ee_output_target)
  if [[ -n "$linked" ]]; then
    echo "$linked"
  else
    desired_sink_name
  fi
}

current_pct() {
  pactl get-sink-volume "$1" 2>/dev/null | grep -oP '\d+(?=%)' | head -1
}

MAX_SPEAKER_PCT=153

max_pct() {
  if [[ "$sink" == "$SPEAKER_SINK" ]]; then echo "$MAX_SPEAKER_PCT"; else echo 100; fi
}

clamp() {
  local v="$1" max
  max="$(max_pct)"
  (( v < 0 )) && v=0
  (( v > max )) && v=$max
  echo "$v"
}

apply_both() {
  local pct="$1"
  pactl set-sink-volume "$sink" "${pct}%"
  pactl set-sink-volume easyeffects_sink "${pct}%" 2>/dev/null
}

action="${1:-}"
arg="${2:-}"
sink="$(target_sink)"

case "$action" in
  up)
    step="${arg%\%}"; step="${step:-2}"
    cur="$(current_pct "$sink")"; cur="${cur:-0}"
    apply_both "$(clamp $((cur + step)))"
    ;;
  down)
    step="${arg%\%}"; step="${step:-2}"
    cur="$(current_pct "$sink")"; cur="${cur:-0}"
    apply_both "$(clamp $((cur - step)))"
    ;;
  set)
    pct="${arg%\%}"; pct="${pct:-0}"
    apply_both "$(clamp "$pct")"
    ;;
  mute-toggle)
    cur_mute="$(pactl get-sink-mute "$sink" 2>/dev/null | grep -oP '(?<=Mute: )(yes|no)')"
    if [[ "$cur_mute" == "yes" ]]; then new_mute=0; else new_mute=1; fi
    pactl set-sink-mute "$sink" "$new_mute"
    pactl set-sink-mute easyeffects_sink "$new_mute" 2>/dev/null
    ;;
  mute-set)
    pactl set-sink-mute "$sink" "$arg"
    pactl set-sink-mute easyeffects_sink "$arg" 2>/dev/null
    ;;
  *)
    echo "usage: ee-volume.sh {up|down [pct]|set <pct>|mute-toggle|mute-set <0|1>}" >&2
    exit 1
    ;;
esac
