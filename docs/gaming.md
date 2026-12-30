# Gaming update recovery

This setup preserves the reviewed Radeon 780M presets across game starts and repairs the glass plugin after graphics package updates.
It does not guarantee compatibility with future drivers, kernels, game versions, or compositor APIs.

## Ownership

| Component | Source |
| --- | --- |
| RDR2 graphics | `scripts/gaming/rdr2-780m.xml` |
| Other graphics fields | `scripts/gaming/780m-presets.json` |
| Steam launch policy and per-game limits | `scripts/gaming/launch-options.json` |
| Preset checks, recovery, and Steam migration | `scripts/gaming/game_presets.py` |
| GameMode and MangoHud entry point | `scripts/gaming/game-launch.sh` |
| Glass rebuild and ABI checks | `scripts/desktop/glass_update.py` |
| Automatic glass checks | `home/.config/systemd/user/glass-update.{service,timer}` |

The repository owns these sources. Package updates do not install generated copies over them.
Private Steam files, Wine registries, saves, caches, recovery copies, and compiled plugins stay outside Git.
[Machine settings](machine.md) records the graphics targets and their evidence limits.

## Installation

Close games normally. Exit Steam before migrating its account configuration.
Run this command from the repository:

```sh
./scripts/gaming/gaming-setup.sh
```

The command performs these operations:

1. Refuse installation while Steam or a managed game runs.
2. Preserve a private copy of changed Steam configuration.
3. Replace only the existing GameMode/MangoHud launch chain with the guarded launcher.
4. Preserve custom arguments and unrelated account fields.
5. Install the normal `~/Scripts/bin` links and the two user units.
6. Enable `glass-update.timer` without restarting the desktop.

The migration rejects unknown launch chains and ambiguous Steam accounts.
It does not discard custom launch commands or guess which account owns the settings.
Inspect such configurations before migrating them manually through Steam Properties.
The policy file supplies the complete reviewed options for each managed Steam game.

No root permission or Pacman hook is required.
The existing compiler, development headers, `make`, `strip`, Git, Python 3.12 or later, and `ldd` must remain installed.
The pinned source checkout must exist at `~/.local/share/nothing-liquid/source/hyprglass`.
[The plugin installation procedure](config-management.md#build-the-plugin) supplies the source revision.

## What happens before a game starts

Steam supplies an explicit `GAME_PRESET_ID` through its launch options.
Trespasser supplies its ID through its launcher.
The wrapper validates and restores only the graphics fields listed in the reviewed preset.
It then starts the existing GameMode and MangoHud chain.
It does not add gamescope, another FSR pass, or another frame limiter.
CS2 is the exception. Its launch options run the wrapper inside gamescope with the X11 backend.
The Steam overlay takes no input on native Wayland.

The recovery tool validates every affected file before writing any changes.
It rejects active games, ambiguous paths, final-file symlinks, and paths outside the home directory.
Each changed file receives a private backup before atomic replacement.
Concurrent changes cause recovery to stop instead of overwriting newer contents.
An invalid format or unsupported schema blocks the launch and reports the error.
The tool does not edit a running game's files or make settings read-only.

BeamNG's renderer preferences use nested JSON under `$pref`.
Its saved settings omit values that match shipped defaults.
The tool reads the installed defaults for sharpening and the foreground frame limit before reporting drift.
RDR2 keeps its current GPU description and normalized display identifiers.
Equivalent refresh fractions remain unchanged. A genuinely different refresh rate returns to the reviewed 120 Hz target.

A game can still reset settings during hardware detection after this check.
Inspect the actual image and renderer log after a game or driver update.
The next guarded launch repairs saved drift again. This does not prove the game accepted every field during gameplay.

## Intentional settings changes

Managed graphics fields return to the reviewed preset on each launch.
To keep a different target, edit its preset source in this repository.
Do not copy full private configuration files into Git.

For a temporary comparison, prepend `GAME_PRESETS=off` to that game's Steam launch options.
This disables preset recovery only. GameMode, MangoHud, and existing frame-limit arguments remain active.
Remove that variable to restore normal recovery.
For Trespasser, use this command:

```sh
GAME_PRESETS=off ~/Scripts/bin/trespasser
```

## What happens after a system update

The user timer checks one minute after the user manager starts, then five minutes after each completed check.
It compares the pinned source revision and installed graphics package versions with the last successful build.
A kernel-only update does not trigger an unnecessary plugin rebuild.
A Pacman transaction defers the check until the next timer activation.

When dependencies change, the service builds a clean archive of the pinned source with two compiler jobs.
It does not modify that checkout, download another revision, or execute an upstream installer.
It checks library resolution and package identity again before installing the candidate.
A compile failure, missing dependency, or concurrent package update leaves the installed plugin unchanged.
The service saves the preceding binary privately before replacing it atomically.
Successful build metadata also uses atomic replacement.

The service never unloads a healthy plugin, restarts Quickshell, or restarts Hyprland.
If the running compositor's ABI differs from the installed compositor, activation waits for a new desktop session.
A healthy existing plugin remains loaded until the normal session restart.
If the plugin is absent and the ABI matches, the service reloads the existing compositor configuration.
It then checks configuration errors, plugin activation, ABI agreement, and shader readiness.
Failures appear in the user journal and generate a desktop notification when the session supports notifications.

After an incompatible future compositor update, review a newer plugin revision before changing the pin.
Do not bypass the ABI guard or replace SONAME links to load an incompatible binary.
The timer cannot repair upstream source incompatibility, a driver fault, or a failed native package update.

## Checks and recovery

Check effective saved settings without changing game files:

```sh
~/Scripts/bin/game-presets check
~/Scripts/bin/game-presets check 1174180
```

`check` returns `0` for matching settings, `1` for drift, and `2` for an error.
An error also covers missing configuration or ambiguous accounts.
For manual recovery, close the affected game first:

```sh
~/Scripts/bin/game-presets repair 1174180
~/Scripts/bin/game-presets repair 284160
```

Other IDs are `730` for CS2, `220200` for KSP, `12150` for Max Payne 2, `204100` for Max Payne 3,
and `2668510` for Red Dead Redemption. Trespasser uses `trespasser`.
A successful repair returns `0`, including when no changes are necessary.

Inspect the automatic service:

```sh
systemctl --user status glass-update.timer
journalctl --user -u glass-update.service -n 60
hyprctl -j hyprglass status
hyprctl configerrors
```

Request a check immediately:

```sh
systemctl --user start glass-update.service
```

During package transactions, glass checks defer without a failure notification.
The timer checks again after five minutes.
Build and activation failures still produce critical notifications.

Force a clean build after reviewing a failed build:

```sh
~/Scripts/bin/glass-update --rebuild
```

Game backups retain home-relative paths under `~/.local/state/gaming-recovery/<timestamp>/`.
Glass backups live under `~/.local/state/nothing-liquid-update/backup-<timestamp>/`.
Both locations follow `XDG_STATE_HOME` when set.
Backup directories use mode `700`. Backup files use mode `600`.
The tools do not delete older recovery copies automatically.
Restore only the affected file while its application is closed.
Do not restore an old plugin unless its ABI matches the installed compositor and libraries.

To stop automatic glass builds:

```sh
systemctl --user disable --now glass-update.timer
```

Disabling the timer does not unload the active plugin.
To remove automatic game recovery, use `GAME_PRESETS=off` or restore reviewed launch options through Steam.
The preset checker remains available independently.

## Minecraft Java

The launcher profile "Fabric 26.4 + Iris" uses `~/.local/bin/minecraft-java` as its Java executable (`javaDir`).
The wrapper starts the bundled Java runtime under `gamemoderun`.
`MINECRAFT_JAVA` can select another Java executable.
The "Jurassic Reborn + TaCZ" profile uses `~/.local/bin/minecraft-jurassic-java`, which selects system Java 21.
This profile runs Minecraft 1.21.1 with NeoForge in `~/.minecraft/instances/jurassic-tacz`.
Its mods are Jurassic Reborn, TaCZ, Citadel, GeckoLib, JEI, Sodium, and the natural spawning add-on.
The instance contains no shaders and does not share saves or mods with the Fabric profile.
Keep game files, saves, and launcher credentials outside this repository.
GameMode retains power-profile hooks and screensaver inhibition without forcing GPU clocks.
The GPU driver controls boost.
Normal CPU scheduling avoids unsupported `SCHED_ISO` requests and renicing conflicts.
GameMode requests best-effort I/O priority 4 rather than priority 0.
The wrapper also sets `eDP-1` to 1920x1200 at scale 1 while the game runs.
Hyprland upscales that mode to the panel.
The native `2880x1800@120` mode at scale 1.5 returns when Java exits.
Set `MC_RENDER` to use another render size, for example `MC_RENDER=1600x1000`.

The wrapper does not use gamescope.
Under gamescope, Iris shaders showed black artefacts and the cursor stayed in the centre of the screen.
`options.txt` sets the OpenGL backend (`preferredGraphicsBackend:"opengl"`), because shader packs target OpenGL.
The default backend on this machine is Vulkan.

Keep the Jurassic profile at `-Xms1G -Xmx5G -XX:+UseG1GC`.
The heap limit does not include native allocations or GPU memory.
The 780M shares system RAM, so do not assign most physical memory to the Java heap.
Render distance 8 and simulation distance 6 remain the starting settings.
These values do not establish gameplay stability or FPS.

The Jurassic wrapper writes private diagnostics under `~/.local/state/minecraft/jurassic-tacz/`.
`XDG_STATE_HOME` overrides that state directory.
GC and safepoint logs rotate at approximately 4 MiB with three rotated files.
Fatal JVM reports use `hs_err_pid<PID>.log`.
Keep these reports outside Git because fatal reports can contain private launch arguments.

A launcher update can reset the profile's Java path.
Check `javaDir` in `~/.minecraft/launcher_profiles.json` if the wrapper stops running.
A low GPU clock alone does not establish a performance cap.

### Natural dinosaur spawns

Install [Jurassic Reborn Natural Spawning Addon 1.1](https://modrinth.com/mod/jurassic-reborn-natural-spawning-addon/version/SZzBOunJ)
for Minecraft 1.21.1 and NeoForge.
Keep the repaired Jurassic Reborn 1.4.2 jar and its existing dependencies.
In the instance's `config/jurassicreborn-common.toml`, set `[general] naturalspawningaddon = true`.
The add-on uses biome-specific spawn weights and herd sizes.
Keep its published weights and normal mob limits rather than increasing spawn density.
Its default configuration also permits wild hybrids.
Wild carnivores can attack players.
Explore new terrain for chunk-generation spawns.
Do not delete existing chunks or change fossil retrofit settings to enable creature spawning.
Keep the add-on jar and game saves outside Git.

## Verification boundaries

Run the isolated checks from the repository:

```sh
python3 -B -m unittest discover -s tests -p 'test_*.py' -v
bash tests/game-launch.sh
```

These checks cover graphics restoration, default omission, normalized refresh rates, private backups, idempotency,
active-game refusal, malformed schemas, launch migration, failed builds, package transactions, and ABI mismatches.
The fixtures use temporary files and do not change real games or the desktop.
The same checks run through `tests/ci.sh` in GitHub Actions.

For runtime verification, start one game through its normal launcher.
Check fullscreen presentation, the actual renderer, MangoHud visibility, and GameMode activation.
Saved configuration, menu FPS, and a successful plugin build do not establish gameplay performance.

Kernel video-engine timeouts remain a separate driver investigation.
Neither restoring game settings nor rebuilding the glass plugin proves that a browser GPU timeout is fixed.
Keep kernel logs and error details before selecting a driver workaround.
Do not disable unrelated acceleration, change boot slots, or modify AMD power masks without separate evidence.

Sources: [systemd timer semantics](https://github.com/systemd/systemd/blob/main/man/systemd.timer.xml),
[GameMode configuration](https://github.com/FeralInteractive/gamemode/blob/master/example/gamemode.ini),
[Hyprland plugin guidance](https://wiki.hypr.land/Plugins/Using-Plugins/).
