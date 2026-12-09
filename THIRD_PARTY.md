# Third-party material

This repo is licensed under GPL-3.0 (see `LICENSE`). Several files come from other projects.

## end-4/dots-hyprland

Files under `home/.config/quickshell/ii/` and `patches/quickshell-ii-local.patch` derive from [end-4/dots-hyprland](https://github.com/end-4/dots-hyprland), which uses GPL-3.0. The patch targets upstream commit `cb1c428b`. Keep upstream copyright notices intact.

`home/.config/quickshell/ii/services/MprisController.qml` has a header saying it comes from [outfoxxed/nixnew](https://git.outfoxxed.me/outfoxxed/nixnew). The header says that code has no license but the author allows redistribution. Keep the header intact.

## pctrade/end4-pC

The selected desktop widgets and lyrics implementation derive from [pctrade/end4-pC](https://github.com/pctrade/end4-pC), commit `7538c66f2597959733c26a4ccccac1ebe6b4f56e`. The project uses GPL-3.0. End-4 remains the installed base.

The port includes these files under `home/.config/quickshell/ii/`:

- `modules/ii/background/widgets/{media,calendar,worldclock,resources}/`
- `modules/common/widgets/{AndroidClock,ComboChevronBadge,FlipCard,Lyrics,ResizeHandler,StyledComboBoxSearch,StyledTextEditMenu,TouchpadScrollArea,WidgetCard,WidgetFlipHandle}.qml`
- `services/{LyricsService,WorldClock}.qml` and `scripts/lyrics/lyrics.py`

`modules/ii/background/WidgetsLoader.qml` adapts the upstream loader for the selected widgets. Local base components expose the properties these widgets require.

The port excludes preset images, fonts, and personal media. [end4-pCpresets](https://github.com/pctrade/end4-pCpresets) supplies visual presets, not widget code.

## Nothing Liquid

The active glass material derives from [shlok-shinde/nothing-liquid](https://github.com/shlok-shinde/nothing-liquid). Its dotfiles fork uses GPL-3.0. The imported shell material targets `shlok-shinde/dots-hyprland` commit `c1c730608a55129ce07e407d365f3675d8d1f009`.

The port includes `services/LiquidGlass.qml`, `LiquidGlassEffect.qml`, and `modules/common/shaders/liquidglass.frag` with its compiled `.qsb` file. `LiquidGlassConfig.qml` extracts the upstream settings section. `WallpaperGlass.qml`, the widget cards, and `hypr/custom/liquidglass.lua` adapt this material to the existing overlay.

The compositor plugin derives from [shlok-shinde/hyprglass](https://github.com/shlok-shinde/hyprglass), commit `93dbe1907391b12699b57040ed694e4dc851a1e5`. It uses the BSD 3-Clause license and credits Jeremy Trufier. The license text is in `licenses/hyprglass-BSD-3-Clause.txt`. The plugin source and built library stay outside this repository.

The port excludes the upstream wallpaper, login screen, assistant integrations, and minimize bindings. Existing end-4 settings and the selected desktop widgets remain in place.

## Oh My Posh themes

`home/.config/oh-my-posh/themes/night-owl.omp.json` and `catppuccin.omp.json` are modified copies of themes shipped with [Oh My Posh](https://github.com/JanDeDobbeleer/oh-my-posh), which is MIT licensed. The license text is in `licenses/oh-my-posh-MIT.txt`.

## BonaFides Rounded Kvantum

`home/.config/Kvantum/BonaFides-Rounded-Kvantum/` is the unmodified theme by l4k1 (L4ki), from [L4ki/BonaFides-Plasma-Themes](https://github.com/L4ki/BonaFides-Plasma-Themes), which uses GPL-3.0. The files remain as an alternative. The active Qt style is Darkly, configured for Nothing Liquid.

## Cava shaders

`home/.config/cava/shaders/orion_*.frag` are by rezky_nightky and carry an MIT SPDX header. Keep the headers intact.

## DolphinGlass color scheme

`home/.local/share/color-schemes/DolphinGlass.colors` derives from a KDE color scheme and keeps its LGPL-2.0-or-later SPDX header with the KDE authors' names.

## SpectrumNoir color scheme

`home/.local/share/color-schemes/SpectrumNoir.colors` is CC-BY-SA-4.0. It derives from [Sweet KDE](https://github.com/EliverLara/Sweet-kde) by EliverLara. Keep the SPDX header intact.

## SDDM Silent theme

`usr/share/sddm/themes/silent/` holds only my changes to the [SilentSDDM](https://github.com/uiriansan/SilentSDDM) theme (GPL-3.0-or-later): a `sonder.conf` profile, a modified `metadata.desktop`, and one background image. Install the theme from the `sddm-silent-theme` package first.

## React Native agent skills

`scripts/maintenance/install-rn-skills.sh` downloads 19 MIT-licensed agent skills into `~/.agents/skills` at pinned commits. The repo does not contain the skill files. Sources: [vercel-labs/agent-skills](https://github.com/vercel-labs/agent-skills), [callstackincubator/agent-skills](https://github.com/callstackincubator/agent-skills), [software-mansion-labs/skills](https://github.com/software-mansion-labs/skills), [MiniMax-AI/skills](https://github.com/MiniMax-AI/skills), [maikotrindade/awesome-react-native-skills](https://github.com/maikotrindade/awesome-react-native-skills), and [zakariaf/ReactNative-Skills](https://github.com/zakariaf/ReactNative-Skills).

## Images

`home/.config/hypr/hyprlock/sonder-mountain-4k.jpg`, the matching SDDM background, and the GRUB theme background under `usr/share/grub/themes/sonder/` are images I chose for my own setup. Their original authors and licenses are not recorded here. Remove them if you reuse this repo and cannot confirm the rights.
