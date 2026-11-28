#!/usr/bin/env bash
# audio-output-switch.sh: manually pin EasyEffects' real hardware output
# between speakers and external outputs, or pin an exact hardware node,
# overriding the automatic BT-always-wins policy
# (51-bluetooth-audio-priority.conf) -- e.g. "use speakers even though
# headphones are still paired/connected".
#
# Usage: audio-output-switch.sh {speaker|headphones|device <node>|toggle|auto|status}
#
#   speaker    Pin output to the built-in speaker.
#   headphones Pin output to connected Bluetooth or wired/USB hardware.
#              Falls back to speakers while no external output exists.
#   device     Pin an exact hardware node, including DAC, HDMI or soundbar.
#   toggle     Flip between the two based on the CURRENTLY INTENDED
#              route (override if set, else the BT-wins policy pick) --
#              not momentary PipeWire link state, which EasyEffects
#              itself churns on idle/resume (see lib comments).
#   auto       Clear the pin; go back to the BT-always-wins policy.
#   status     Print the currently intended route: speaker|headphones.
#
# Shares state/routing logic with easyeffects-bt-relink.sh (the daemon
# that keeps the real graph converged on this intent, including after
# EasyEffects rebuilds its chain on the next stream start) via
# lib/audio-output-routing.sh, so a manual switch here and the daemon
# never fight each other.
#
# A switch here is applied immediately when EasyEffects' chain is up
# (`relink_ee_output`); when it is not (nothing playing, EE suspended
# its chain) there is no link to move yet, so the intent is recorded and
# the daemon applies it the moment the chain reappears -- hence the
# `wake_converger` call, so that happens on the daemon's next fast tick
# rather than at its next safety tick.

set -u
# shellcheck source=lib/audio-output-routing.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/lib/audio-output-routing.sh"

action="${1:-status}"

# Apply the hardware default first so EasyEffects tracks the new output.
apply_route() {
  local target
  target=$(desired_sink_name)
  ensure_sink_volume_limit "$target" || return 1
  timeout 5 pactl set-default-sink "$target" || return 1
  # An idle chain has no ports. Record intent and let the controller apply it.
  relink_ee_output "$target" || true
  write_current_route
  wake_converger
}

case "$action" in
  speaker)
    set_override speaker
    apply_route
    ;;
  headphones)
    set_override headphones
    apply_route
    ;;
  device)
    case "${2:-}" in
      alsa_output.*|bluez_output.*) set_override "device:$2" ;;
      *) echo "device requires an ALSA or Bluetooth hardware node" >&2; exit 1 ;;
    esac
    apply_route
    ;;
  toggle)
    current="$(route_label_for_sink "$(desired_sink_name)")"
    if [[ "$current" == "headphones" ]]; then
      set_override speaker
    else
      set_override headphones
    fi
    apply_route
    ;;
  auto)
    clear_override
    apply_route
    ;;
  status)
    route_label_for_sink "$(desired_sink_name)"
    ;;
  *)
    echo "usage: audio-output-switch.sh {speaker|headphones|device <node>|toggle|auto|status}" >&2
    exit 1
    ;;
esac
