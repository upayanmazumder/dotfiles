# Sonder configuration map

Sonder runs CachyOS with Hyprland. The login shell is fish. SDDM starts the active Hyprland session. Hyprland loads the end-4 `hyprland.lua` entry and then files under `hypr/custom/`. The session runs the Illogical Impulse Quickshell configuration with `qs -c ii`.

## Active sources

- This repository owns all managed links under `~/Scripts/bin`.
- `~/dev/upayanmazumder/dots-hyprland` is a fork of the upstream desktop base. Its upstream remote points to `end-4/dots-hyprland`. The deployed base is upstream main commit `cb1c428b` (2026-11-08). The old `feat/notification-sound` branch is dropped, so the `sounds.notifications` option no longer exists.
- The tracked Konsole session layout is `~/.local/share/kxmlgui5/konsole/sessionui.rc`, which sets Ctrl+C for copy.
- The live GRUB theme is the third-party `astronaut` theme. The live SDDM theme is the third-party `pixel-night-city` theme. Neither is in this repository. The tracked `sonder` GRUB theme and the Silent `sonder.conf` profile are my own and are currently unused.
- A leftover `99-amdgpu-overdrive.conf` in the initramfs kept `ppfeaturemask` at `0xfff7ffff` after the drop-in was removed from `/etc`. Rebuild with `mkinitcpio -P` after changing modprobe drop-ins. With only `99-amdgpu-no-overdrive.conf` present, the driver reports `0xfff7bfff`.
- The speaker volume range is 0 to 153%, which is the pavucontrol maximum. 153% is +11.08 dB of gain after EasyEffects. The `Speakers-Night` and `Speakers-Game` limiters have `gain-boost` off and a -12 dBFS ceiling. `Speakers-Night` uses a -16 LUFS autogain target and a 60 ms limiter release, so a full-scale peak lands near -0.9 dBFS at 153%. With `gain-boost` on, the limiter ceiling stays at 0 dBFS for any threshold, and gain above 100% clips. `ee-volume.sh` caps every other sink at 100%, because the Bluetooth and DAC presets keep a 0 dBFS ceiling. To change the maximum, change `MAX_SPEAKER_PCT` in `ee-volume.sh`, `Audio.maxVolume` in `Audio.qml`, and the limiter threshold in both speaker presets.
- Nothing Liquid supplies the active glass. Hyprland 0.57.2 loads the pinned `hyprglass` fork from `~/.local/lib/nothing-liquid/hyprglass.so`. Darkly supplies Qt transparency. `hypr/custom/liquidglass.lua` and `services/LiquidGlass.qml` keep compositor settings synchronized. The former per-application blur and opacity rules are removed.

Some live applications keep independent settings outside this curated mirror. Examples include Neovim, Atuin, GTK themes, and browser profiles. Review each file for secrets and generated state before adding it. Not every file under `~/.config` is safe to publish.

## Isolated contributor runtimes

Rocket.Chat development uses Node 24.22.3 from mise without changing the global Node selection.
Install that runtime with `mise install node@24.22.3`.
Select it only in the development shell:

```sh
export PATH="$HOME/.local/share/mise/installs/node/24.22.3/bin:$PATH"
```

Python contributor environments remain inside their repository checkouts.
Do not import virtual environments, dependency caches, or generated application state into this repository.

## Boundaries

This repository does not own package defaults, generated Quickshell state, browser profiles, credentials, personal images, or private service environment files. Selected systemd units can refer to private environment files, but those files must remain outside Git. Hardware-specific `/etc` files need review before installation on another machine. GRUB configuration and hooks require a separate boot check before deployment.

Hardware-specific files under `etc/` apply to this laptop (AMD Ryzen 7 7840U, MediaTek mt7921e Wi-Fi). Review them before using them on another machine.

## Memory and swap

The root btrfs filesystem spans three partitions (`devid` 1, 2, 3 on `nvme0n1p5`, `p6`, `p7`). The kernel refuses a swapfile on a multi-device btrfs filesystem, so `swapon` returns `EINVAL` for every swapfile on that filesystem.

Swap is zram plus one partition:

- `zram0`: `zram-size = ram`, zstd, priority 100. Configured by `zram-generator`.
- `nvme0n1p8`: 16 GiB, priority 10, Linux swap type `0657FD6D-A4AB-43C4-84E5-0933C84B4F4F`. Created 2026-11-10.

The partition came from shrinking `nvme0n1p6` online. Btrfs refuses that shrink on a nearly full filesystem: relocation needs allocatable workspace, and the only unallocated space sits above the new boundary. Free space inside chunks is not enough. The sequence that works is: `btrfs balance start -dusage=50 -musage=50 /` to compact, then `btrfs filesystem resize 1:-16G /`, then `parted resizepart 6`, then `mkpart`.

Do not add a disk swapfile through a loop device. Under pressure, memory reclaim waits for the loop worker while the loop worker waits for an allocation, and the machine freezes with no log entry. That loop-backed 16 GiB swapfile existed from 2026-11-08 17:27 to 2026-11-10 00:42 and produced six hard hangs that needed a forced power-off.

## Crash capture

`panic=10`, `hung_task_panic=1`, and `log_buf_len=8M` are on the kernel command line. A task blocked for 120 s panics, and the machine reboots after 10 s. Hard-lockup detection needs the three sysctls in `/etc/sysctl.d/99-lockup-detect.conf`. `cachyos-settings` sets `kernel.nmi_watchdog = 0` for power saving, and this kernel does not accept `hardlockup_panic=` on the command line. `systemd-journald` runs with `SyncIntervalSec=1s`, so the last messages survive a power-off.

## Resume from swap

`resume=UUID=bc715af5-53ed-470a-8033-48b4cd1858bb` on the kernel command line points at the 16 GiB swap partition. The `resume` hook in `mkinitcpio.conf` loads that swap before the root filesystem. Rebuild the initramfs with `mkinitcpio -P` after a change to either file.

## Screen sharing

`~/.config/quickshell/ii/scripts/screenshare/toggle.sh` starts `wayvnc` on TCP 5900 for the focused monitor. It writes `screenshare.pid` and `screenshare.log` under `$XDG_RUNTIME_DIR`, copies `vnc://IP:5900` to the clipboard, and prints `1` or `0` for the bar icon. The script prefers the `ap0` hotspot address, then the default route address.

Three tracked files carry the bar button: `showScreenShare` in `Config.qml`, `screenshareToggleScriptPath` in `Directories.qml`, and the Loader in `BarContent.qml`. The ufw rules allow TCP 5900 from any source, so the session is reachable by every host that can route to this machine. Stop the toggle when the port must stay closed.

## Audio routing

The system default sink stays on hardware, with applications redirected through EasyEffects. `audio-output-switch.sh` records a speaker, external-output, or exact-device pin. Automatic selection retains Bluetooth priority, then selects connected USB/headphone hardware, then speakers. An exact device pin survives unplugging and resumes when that node returns.

`easyeffects-bt-relink.service` runs with `KillMode=control-group`. EasyEffects starts on its own, so stopping the unit stops only the routing helpers. Volume keys cap every sink other than the speaker at 100%.
The route file remains `~/.config/audio-output-switch/route`.
The controller repairs one FL and one FR link under a lock, without duplicate signal paths.

Kreo KB Hub audio sync follows the default playback device when the Hub runs under Wine.
After installing the PipeWire rule, restart `pipewire-pulse.service` in the user session and reopen the Hub.
Open **Win+i → Kreo** to apply a keyboard or music effect. Music effects also accept gain and smoothness settings.
Use the Hub editors for colors, per-key lighting, key assignments, profiles, macros, and device settings.
Opening an editor stops automatic effect restoration. Apply an effect from **Win+i → Kreo** to resume it.
The service polls the Hub every three seconds and saves what you change there.
It follows the selected music effect, the selected keyboard effect, and the music switch.
Turning the music switch off in the Hub sets the saved mode to Hub-managed, so the service does not turn it back on.
The Hub does not expose its gain and smoothness sliders. Those two values stay as saved from **Win+i → Kreo**.
The Kreo settings page refreshes every three seconds until you edit a control.
The Hub starts in the tray through `kreo-kb-hub.service`. Its Close button keeps it in the tray.
Startup waits for keyboard access, XWayland, and a playback output.
If a saved music effect loses playback capture, the service restarts the Hub and restores the effect and tuning.
The wireless Swarm sleeps after five minutes of inactivity.
For a new installation, install Kreo KB Hub 2.0.0 in `~/.local/share/kreo-kb-hub/wine`.
Enable `kreo-kb-hub.service` with the user service manager.
The settings control requires `winegcc`. The Wine prefix and application files stay outside the repository.
The packaged `plasma-xembedsniproxy.service` exposes the Wine tray icon to Quickshell.

The Quickshell device picker uses the same exact-device pin, so the routing controller does not undo its selection.
External outputs, including DAC and HDMI, use a 100% volume limit.
Only the internal speaker reserves headroom for 153%.
Both speaker presets use a -12 dBFS limiter ceiling with gain boost disabled.
Speakers-Night targets -16 LUFS.
The headphone and DAC limiters use 2 ms lookahead with a -1 dBFS ceiling and no automatic gain boost.

Device presets come from EasyEffects' existing autoload mappings rather than a second hardcoded Bluetooth list.
The soundbar retains Soundbar-2.1, and unknown hardware uses DAC-Transparent.
Set the native output autoload fallback to DAC-Transparent in EasyEffects.
This preference lives in private `~/.config/easyeffects/db/easyeffectsrc`, not the tracked UI-only `~/.config/easyeffectsrc`.
Do not mirror the private database, usage history, or new device identifiers.
The routing service reloads a device preset after a device/profile transition or an EasyEffects restart.
A manual preset choice remains intact while that context is stable.

Speaker gaming DSP activates when Quickshell Game mode is active, Feral GameMode reports active, or an uncorked playback stream declares media role Game.
Untagged games still require the shell toggle or a GameMode-integrated launch.
Headphones keep their device EQ and simple limiter without added widening, crossfeed, or synthetic surround.
Bluetooth remains in the existing high-quality playback policy, with the laptop microphone available for voice chat.
No codec, device volume, or global PipeWire buffer size changes are part of this optimization.

Feral GameMode does not inherently change EasyEffects, Bluetooth codecs, or PipeWire latency.
The routing controller now observes its active state for preset selection.
GameMode status returns exit code zero even when inactive, so the controller checks its reported state.
Upstream GameMode ignores GPU settings from user-directory configuration for security.
The system file `/etc/gamemode.ini` disables GPU overrides with an empty `apply_gpu_optimisations` value.
The AMD driver controls boost rather than forcing its highest clock level.
The user configuration disables `SCHED_ISO` and renicing.
It requests normal best-effort I/O priority 4.
GameMode 1.8.2 incorrectly converts `ioprio=off` to priority 0, so do not use that value.
The installed kernel rejects GameMode's `SCHED_ISO` requests.
These settings retain GameMode integration without elevating CPU priority or forcing GPU clocks.
Restart `gamemoded` after changing its system configuration while no game client runs.
Its custom power-profile hooks remain separate, and its exit hook selects balanced rather than restoring an arbitrary previous profile.
Do not raise audio scheduling priority or force a tiny system-wide quantum without measured underruns and a separate test.

Run the isolated routing and preset-safety regression check with `bash tests/audio-routing.sh`.
It uses temporary state and does not change real devices or play test sounds.

## Prompt and tracked copies

The fish prompt is Tide, which loads from the fish functions directory. Install it with `fisher install IlanCosman/tide` on a new machine. The `oh-my-posh` themes stay tracked for reuse, but no file loads them.

`home/.config/zed/settings.json`, `home/.config/rclone/rclone.conf`, and the rclone sync scripts are tracked. The Zed copy has an empty Context7 key and a placeholder Ollama URL. The rclone copy keeps only the remote name and type, with no client secret or token. Set the real values in the live files. Never copy a live Zed or rclone file into the checkout.

`home/.config/Code/extensions.txt` stays tracked as a reinstall reference. The live machine no longer has the file. `dconf/user.dump` was generated state, so it is out of the repository.

`home/.omp/AGENTS.md` and `home/.claude/rules/asd-ste100.md` are tracked symlinks into `home/.agents/`. `apply.sh --configs` creates them after the file copy pass.

The locale is `en_GB`, and upstream ships no `en_GB` translation file. The two readers log a warning until `en_GB.json` exists. Copy `en_US.json` to `en_GB.json` in `~/.config/quickshell/ii/translations/` and in `~/.config/illogical-impulse/translations/` to stop the warning after an upstream update.

## Thorium and KDE Connect

Thorium is the browser. The store extension `bdlhicpempabeliieeiehehfbaopafcf` sends pages to KDE Connect devices, but it needs its own native host. The stock `plasma-browser-integration` host allows only the Plasma Integration extension ID.

Install the host binary from the extension release page, then keep mode `755`:

```sh
curl -fL -o /tmp/kdeconnect-host.tar.gz \
  https://github.com/2u841r/kdeconnect-chrome-extension/releases/download/v0.2.0/kdeconnect-chrome-extension-0.2.0-linux-amd64.tar.gz
mkdir -p ~/.config/thorium/NativeMessagingHosts
tar -xzf /tmp/kdeconnect-host.tar.gz -C /tmp
install -m 755 /tmp/kdeconnect-chrome-extension ~/.config/thorium/NativeMessagingHosts/com.0xc0dedbad.kdeconnect_chrome
```

The tracked manifest names that binary and allows only this extension ID. Restart Thorium after a host change, because the browser reads native host manifests at start-up.

Check the host without a browser. A device list proves the D-Bus link works:

```sh
~/.config/thorium/NativeMessagingHosts/com.0xc0dedbad.kdeconnect_chrome -devices
```

Device choice stays in extension storage. Set a default device in the extension options, or leave it unset to pick a device for each share.

Chromium sizes the popup from the document width. The upstream popup uses nowrap device rows and no width, so the popup collapsed to a narrow strip and clipped its content. A tracked note: the local patch adds `min-width: 340px` to `css/popup.css` in the installed extension.

```css
html, body { min-width: 340px; }
```

The original file is at `~/.local/state/kdeconnect-ext-fix-20261120/popup.css.orig`. An extension update replaces `css/popup.css`, so reapply the rule after a version change.

## Red Dead Redemption 2

The HP Pavilion 14-EY0789AU uses a Ryzen 7 7840U and Radeon 780M integrated graphics.
The GPU shares approximately 16 GB of system RAM.
The Samsung SDC4197 OLED panel runs at 2880×1800 and 120 Hz.
The panel supports adaptive refresh from 48 to 120 Hz, but the current compositor configuration disables it.
The desktop uses SDR, so the game preset disables HDR.

`scripts/gaming/rdr2-780m.xml` stores the reviewed graphics preset.
It targets 60 FPS, not a guaranteed minimum.
Gameplay FPS remains unmeasured.
The preset uses 1440×900 output with FSR 2 Quality and 0.30 sharpening.
FSR 2 Quality reconstructs approximately 960×600 internal rendering.
The desktop scales the game output to the panel.
This reduces detail compared with native rendering.
Ultra textures preserve surface detail.
Reduced shadows, reflections, water physics, grass distance, and volumetrics reduce GPU load.
Half-refresh VSync targets 60 FPS on the 120 Hz panel.
The preset uses DirectX 12 and disables MSAA, FXAA, motion blur, and tree tessellation.
FSR 2 does not generate frames.
The Vulkan configuration produced a black 3D scene while the HUD remained visible.
DirectX 12 with FSR Quality is a diagnostic workaround, not a verified fix.
Confirm scene rendering after restart before judging performance.

Apply the preset only while the game is closed:

```sh
~/Scripts/bin/game-presets repair 1174180
```

Start the game directly through Steam.
RDR2's launch option uses the guarded wrapper and disables only MangoHud's additional frame limiter.
Restart the game after changing this option.
The configured overlay toggle is Right Shift + F12.
Steam stores this option in private `userdata/*/config/localconfig.vdf`.
Do not copy that file into this repository because it contains account credentials.
The reviewed `game-launch` wrapper restores graphics fields, then starts GameMode and MangoHud.
It does not force gamescope, spatial FSR, or a display resolution.
Keep the charger connected.
Check Settings → Graphics after launch because the game can normalize resolution identifiers.
Confirm Fullscreen, 120 Hz, 1440×900, FSR 2 Quality, and half-refresh VSync.
Use the built-in benchmark before claiming a measured frame rate.
Restore a saved `system.xml.before-780m-tuning-*` file to reverse the changes.

Reference: [FSR 2 image quality comparison](https://www.techpowerup.com/review/red-dead-redemption-2-dlss-vs-fsr-2-0-comparison/).

## Other game graphics presets

`scripts/gaming/780m-presets.json` records reviewed graphics overrides for this laptop.
Its paths are relative to the home directory.
The CS2 path uses a wildcard for the Steam account directory.
This manifest contains overrides, not complete game configuration files.
Merge only the listed keys into the existing files while the game is closed.
Do not replace a game configuration file with the manifest.
Do not copy whole Wine registries or Steam account files into this repository.

| Game | Saved configuration |
| --- | --- |
| Counter-Strike 2 | 1680×1050 native Wayland fullscreen at 120 Hz, CMAA2, medium textures, reduced effects, all dynamic shadows |
| BeamNG.drive | 1920×1200 fullscreen, FSR 3 custom at 67% render scale, normal textures and meshes, 60 FPS cap |
| Kerbal Space Program | 1920×1200 fullscreen, 4× antialiasing, full-resolution textures, fewer lights and shadows, 60 FPS cap |
| Max Payne 2 | 1920×1200, existing widescreen plugin's SMAA enabled, MSAA disabled, existing 60 FPS wrapper cap retained |
| Max Payne 3 | 1920×1200 fullscreen at 120 Hz, existing FXAA retained, MSAA and tessellation disabled, reduced reflections |
| Red Dead Redemption | 1920×1200 at 120 Hz, every-other-frame VSync, reduced shadows and draw distances, motion blur disabled |
| Trespasser | 1920×1200 fullscreen, 4× MSAA, 120 Hz with refresh interval 2, existing 61 FPS software cap retained |

These are starting configurations, not measured frame-rate guarantees.
No save files, controls, mods, traffic settings, or physics settings change.
BeamNG's dynamic reflections and mirrors remain disabled.
Its SSAO remains disabled, and its lighting and shadow settings remain Low.
Its FSR 3 custom mode is part of the native game, not an injected mod.
Red Dead Redemption keeps its existing antialiasing and upscaler selection.
Its Steam manifest reports a pending update, so installation readiness remains separate from graphics settings.
Max Payne 2 uses its existing widescreen and Direct3D wrapper plugins.
The task installs no additional plugins.
Trespasser's `tpass.ini` takes precedence over its registry display settings.
Its sound, memory, and existing rendering-distance options remain unchanged.

Each edited live file has an adjacent `.before-780m-YYYYMMDD-HHMMSS` recovery copy.
Restore that copy while the corresponding game is closed to reverse the change.
Do not make the configuration files read-only.
Games can normalize display identifiers or reset settings after hardware detection.
Check resolution, screen mode, antialiasing, and refresh rate after the next launch.
Use MangoHud gameplay readings rather than menu or loading-screen FPS to assess performance.
Do not run multiple games together when measuring performance.

### Recovery after system updates

Compare saved game settings with the reviewed presets before changing the driver or kernel.
Close the affected game before editing its settings. Save a private recovery copy first.
Restore only graphics fields. Preserve controls, audio preferences, mods, saves, and simulation settings.
Do not make settings files read-only or delete shader caches to prevent unexplained resets.

RDR2 can retain DX12 and FSR while other graphics fields differ from the preset.
Check fullscreen, sharpening, lighting, shadows, and volumetrics separately.
Refresh fractions `120/1` and `120000/1000` both mean 120 Hz. Preserve the game's normalized display identifiers.

BeamNG stores renderer preferences as nested JSON under `$pref`, not as literal slash-separated keys.
For example, `$pref/Video/defaultAnisotropy` means `["$pref"]["Video"]["defaultAnisotropy"]`.
Check output resolution, FSR render scale, texture quality, and the foreground frame limit.
The background frame limit does not replace the foreground frame limit.

Check the actual renderer after restarting the game. Saved settings alone do not prove rendering quality or gameplay FPS.
Treat kernel GPU timeouts separately from settings drift. Neither observation proves the cause of the other.


References:
- [BeamNG antialiasing and upscaling](https://documentation.beamng.com/support/troubleshooting/antialiasing_upscaling/)
- [Max Payne 3 settings and performance tradeoffs](https://www.nvidia.com/en-gb/geforce/news/max-payne-3-tweak-guide/)
- [Red Dead Redemption graphics options](https://rockstarintel.com/red-dead-redemption-pc-settings/)

## Game overlays and launch integration

`scripts/gaming/launch-options.json` records the reviewed Steam launch options.
Install the guarded launch options with the procedure in [Gaming update recovery](gaming.md).
Desktop Steam shortcuts already use the same application IDs and therefore inherit these options.
Never publish the account configuration or its recovery copy.

| Game | Active limiting policy |
| --- | --- |
| Counter-Strike 2 | MangoHud target 120 FPS, native Wayland fullscreen, VSync off |
| RDR2 | Existing half-refresh VSync on the 120 Hz display |
| BeamNG.drive | Existing in-game 60 FPS limiter |
| Kerbal Space Program | Existing in-game 60 FPS limiter |
| Max Payne 2 | Existing dxwrapper 60 FPS limiter |
| Max Payne 3 | MangoHud 60 FPS |
| Red Dead Redemption | MangoHud 60 FPS |
| Trespasser | Existing renderer synchronization and 61 FPS ceiling |

For games with an existing engine limiter, `MANGOHUD_CONFIG=read_cfg,fps_limit=0` disables the additional MangoHud limiter.
For CS2, the same mechanism overrides the global cinematic cap.
Its launcher selects SDL3's native Wayland backend and normal display scaling.
The CS2-only rule in `home/.config/hypr/custom/rules.lua` requests fullscreen when the game maps.
On this fractional-scale desktop, the former XWayland path stayed windowed despite saved fullscreen values and explicit launch flags.
A compositor-only fullscreen toggle on that XWayland surface left the game undersized.
Native Wayland plus the fullscreen rule fills the panel while retaining the lower rendering resolution.
Do not change the global XWayland scaling policy or add gamescope for this repair.
Confirm the live window state and actual image, rather than treating the saved video file as proof.
Busy development processes and memory pressure remained present during diagnosis and can still affect frame times.
`read_cfg` retains the shared telemetry and hotkeys when overriding the limiter.
These are caps and targets, not measured gameplay results.
Do not add another gamescope layer or force a Vulkan/OpenGL presentation mode through MangoHud.

The tracked and live MangoHud defaults both retain 60 FPS.
The overlay shows FPS, frame times, temperatures, memory, presentation mode, and Feral GameMode status.
Right Shift + F12 toggles visibility.
Left Shift + F2 records a 30-second local sample under `~/.local/state/MangoHud`.
Uploads remain disabled.
The log directory is private and does not belong in Git.

`scripts/gaming/trespasser.sh` supplies the existing Wine prefix and working directory.
Its desktop entry launches `~/Scripts/bin/trespasser`, installed through the normal script-link convention.
The launcher preserves game arguments, DLL settings, graphics configuration, and the renderer's existing cap.
Both 64-bit and 32-bit MangoHud and GameMode packages were already installed.
Do not inject the overlay globally into Steam, desktop applications, or the graphical session.
Quickshell's visual Game mode remains a separate manual toggle.
Linux MangoHud configuration does not configure the owner's Windows GTA V installation.

Run the isolated launcher check with `bash tests/game-launch.sh`.

The launcher also restores reviewed graphics fields before each managed game starts.
See [Gaming update recovery](gaming.md) for installation, opt-out, private backups, and compatibility failures.

## Gaming skill discovery

The canonical gaming guidance lives in the cluster checkout:

```text
~/dev/upayanmazumder/cluster/.claude/skills/laptop-gaming-optimization/SKILL.md
```

The cluster repository's `AGENTS.md` links that skill.
It contains general mechanisms, machine context, game-specific evidence, and Windows dual-boot recommendations for GTA V.
Windows recommendations remain untested until a Windows session supplies actual settings and gameplay measurements.

`home/.omp/agent/managed-skills/laptop-gaming-optimization/SKILL.md` mirrors the local managed discovery wrapper.
That wrapper points to the canonical skill instead of duplicating its references.
Restore it under `~/.omp/agent/managed-skills/laptop-gaming-optimization/SKILL.md` when rebuilding the workstation.
The cluster checkout must exist at the path above.
New agent sessions can discover the managed skill outside the cluster repository.
Existing sessions can read the canonical file directly.
Loading the skill does not apply its saved game presets.

## Gaming presentation context

The active desktop is Hyprland 0.57.2 with Quickshell 0.3.2 running `qs -c ii`.
The selected panel family is Illogical Impulse `ii`, with Nothing Liquid and the loaded `hyprglass` plugin.
Fish is the login shell, not the graphical desktop shell.
The 2880×1800 120 Hz panel uses 1.5 scaling, giving a 1920×1200 logical desktop.
The logical size does not establish a game's output or internal render resolution.
VRR, HDR, and direct scanout were disabled during the 2026-11-28 context inspection.
Tearing permission was enabled, but the monitor was not actively tearing.
XWayland uses zero compositor scaling, with `Xft.dpi = 144` for UI sizing.

Quickshell's Game mode is separate from Feral `gamemoderun`.
The shell detects it from disabled Hyprland animations.
Its glass service disables window and layer glass and forces all window opacity values to 1.0.
Normal desktop preferences remain active opacity 0.94, inactive 0.92, and fullscreen 0.90.
Use the existing shell toggle for an opaque, reduced-effect test instead of changing game gamma or adding competing opacity rules.
Restore the previous mode after a temporary test.
The Feral service was inactive during inspection, independently of the shell toggle.
No live desktop configuration changed during this context correction.

The canonical gaming skill's `references/machine.md` records the complete configuration chain and mutable-state checks.
