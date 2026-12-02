#!/data/data/com.termux/files/usr/bin/sh
set -eu

export PREFIX=/data/data/com.termux/files/usr
export PATH="$PREFIX/bin:/system/bin"

termux-wake-lock
. "$PREFIX/etc/profile.d/start-services.sh"
