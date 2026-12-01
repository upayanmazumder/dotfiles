"""Isolated tests for graphics recovery and private launch configuration."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/gaming/game_presets.py"
spec = importlib.util.spec_from_file_location("game_presets", SCRIPT)
g = importlib.util.module_from_spec(spec)
spec.loader.exec_module(g)


@patch.dict('os.environ', {}, clear=True)
class PresetTests(unittest.TestCase):
    def test_nested_json_preserves_controls_and_recognizes_defaults(self):
        source = '{"$pref":{"Video":{"defaultAnisotropy":2}},"steering":false}'
        result, changes = g.render(source, "json", {"$pref/Video/defaultAnisotropy":8})
        self.assertEqual(json.loads(result), {"$pref":{"Video":{"defaultAnisotropy":8}},"steering":False})
        self.assertEqual(changes, ["$pref/Video/defaultAnisotropy"])
        source = '{"steering":false}'
        self.assertEqual(g.render(source, "json", {"fpsLimit":60}, {"fpsLimit":60}), (source, []))

    def test_xml_preserves_gpu_identifiers_and_unrelated_settings(self):
        source = '<root><graphics><fsr value="0.9"/></graphics><video><refresh value="120000"/></video><gpu>Current GPU</gpu></root>'
        result, changes = g.render(source, "xml", {"graphics/fsr":"0.300000"})
        tree = g.ET.fromstring(result)
        self.assertEqual(tree.find("graphics/fsr").get("value"), "0.300000")
        self.assertEqual(tree.find("video/refresh").get("value"), "120000")
        self.assertEqual(tree.findtext("gpu"), "Current GPU")
        self.assertEqual(changes, ["graphics/fsr"])
        self.assertEqual(g.render(source, "xml", {"video/refresh":"120000.0"}), (source, []))

    def test_unknown_xml_schema_fails_without_guessing(self):
        with self.assertRaisesRegex(ValueError, "Missing XML"):
            g.render('<root><old value="1"/></root>', "xml", {"new":"2"})

    def test_equivalent_refresh_fraction_is_preserved_but_wrong_rate_is_repaired(self):
        source = '<root><video><refreshRateNumerator value="120000"/><refreshRateDenominator value="1000"/></video></root>'
        target = {'video/refreshRateNumerator':'120', 'video/refreshRateDenominator':'1'}
        self.assertEqual(g.render(source, 'xml', target), (source, []))
        result, _ = g.render(source.replace('120000', '60000'), 'xml', target)
        tree = g.ET.fromstring(result)
        self.assertEqual(tree.find('video/refreshRateNumerator').get('value'), '120')
        self.assertEqual(tree.find('video/refreshRateDenominator').get('value'), '1')

    def test_ini_and_key_value_preserve_comments_and_other_sections(self):
        source = '[OTHER]\nSMAA=0\n[GRAPHICS]\nSMAA = 0 // requires wrapper\n'
        result, _ = g.render(source, "ini", {"GRAPHICS/SMAA":"1"})
        self.assertEqual(result, source.replace('SMAA = 0', 'SMAA = 1'))
        result, _ = g.render('WIDTH = 640\nCONTROLS = keep\n', "key-value", {"WIDTH":"1920"})
        self.assertEqual(result, 'WIDTH = 1920\nCONTROLS = keep\n')

    def test_registry_keeps_other_values_and_sections(self):
        source = 'WINE REGISTRY Version 2\n[Software\\\\Game] 123\n"Width"=dword:00000280\n"Controls"="keep"\n\n[Other]\n"Width"=dword:00000001\n'
        result, _ = g.render(source, "wine-registry", {"Software\\Game":{"Width":1920}})
        self.assertEqual(result, source.replace('00000280', '00000780'))

    def test_vdf_changes_only_selected_video_key(self):
        source = '"video"\n{\n "width" "640"\n "controls" "keep"\n}\n'
        result, _ = g.render(source, "vdf", {"width":"1920"})
        self.assertEqual(result, source.replace('"640"', '"1920"'))
        with self.assertRaisesRegex(ValueError, "unique"):
            g.render(source + '"width" "800"', "vdf", {"width":"1920"})

    def test_repair_is_idempotent_and_backup_is_private(self):
        with tempfile.TemporaryDirectory() as d:
            home = Path(d)
            p = home / "settings.json"
            old = '{"width":640,"controls":"keep"}'
            p.write_text(old)
            entry = {"name":"Test", "path":"settings.json", "format":"json", "settings":{"width":1920}}
            with patch.object(g, "game_entries", return_value=[entry]), patch.object(g, "running", return_value=False):
                self.assertEqual(g.repair(home, "730", True), 1)
                self.assertEqual(g.repair(home, "730", True), 0)
            self.assertEqual(json.loads(p.read_text())["controls"], "keep")
            backups = list((home / ".local/state/gaming-recovery").glob('*/settings.json'))
            self.assertEqual(len(backups), 1)
            self.assertEqual(backups[0].read_text(), old)
            self.assertEqual(backups[0].stat().st_mode & 0o777, 0o600)

    def test_running_game_or_invalid_second_file_prevents_all_writes(self):
        with tempfile.TemporaryDirectory() as d:
            home = Path(d)
            p = home / "settings.json"
            p.write_text('{"width":640}')
            entry = {"name":"Test", "path":"settings.json", "format":"json", "settings":{"width":1920}}
            with patch.object(g, "game_entries", return_value=[entry]), patch.object(g, "running", return_value=True):
                with self.assertRaisesRegex(ValueError, "running"):
                    g.repair(home, "730", True)
            (home / "bad.json").write_text('{broken')
            bad = dict(entry, path="bad.json")
            with patch.object(g, "game_entries", return_value=[entry,bad]), patch.object(g, "running", return_value=False):
                with self.assertRaises(ValueError):
                    g.repair(home, "730", True)
            self.assertEqual(p.read_text(), '{"width":640}')

    def test_external_symlink_and_multiple_accounts_are_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            home = Path(d) / "home"
            home.mkdir()
            outside = Path(d) / "outside.json"
            outside.write_text('{"width":640}')
            (home / "settings.json").symlink_to(outside)
            entry = {"name":"Test", "path":"settings.json", "format":"json", "settings":{"width":1920}}
            with patch.object(g, "game_entries", return_value=[entry]), patch.object(g, "running", return_value=False):
                with self.assertRaisesRegex(ValueError, "outside|symlink"):
                    g.repair(home, "730", True)
            self.assertEqual(outside.read_text(), '{"width":640}')

    def test_steam_migration_preserves_private_data_and_custom_arguments(self):
        source = '"UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "730" { "LaunchOptions" "env CUSTOM=1 gamemoderun mangohud %command% -custom" "private" "DO_NOT_CHANGE" } } } } } }'
        policy = {"730":{"launch_options":g.WRAPPER + ' %command%'}}
        result = g.migrate_options(source, policy)
        self.assertIn('env CUSTOM=1 ' + g.quote(g.WRAPPER)[1:-1] + ' %command% -custom', result)
        self.assertIn('"private" "DO_NOT_CHANGE"', result)
        self.assertEqual(g.migrate_options(result, policy), result)

    def test_steam_migration_inserts_missing_option_and_rejects_unknown_chain(self):
        source = '"UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "730" { "name" "CS2" } } } } } }'
        policy = {"730":{"launch_options":g.WRAPPER + ' %command%'}}
        result = g.migrate_options(source, policy)
        self.assertIn('LaunchOptions', result)
        with self.assertRaisesRegex(ValueError, "unrecognized"):
            g.migrate_options(source.replace('"name" "CS2"', '"LaunchOptions" "custom-launcher %command%"'), policy)
        with self.assertRaises(ValueError):
            g.migrate_options(source[:-1], policy)

    def test_multiple_steam_accounts_are_not_modified(self):
        with tempfile.TemporaryDirectory() as d:
            home = Path(d)
            for account in ('1','2'):
                path = home / '.local/share/Steam/userdata' / account / 'config/localconfig.vdf'
                path.parent.mkdir(parents=True)
                path.write_text('private')
            with patch.object(g, 'running', return_value=False):
                with self.assertRaisesRegex(ValueError, 'one Steam account'):
                    g.install_options(home)
            self.assertTrue(all(p.read_text() == 'private' for p in home.rglob('localconfig.vdf')))

    def test_steam_installer_refuses_running_client(self):
        with tempfile.TemporaryDirectory() as d, patch.object(g, "running", return_value=True):
            with self.assertRaisesRegex(ValueError, "Steam"):
                g.install_options(Path(d))


if __name__ == "__main__":
    unittest.main()
