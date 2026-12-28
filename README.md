# dotfiles

My CachyOS setup on Sonder. The desktop starts with [end-4/dots-hyprland](https://github.com/end-4/dots-hyprland). This repo keeps the files I change on top of it: Hyprland overrides, selected Quickshell changes, shell settings, system configuration, and scripts.

`home/` maps to `$HOME`, `etc/` maps to `/etc`, and `usr/` maps to `/usr` (my GRUB theme, plus my changes to the SDDM Silent theme). `home/.omp/` holds my omp config and the skills it created. `scripts/` contains commands linked into `~/Scripts/bin`. `plymouth-obsidian/` is my own Plymouth boot theme with its installer. Package lists live in `packages/`. I keep the end-4 base in its own checkout so updates to it do not get mixed with my overrides.

## Setup

Install CachyOS and the end-4 desktop framework first. The framework supplies `~/.config/hypr/hyprland/` and most of `~/.config/quickshell/ii/`. Check `docs/config-management.md` and the package lists before applying the files here.

```sh
./apply.sh --scripts
./apply.sh --configs
```

`--scripts` installs the command links. `--configs` copies files that do not exist yet. It leaves changed files alone, including root-owned files under `/etc`. To replace one reviewed home file, run `./apply.sh --replace-home PATH`. The script saves the old copy under `.apply-backups/`. Running `./apply.sh` with no option also installs the listed packages.

For persistent game presets and automatic glass rebuilds, follow [Gaming update recovery](docs/gaming.md).

`campus-portal/` signs in to the open campus Wi-Fi portal and handles the nightly outage. Follow [Campus Wi-Fi sign-in](docs/campus-wifi.md) to install it and save the credentials.

`/etc/docker/daemon.json` trusts the syn registry over the tailnet. It also trusts the local k3d registry on `localhost:5050`.

`home/.config/k3d/sonder.yaml` defines the local dev cluster. Create it with `k3d cluster create --config ~/.config/k3d/sonder.yaml`, then run `kubectl config rename-context k3d-sonder sonder`. Set `docker update --restart=no` on `k3d-sonder-server-0`, `k3d-sonder-serverlb` and `sonder-registry`, so the cluster does not start at boot. Start it with `k3d cluster start sonder` and stop it with `k3d cluster stop sonder`. The kubectl context `vps` is the remote k3s cluster.

## Editing

Edit a file in `home/` or `etc/` and test it on the machine. Both sync scripts show live differences without copying them. Use `--pull` with a mirror-relative path to import one file after reviewing it. `docs/machine.md` records machine-specific behavior.

Keep private data outside Git. The hotspot reads its SSID and password from `~/.config/hotspot/credentials`, which must have mode `600`. The tracked Zed settings and rclone config omit the Context7 key, the Ollama URL, and the Google Drive credentials. Review every diff and scan the repository before publishing changes.

AI agents must record relevant system changes here and push them during the same task.
They must ask before including ambiguous paths.
Sonder also watches reviewed paths through `dotfiles-autosync.path`.
The isolated publisher pushes safe snapshots without changing this checkout.
See `docs/config-management.md` for the allowlist, failure handling, and custom GRUB setup.

## Tests and releases

Run `./tests/ci.sh` before you push changes. It checks shell syntax, release tags, Python tests, and Plymouth unit tests.
GitHub Actions runs the same checks for pull requests, pushes to `main`, and version tags.

Use annotated Semantic Versioning tags such as `v0.1.0`. A tag push runs the checks and creates a GitHub release with generated notes.
Use `-alpha.N`, `-beta.N`, or `-rc.N` for a non-production release. The workflow marks it as a prerelease and adds a warning.
Do not use a stable tag until the configuration is production-ready.

```sh
git tag -a v0.1.0-rc.1 -m "Pre-release v0.1.0-rc.1"
git push origin v0.1.0-rc.1
```

This repository tracks one frequently changing machine. It does not define long-term support releases.

## What is not tracked

Credentials, API keys, SSH keys, kubeconfigs, Wi-Fi profiles, browser and Electron profiles, shell history, caches, application databases, `sudoers.d`, and `machine-id` stay on the machine. A few files are tracked with the secret removed. `home/setup-hotspot.sh` has a `CHANGE_ME_MIN_8_CHARS` placeholder, and `home/.config/plasma-nm` omits the hotspot password. The hotspot needs a sudoers rule for `create_ap`, which I do not publish. Wallpapers are not tracked either, but `config.json` refers to one by path.

Some tracked files depend on packages I install separately. `etc/pam.d/system-login` calls Howdy, so it only works with `howdy-bin`. `etc/fstab`, `mkinitcpio.conf` and `pacman.conf` fit this laptop, so read them before copying.

## License

GPL-3.0, because the Quickshell changes derive from end-4's GPL-3.0 code. See `LICENSE` and `THIRD_PARTY.md` for other sources and files I left out.
