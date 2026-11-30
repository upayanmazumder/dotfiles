#!/usr/bin/env python3
"""Install left-hand traffic rules for Italy. Reload the map after installation.

Run with python3 scripts/gaming/beamng-italy-left-traffic.py.
Disable italy_left_traffic in BeamNG's Mods Manager to restore the default rules.
The mod changes traffic rules, not signs or fixed one-way road geometry.
Game metadata stays local and does not enter this repository.
"""

from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile


def main() -> None:
    home = Path.home()
    game = home / ".local/share/Steam/steamapps/common/BeamNG.drive"
    user = home / ".local/share/BeamNG/BeamNG.drive/current"
    member = "levels/italy/info.json"
    if (user / member).exists():
        raise SystemExit("Italy has a local info.json override. Preserve it before installation.")
    with ZipFile(game / "content/levels/italy.zip") as archive:
        original = archive.read(member)
    # Preserve BeamNG's relaxed JSON and all original map metadata.
    if not original.startswith(b"{") or b'"roadRules"' in original:
        raise SystemExit("Italy metadata changed. Review its road rules before installation.")
    modified = b'{\n  "roadRules": {"rightHandDrive": true},' + original[1:]
    target = user / "mods/italy_left_traffic.zip"
    target.parent.mkdir(parents=True, exist_ok=True)
    temporary = target.with_suffix(".zip.tmp")
    with ZipFile(temporary, "w", ZIP_DEFLATED) as archive:
        archive.writestr(member, modified)
    temporary.replace(target)
    print(f"Installed {target}. Reload Italy to apply left-hand traffic.")


if __name__ == "__main__":
    main()
