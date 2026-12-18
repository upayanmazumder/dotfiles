#!/usr/bin/env python3
"""Rebuild the pinned glass plugin when installed graphics dependencies change."""
import argparse
from datetime import datetime
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile

REVISION = '93dbe1907391b12699b57040ed694e4dc851a1e5'
PACKAGES = ['hyprland', 'hyprgraphics', 'hyprutils', 'hyprcursor', 'hyprlang', 'aquamarine', 'wayland', 'mesa']
PACKAGE_LOCK = Path('/var/lib/pacman/db.lck')


class PackageTransactionActive(RuntimeError):
    """Defer the build until the package transaction finishes."""


def output(command):
    return subprocess.check_output(command, text=True, stderr=subprocess.PIPE).strip()


def fingerprint(source):
    if PACKAGE_LOCK.exists():
        raise PackageTransactionActive('A package transaction is active. The timer will check again after it finishes.')
    if output(['git', '-C', str(source), 'rev-parse', 'HEAD']) != REVISION:
        raise RuntimeError('Unexpected hyprglass source revision. Review compatibility before changing the pin.')
    if output(['git', '-C', str(source), 'status', '--porcelain']):
        raise RuntimeError('The hyprglass source has local changes. Preserve and review them first.')
    identity = output(['pacman', '-Q', *PACKAGES]) + '\n' + REVISION
    return hashlib.sha256(identity.encode()).hexdigest()


def dependencies_ready(plugin):
    result = subprocess.run(['ldd', str(plugin)], capture_output=True, text=True)
    return result.returncode == 0 and 'not found' not in result.stdout + result.stderr


def build(source, destination):
    """Build a clean archive. Do not modify the installed source checkout."""
    with tempfile.TemporaryDirectory(prefix='hyprglass-build-') as directory:
        work = Path(directory)
        archive = work / 'source.tar'
        subprocess.run(['git', '-C', str(source), 'archive', '--format=tar', '-o', str(archive), REVISION], check=True)
        with tarfile.open(archive) as stream:
            stream.extractall(work / 'source', filter='data')
        subprocess.run(['make', '-C', str(work / 'source'), '-j2', 'HYPRGLASS_VERSION=nothing-liquid-93dbe19'], check=True)
        subprocess.run(['strip', '--strip-debug', '-o', str(destination), str(work / 'source/hyprglass.so')], check=True)


def healthy(status):
    return status.get('active') is True and status.get('versionCheck') == 'match' and status.get('shaders') == 'ready'


def activate():
    if not os.environ.get('HYPRLAND_INSTANCE_SIGNATURE'):
        print('Plugin installed. The next Hyprland session will load it.')
        return False
    runtime = json.loads(output(['hyprctl', '-j', 'version']))
    installed = output(['Hyprland', '--version'])
    match = re.search(r'Version ABI string: (\S+)', installed)
    if not match or runtime.get('abiHash') != match[1]:
        print('Plugin installed for the updated compositor. Activation waits for a new desktop session.')
        return False
    try:
        if healthy(json.loads(output(['hyprctl', '-j', 'hyprglass', 'status']))):
            print('The running glass plugin is healthy. No unload or restart is needed.')
            return True
    except subprocess.CalledProcessError:
        pass  # An unloaded plugin has no status dispatcher.
    subprocess.run(['hyprctl', 'reload'], check=True)
    errors = output(['hyprctl', 'configerrors'])
    if errors:
        raise RuntimeError('Hyprland reports configuration errors. Inspect hyprctl configerrors.')
    if not healthy(json.loads(output(['hyprctl', '-j', 'hyprglass', 'status']))):
        raise RuntimeError('The rebuilt plugin is not healthy. Inspect the service journal.')
    print('The glass plugin is active with ready shaders and a matching ABI.')
    return True


def save_stamp(path, record):
    temporary = path.with_suffix('.json.new')
    temporary.write_text(json.dumps(record) + '\n')
    os.replace(temporary, path)


def update(home, force=False):
    source = home / '.local/share/nothing-liquid/source/hyprglass'
    plugin = home / '.local/lib/nothing-liquid/hyprglass.so'
    state = Path(os.environ.get('XDG_STATE_HOME', str(home / '.local/state'))) / 'nothing-liquid-update'
    state.mkdir(parents=True, exist_ok=True, mode=0o700)
    with (state / 'lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        current = fingerprint(source)
        stamp = state / 'build.json'
        previous = json.loads(stamp.read_text()) if stamp.exists() else {}
        if not force and previous.get('fingerprint') == current and plugin.exists() and dependencies_ready(plugin):
            if previous.get('pending') and activate():
                previous['pending'] = False
                save_stamp(stamp, previous)
            print('Glass build matches installed graphics packages.')
            return
        plugin.parent.mkdir(parents=True, exist_ok=True)
        fd, temporary = tempfile.mkstemp(prefix='.hyprglass-', suffix='.so', dir=plugin.parent)
        os.close(fd)
        candidate = Path(temporary)
        try:
            build(source, candidate)
            if not dependencies_ready(candidate):
                raise RuntimeError('The rebuilt plugin has unresolved library dependencies')
            if fingerprint(source) != current:
                raise RuntimeError('Graphics packages changed during the build. The installed plugin remains unchanged.')
            if plugin.exists():
                backup = Path(tempfile.mkdtemp(prefix='backup-' + datetime.now().strftime('%Y%m%d-%H%M%S-'), dir=state)) / 'hyprglass.so'
                shutil.copyfile(plugin, backup)
                backup.chmod(0o600)
            candidate.chmod(0o755)
            os.replace(candidate, plugin)
            previous = {'fingerprint':current, 'pending':True}
            save_stamp(stamp, previous)
            if activate():
                previous['pending'] = False
                save_stamp(stamp, previous)
        finally:
            candidate.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--rebuild', action='store_true', help='Rebuild even when installed package versions match')
    args = parser.parse_args()
    try:
        update(Path.home(), args.rebuild)
    except PackageTransactionActive as error:
        print(f'Glass update deferred: {error}')
        return 0
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        print(f'Glass update failed: {error}', file=sys.stderr)
        if shutil.which('notify-send') and os.environ.get('WAYLAND_DISPLAY'):
            subprocess.run(['notify-send', '-u', 'critical', 'Glass rebuild failed', 'The previous plugin remains available. Inspect: journalctl --user -u glass-update.service'], check=False)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
