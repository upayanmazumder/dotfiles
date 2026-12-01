#!/usr/bin/env python3
"""Check or restore reviewed graphics fields without publishing private state."""
import argparse
from contextlib import contextmanager
from datetime import datetime
from decimal import Decimal, InvalidOperation
import fcntl
from fractions import Fraction
import json
import os
from pathlib import Path
import re
import stat
import sys
import tempfile
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent
WRAPPER = '"$HOME/Scripts/bin/game-launch"'
PROCESSES = {
    "730": {"cs2"},
    "1174180": {"rdr2.exe"},
    "284160": {"beamng.drive.x64", "beamng.drive.x64.exe", "beamng.drive.exe"},
    "220200": {"ksp.x86_64", "ksp_x64.exe"},
    "12150": {"maxpayne2.exe"},
    "204100": {"maxpayne3.exe"},
    "2668510": {"rdr.exe"},
    "trespasser": {"trespass.exe"},
    "steam": {"steam"},
}
TOKEN = re.compile(r'//[^\n]*|"(?:\\.|[^"\\])*"|[{}]')


def quote(value):
    return '"' + value.replace('\\', '\\\\').replace('"', '\\"') + '"'


def unquote(value):
    return re.sub(r'\\([\\"])', r'\1', value[1:-1])


def equal(actual, expected):
    if actual == expected:
        return True
    if isinstance(actual, str) and isinstance(expected, str):
        try:
            return Decimal(actual) == Decimal(expected)
        except InvalidOperation:
            return False
    return False


def one(pattern, text, key, flags=0):
    matches = list(re.finditer(pattern, text, flags))
    if len(matches) != 1:
        raise ValueError(f"Expected one unique field: {key}")
    return matches[0]


def render(text, fmt, settings, defaults=None):
    """Return replacement text and changed keys. Reject missing text fields."""
    changes = []
    if fmt == "json":
        data = json.loads(text)
        for key, value in settings.items():
            node = data
            parts = key.split('/')
            for part in parts[:-1]:
                node = node[part]
            current = node.get(parts[-1], (defaults or {}).get(key))
            if not equal(current, value):
                node[parts[-1]] = value
                changes.append(key)
        return (json.dumps(data, indent=2) + '\n' if changes else text), changes
    if fmt == "xml":
        tree = ET.fromstring(text, parser=ET.XMLParser(target=ET.TreeBuilder(insert_comments=True)))
        refresh_keys = ('video/refreshRateNumerator', 'video/refreshRateDenominator')
        skip = set()
        if all(key in settings for key in refresh_keys):
            nodes = [tree.find(key) for key in refresh_keys]
            if all(node is not None for node in nodes):
                actual = Fraction(*(int(node.get('value')) for node in nodes))
                expected = Fraction(*(int(settings[key]) for key in refresh_keys))
                if actual == expected:
                    skip.update(refresh_keys)
        for key, value in settings.items():
            if key in skip:
                continue
            nodes = tree.findall(key) if '/' in key else tree.findall('.//' + key)
            if len(nodes) != 1:
                raise ValueError(f"Missing XML field or ambiguous schema: {key}")
            node = nodes[0]
            current = node.get('value', node.text)
            if not equal(current, value):
                if 'value' in node.attrib:
                    node.set('value', value)
                else:
                    node.text = value
                changes.append(key)
        if not changes:
            return text, []
        return '<?xml version="1.0" encoding="UTF-8"?>\n' + ET.tostring(tree, encoding='unicode') + '\n', changes
    if fmt == "wine-registry":
        for section, fields in settings.items():
            header = quote(section)[1:-1]
            match = one(r'^\[' + re.escape(header) + r'\][^\n]*\n(.*?)(?=^\[|\Z)', text, section, re.M | re.S)
            body = match[1]
            for key, value in fields.items():
                field = one(r'^(' + re.escape(quote(key)) + r'=dword:)([0-9a-fA-F]+)', body, key, re.M)
                if int(field[2], 16) != value:
                    body = body[:field.start(2)] + f'{value:08x}' + body[field.end(2):]
                    changes.append(section + '/' + key)
            text = text[:match.start(1)] + body + text[match.end(1):]
        return text, changes
    for key, value in settings.items():
        start, end = 0, len(text)
        if fmt == "ini":
            section, key_name = key.split('/', 1)
            section_match = one(r'^\[' + re.escape(section) + r'\][^\n]*\n(.*?)(?=^\[|\Z)', text, section, re.M | re.S)
            start, end = section_match.span(1)
        else:
            key_name = key
        body = text[start:end]
        if fmt == "vdf":
            match = one(re.escape(quote(key_name)) + r'\s+("(?:\\.|[^"\\])*")', body, key)
            current = unquote(match[1])
            replacement = quote(str(value))
            value_start, value_end = match.span(1)
        elif fmt in {"ini", "key-value"}:
            match = one(r'^[ \t]*' + re.escape(key_name) + r'[ \t]*=[ \t]*([^\r\n]*)', body, key, re.M)
            raw = match[1]
            current = re.split(r'\s*(?://|;|#)', raw, maxsplit=1)[0].rstrip()
            replacement = str(value)
            value_start = match.start(1)
            value_end = value_start + len(current)
        else:
            raise ValueError(f"Unsupported preset format: {fmt}")
        if not equal(current, str(value)):
            text = text[:start + value_start] + replacement + text[start + value_end:]
            changes.append(key)
    return text, changes


def running(app_id, proc=Path('/proc')):
    names = PROCESSES[app_id]
    for entry in proc.iterdir():
        if not entry.name.isdigit() or entry.name == str(os.getpid()):
            continue
        try:
            command = (entry / 'cmdline').read_bytes().split(b'\0', 1)[0].decode(errors='replace')
        except (FileNotFoundError, ProcessLookupError, PermissionError):
            continue
        if command.replace('\\', '/').rsplit('/', 1)[-1].lower() in names:
            return True
    return False


def state_home(home):
    return Path(os.environ.get('XDG_STATE_HOME', str(home / '.local/state')))


@contextmanager
def locked(home):
    directory = state_home(home) / 'gaming-recovery'
    directory.mkdir(parents=True, exist_ok=True, mode=0o700)
    with (directory / 'lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        yield directory


def save_changes(home, plans):
    """Back up every original before replacing any file. Detect concurrent edits."""
    if not plans:
        return
    for path, original, replacement in plans:
        if path.read_bytes() != original:
            raise ValueError(f"Configuration changed during recovery: {path.name}")
    backup = Path(tempfile.mkdtemp(prefix=datetime.now().strftime('%Y%m%d-%H%M%S-'), dir=state_home(home) / 'gaming-recovery'))
    for path, original, replacement in plans:
        dest = backup / path.relative_to(home.resolve())
        dest.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        fd = os.open(dest, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
        with os.fdopen(fd, 'wb') as stream:
            stream.write(original)
    for path, original, replacement in plans:
        fd, temporary = tempfile.mkstemp(prefix='.' + path.name + '.', dir=path.parent)
        try:
            with os.fdopen(fd, 'wb') as stream:
                os.fchmod(stream.fileno(), stat.S_IMODE(path.stat().st_mode))
                stream.write(replacement.encode('utf-8'))
                stream.flush()
                os.fsync(stream.fileno())
            if path.read_bytes() != original:
                raise ValueError(f"Configuration changed during recovery: {path.name}")
            os.replace(temporary, path)
        finally:
            Path(temporary).unlink(missing_ok=True)
    print(f"Recovery copy: {backup}")


def game_entries(app_id):
    if app_id == '1174180':
        tree = ET.parse(ROOT / 'rdr2-780m.xml').getroot()
        settings = {}
        for section in ('graphics', 'advancedGraphics', 'video'):
            for node in tree.find(section):
                if section == 'video' and node.tag in {'adapterIndex', 'outputIndex', 'resolutionIndex', 'resolutionIndexWindowed', 'refreshRateIndex'}:
                    continue
                settings[section + '/' + node.tag] = node.get('value', node.text)
        return [{"name":"Red Dead Redemption 2", "format":"xml", "settings":settings,
                 "path":".local/share/Steam/steamapps/compatdata/1174180/pfx/drive_c/users/steamuser/Documents/Rockstar Games/Red Dead Redemption 2/Settings/system.xml"}]
    return [entry for entry in json.loads((ROOT / '780m-presets.json').read_text())['games'] if entry['app_id'] == app_id]


def beamng_defaults(home):
    path = home / '.local/share/Steam/steamapps/common/BeamNG.drive/settings/defaults.json'
    text = path.read_text()
    return {key: json.loads(value)[1] for key, value in re.findall(r'"(GraphicUpscalingSharpness|fpsLimit)"\s*:\s*(\[[^\]\n]+\])', text)}


def repair(home, app_id, apply=False):
    home = home.resolve()
    with locked(home):
        if apply and running(app_id):
            raise ValueError(f"Game {app_id} is running. Close it before recovery.")
        plans = []
        for entry in game_entries(app_id):
            paths = list(home.glob(entry['path']))
            if len(paths) != 1:
                raise ValueError(f"Expected one configuration for {entry['name']}. Found {len(paths)}.")
            path = paths[0]
            if path.is_symlink() or not path.resolve().is_relative_to(home):
                raise ValueError('Refusing a symlink or configuration outside the home directory')
            path = path.resolve()
            original = path.read_bytes()
            defaults = beamng_defaults(home) if app_id == '284160' and entry['name'] == 'BeamNG.drive' else {}
            replacement, changes = render(original.decode('utf-8'), entry['format'], entry['settings'], defaults)
            print(f"{entry['name']}: " + (', '.join(changes) if changes else 'matches'))
            if changes:
                plans.append((path, original, replacement))
        if apply:
            if running(app_id):
                raise ValueError(f"Game {app_id} started during recovery")
            save_changes(home, plans)
        return len(plans)


def vdf_spans(text):
    """Read scalar spans and object boundaries without serializing account data."""
    tokens = [m for m in TOKEN.finditer(text) if not m[0].startswith('//')]
    fields, objects = {}, {}
    def parse(index, path, nested):
        while index < len(tokens):
            key = tokens[index]
            if key[0] == '}':
                if not nested:
                    raise ValueError('Unexpected VDF closing brace')
                objects[path] = key.start()
                return index + 1
            if not key[0].startswith('"') or index + 1 >= len(tokens):
                raise ValueError('Invalid VDF key/value')
            name = unquote(key[0]); value = tokens[index + 1]; child = path + (name,)
            if child in fields or child in objects:
                raise ValueError('Duplicate VDF field')
            if value[0] == '{':
                index = parse(index + 2, child, True)
            elif value[0].startswith('"'):
                fields[child] = (value.start(), value.end(), unquote(value[0]))
                index += 2
            else:
                raise ValueError('Invalid VDF value')
        if nested:
            raise ValueError('Unclosed VDF object')
        return index
    parse(0, (), False)
    return fields, objects


def migrate_options(text, policy):
    fields, objects = vdf_spans(text)
    prefix = ('UserLocalConfigStore', 'Software', 'Valve', 'Steam', 'apps')
    replacements = []
    for app_id, game in policy.items():
        path = prefix + (app_id,)
        if path not in objects:
            raise ValueError(f"Missing Steam record for {app_id}")
        field = fields.get(path + ('LaunchOptions',))
        if field:
            start, end, value = field
            identity = re.search(r'\bGAME_PRESET_ID=(\S+)', value)
            if identity and identity[1] != app_id:
                raise ValueError(f"Steam {app_id} has a conflicting preset ID")
            if WRAPPER not in value:
                if value.count('gamemoderun mangohud %command%') != 1:
                    raise ValueError(f"Steam {app_id} has an unrecognized launch chain. Review it manually.")
                value = value.replace('gamemoderun mangohud', WRAPPER, 1)
            if not identity:
                value = 'GAME_PRESET_ID=' + app_id + ' ' + value
            replacements.append((start, end, quote(value)))
        else:
            pos = objects[path]
            replacements.append((pos, pos, '\n\t\t"LaunchOptions"\t\t' + quote(game['launch_options']) + '\n'))
    for start, end, value in sorted(replacements, reverse=True):
        text = text[:start] + value + text[end:]
    return text


def install_options(home):
    if running('steam') or any(running(app) for app in PROCESSES if app != 'steam'):
        raise ValueError('Close Steam and all games before installing launch options')
    paths = list((home / '.local/share/Steam/userdata').glob('*/config/localconfig.vdf'))
    if len(paths) != 1:
        raise ValueError('Expected one Steam account. Review account selection manually.')
    path = paths[0]
    if path.is_symlink() or not path.resolve().is_relative_to(home.resolve()):
        raise ValueError('Refusing a Steam configuration outside the home directory')
    policy = json.loads((ROOT / 'launch-options.json').read_text())['steam']
    with locked(home):
        original = path.read_bytes()
        replacement = migrate_options(original.decode('utf-8'), policy)
        if replacement.encode('utf-8') != original:
            if running('steam'):
                raise ValueError('Steam started during installation')
            save_changes(home, [(path.resolve(), original, replacement)])
    print('Steam launch guards installed')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', choices=['check', 'repair', 'install-launch-options'])
    parser.add_argument('app_id', nargs='?', choices=[key for key in PROCESSES if key != 'steam'])
    args = parser.parse_args()
    home = Path.home()
    try:
        if args.command == 'install-launch-options':
            install_options(home)
            return 0
        if args.command == 'repair' and not args.app_id:
            parser.error('repair requires an app ID')
        changed = 0
        for app in [args.app_id] if args.app_id else [key for key in PROCESSES if key != 'steam']:
            changed += repair(home, app, args.command == 'repair')
        return int(changed > 0 and args.command == 'check')
    except (OSError, ValueError, KeyError, ZeroDivisionError, ET.ParseError) as error:
        print(f'Game presets: {error}', file=sys.stderr)
        return 2


if __name__ == '__main__':
    sys.exit(main())
