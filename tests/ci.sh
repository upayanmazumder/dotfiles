#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

printf '%s\n' '== Shell syntax =='
find . \( -path './.git' -o -path './.apply-backups' \) -prune -o -type f -name '*.sh' -print0 \
    | xargs -0 -r -n1 bash -n

printf '%s\n' '== Release version tests =='
bash tests/release-version.sh
printf '%s\n' '== Audio routing tests =='
bash tests/audio-routing.sh
printf '%s\n' '== Game launcher tests =='
bash tests/game-launch.sh
printf '%s\n' '== Gaming and graphics update recovery tests =='
python3 -B -m unittest discover -s tests -p 'test_*.py' -v
printf '%s\n' '== Python tests =='
python3 -B -m unittest discover -s scripts/sync -p 'test_*.py' -v

printf '%s\n' '== Campus Wi-Fi sign-in =='
cargo fmt --manifest-path campus-portal/Cargo.toml --check
cargo clippy --manifest-path campus-portal/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path campus-portal/Cargo.toml --locked

printf '%s\n' '== Plymouth unit tests =='
bash plymouth-obsidian/tests/unit_tests.sh
