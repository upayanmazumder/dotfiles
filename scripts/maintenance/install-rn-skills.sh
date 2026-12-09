#!/usr/bin/env bash
# install-rn-skills.sh -- install the pinned React Native agent skills into
# ~/.agents/skills. All sources are MIT licensed. Skips skills that already
# exist -- pass --force to replace them.
set -euo pipefail

DEST="$HOME/.agents/skills"
force=0
[ "${1:-}" = "--force" ] && force=1

# repo|commit|path in repo|installed name
SKILLS='
vercel-labs/agent-skills|5a37a6329fbad3666c3207392a6a7c0110e92efb|skills/react-native-skills|vercel-react-native-skills
vercel-labs/agent-skills|5a37a6329fbad3666c3207392a6a7c0110e92efb|skills/composition-patterns|vercel-composition-patterns
callstackincubator/agent-skills|59e9d17446a248b21d86f078fcd0bd2d36db1ca4|skills/react-native-best-practices|callstack-react-native-best-practices
callstackincubator/agent-skills|59e9d17446a248b21d86f078fcd0bd2d36db1ca4|skills/react-navigation|react-navigation
software-mansion-labs/skills|c8b363de4d580361a6f477184d43d742ae8b2f46|skills/react-native-best-practices|swm-react-native-best-practices
MiniMax-AI/skills|02853d885acb1abc157477ce00c4d98a8ed14a71|skills/react-native-dev|react-native-dev
maikotrindade/awesome-react-native-skills|95c1dc4fc7fdbe14b3ab0f27a4623becbccb9cf8|skills/react-native-testing|react-native-testing
maikotrindade/awesome-react-native-skills|95c1dc4fc7fdbe14b3ab0f27a4623becbccb9cf8|skills/react-native-e2e-testing|react-native-e2e-testing
maikotrindade/awesome-react-native-skills|95c1dc4fc7fdbe14b3ab0f27a4623becbccb9cf8|skills/react-native-core|react-native-core
maikotrindade/awesome-react-native-skills|95c1dc4fc7fdbe14b3ab0f27a4623becbccb9cf8|skills/react-native-expo|react-native-expo
maikotrindade/awesome-react-native-skills|95c1dc4fc7fdbe14b3ab0f27a4623becbccb9cf8|skills/react-native-reusables|react-native-reusables
maikotrindade/awesome-react-native-skills|95c1dc4fc7fdbe14b3ab0f27a4623becbccb9cf8|skills/react-native-security|react-native-security
zakariaf/ReactNative-Skills|41a0e66d4d09de5b46e6537f59a97c7192473486|skills/design-system-structure|rn-design-system-structure
zakariaf/ReactNative-Skills|41a0e66d4d09de5b46e6537f59a97c7192473486|skills/ui-component-library|rn-ui-component-library
zakariaf/ReactNative-Skills|41a0e66d4d09de5b46e6537f59a97c7192473486|skills/ui-states-and-feedback|rn-ui-states-and-feedback
zakariaf/ReactNative-Skills|41a0e66d4d09de5b46e6537f59a97c7192473486|skills/accessibility-as-code|rn-accessibility-as-code
zakariaf/ReactNative-Skills|41a0e66d4d09de5b46e6537f59a97c7192473486|skills/motion-and-animation|rn-motion-and-animation
zakariaf/ReactNative-Skills|41a0e66d4d09de5b46e6537f59a97c7192473486|skills/adaptive-layout|rn-adaptive-layout
zakariaf/ReactNative-Skills|41a0e66d4d09de5b46e6537f59a97c7192473486|skills/unit-and-component-tests|rn-unit-and-component-tests
'

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$DEST"

printf '%s\n' "$SKILLS" | while IFS='|' read -r repo sha path name; do
  [ -n "$repo" ] || continue
  if [ -e "$DEST/$name" ] && [ "$force" -eq 0 ]; then
    echo "skip $name (exists)"
    continue
  fi
  clone="$work/${repo//\//_}"
  if [ ! -d "$clone" ]; then
    git clone --quiet --filter=blob:none --no-checkout "https://github.com/$repo" "$clone"
    git -C "$clone" checkout --quiet "$sha"
  fi
  rm -rf "$DEST/$name"
  cp -r "$clone/$path" "$DEST/$name"
  # keep the frontmatter name equal to the directory name
  sed -i "0,/^name: .*/s//name: $name/" "$DEST/$name/SKILL.md"
  echo "installed $name"
done
