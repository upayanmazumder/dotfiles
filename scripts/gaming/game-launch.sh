#!/bin/sh
# Request GameMode and MangoHud without overriding resolution or upscaling.
# Steam games use their explicit options from launch-options.json.
if [ "$#" -eq 0 ]; then
    printf 'Usage: %s COMMAND [ARG ...]\n' "$0" >&2
    exit 64
fi
exec gamemoderun mangohud "$@"
