# Package Management

## Installing something new

1. Install it for real: `sudo pacman -S --needed <pkg>` (official repo) or
   `paru -S --needed <pkg>` (AUR). Verify it actually works before
   touching the repo -- don't record a package you haven't confirmed
   installs and runs cleanly.
2. Add it to the right file under `packages/`:
   - `packages/pacman.txt` -- official repo, no hardware dependency.
   - `packages/aur.txt` -- AUR, no hardware dependency.
   - `packages/hardware.txt` -- Sonder-specific hardware packages
     (amdgpu/vulkan/audio-codec/etc.). Rare to add to; most new software
     goes in the two files above.
   - Keep each file sorted, one package per line, no inline comments next
     to entries (header comment block at top only).
3. `git add packages/*.txt && git commit -m "..." && git push`.

Alternatively, after a session of installing several things: run
`./check-packages.sh` from the repo root, review the output, and add the
genuinely-new entries (see exclusions below) to the right `.txt` file in
one pass.

## What NOT to add, even though `check-packages.sh` will flag it

`check-packages.sh` diffs against the *entire* explicit/foreign package
list, which includes categories this repo deliberately excludes. Do not
add:

- OS-installer-scope packages: `base`, `base-devel`, `linux-cachyos*`,
  `linux-firmware`, `cachyos-*` (branding/tooling/mirrorlists/kernel
  manager), `grub*`, `mkinitcpio`, `sddm*`, `plymouth`, `os-prober`,
  filesystem tools (`btrfs-progs`, `xfsprogs`, `dosfstools`, `ntfs-3g`,
  etc.), network stack (`networkmanager*`, `iwd`, `bluez*`, `dnsmasq`,
  `wpa_supplicant`, etc.), hardware-detection utilities (`dmidecode`,
  `hwinfo`, `usbutils`, `lsscsi`, etc.). CachyOS's installer owns these;
  reinstalling them here risks fighting its own choices.
- `illogical-impulse-*` (any of them) -- local PKGBUILDs the
  `dots-hyprland` framework's own `./setup install` builds itself from
  bundled sources. They show up as "foreign" to pacman identically to a
  real AUR package, but `paru -S illogical-impulse-*` will fail with
  "target not found" -- confirmed breaking Sonder's bootstrap once
  (2026-08-03), do not repeat that mistake.
- System plumbing the installer or a package dependency already pulls:
  `sudo`, `haveged`, `logrotate`, `lsb-release`, `inetutils`,
  `debuginfod`, `bpftune-git`, `chwd`, `cryptsetup`, `device-mapper`,
  `lvm2`, `mdadm`, `efitools`, `libisoburn`, `sg3_utils`, `sysfsutils`,
  `turbostat`, `usb_modeswitch`, `conntrack-tools`, `modemmanager`,
  `netctl`, `nfs-utils`, `ntfsprogs`, `xl2tpd`.

If genuinely unsure whether something is OS-scope vs a real addition,
check `pacman -Qi <pkg>` for `Installed From` and reason about whether a
fresh CachyOS install already ships it -- if yes, it's not this repo's
job to track it.

## Steam Link

Install Steam Link for the current user from Valve's linked Linux source, Flathub:

```sh
flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub com.valvesoftware.SteamLink
flatpak run --user com.valvesoftware.SteamLink
```

This installation needs no administrator access.
Keep Flatpak's signature verification enabled.
Do not add filesystem overrides or open firewall ports for installation.
The package permits network, audio, display, and device access for streaming and controllers.

Update it with:

```sh
flatpak update --user com.valvesoftware.SteamLink
```

Keep pairing data and application state outside Git.
Pair only with a trusted computer that runs Steam with Remote Play enabled.

Source: [Valve Steam Remote Play](https://store.steampowered.com/remoteplay).

## Removing a package

Mirror the add flow: `sudo pacman -Rns <pkg>` (or `paru -Rns`), then
delete the line from the relevant `packages/*.txt`, commit.

## `apply.sh` behavior

`./apply.sh` (or `./apply.sh --packages`) runs, in order:

```sh
sudo pacman -S --needed --noconfirm $(packages/pacman.txt entries)
sudo pacman -S --needed --noconfirm $(packages/hardware.txt entries)
paru -S --needed --noconfirm $(packages/aur.txt entries)   # skipped if paru missing
```

It is idempotent -- re-running installs nothing new if the lists haven't
changed. This is the command to run after `git pull` if `packages/*.txt`
changed upstream (e.g. from another session).

## Quickshell and Qt updates

Quickshell uses private Qt APIs. Rebuild it after a Qt update when its startup log reports a version mismatch.
Reinstalling the same repository binary does not rebuild it.

The 2026-11-27 repair rebuilt Quickshell `0.3.2` against Qt `6.12.1`.
The local package version is `0.3.2-1.2`. Pacman manages the installed files.
The build directory is `~/.cache/quickshell-qt-rebuild/`.
The source archive passed SHA-256 verification:

```text
f14115a73c9fff6aa6399f924b632e88c3ce2cead2657f814a7825341f35baad
```

Use the [Arch package recipe](https://gitlab.archlinux.org/archlinux/packaging/packages/quickshell/-/raw/main/PKGBUILD) for the installed release.
Review the recipe before execution. Do not disable its source verification.
For this rebuild, `pkgrel` changed to `1.2`, and `CMAKE_BUILD_TYPE` changed to `Release`.
The distributor is `Sonder local Qt rebuild`, with `DISTRIBUTOR_DEBUGINFO_AVAILABLE=No`.
Keep the default features, including jemalloc and crash handling.
The additional build dependencies are `cli11` and `vulkan-headers`.

Build as the normal user with two compiler jobs:

```sh
cd ~/.cache/quickshell-qt-rebuild
CMAKE_BUILD_PARALLEL_LEVEL=2 nice -n 10 makepkg --noconfirm --nocheck
sudo pacman -U ./quickshell-0.3.2-1.2-x86_64.pkg.tar.zst
qs kill -c ii
qs -c ii -d
```

Save work before restarting the shell. Do not restart Hyprland for this repair.
Check the new shell log for a Qt mismatch warning.
Keep source archives, build output, and package binaries outside Git.
