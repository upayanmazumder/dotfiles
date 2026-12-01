"""Verify update recovery without compiling or changing the real desktop."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parents[1] / 'scripts/desktop/glass_update.py'
spec = importlib.util.spec_from_file_location('glass_update', SCRIPT)
g = importlib.util.module_from_spec(spec)
spec.loader.exec_module(g)


@patch.dict('os.environ', {}, clear=True)
class GlassUpdateTests(unittest.TestCase):
    def fixture(self, home):
        plugin = home / '.local/lib/nothing-liquid/hyprglass.so'
        plugin.parent.mkdir(parents=True)
        plugin.write_bytes(b'known-good')
        source = home / '.local/share/nothing-liquid/source/hyprglass'
        source.mkdir(parents=True)
        return plugin, source
    def test_package_transaction_defers_build_before_reading_headers(self):
        with tempfile.TemporaryDirectory() as d:
            lock = Path(d) / 'db.lck'
            lock.touch()
            with patch.object(g, 'PACKAGE_LOCK', lock), patch.object(g, 'output') as output:
                with self.assertRaisesRegex(RuntimeError, 'package transaction'):
                    g.fingerprint(Path(d))
            output.assert_not_called()


    def test_unchanged_fingerprint_never_rebuilds(self):
        with tempfile.TemporaryDirectory() as d:
            home = Path(d)
            plugin, source = self.fixture(home)
            state = home / '.local/state/nothing-liquid-update'
            state.mkdir(parents=True)
            (state/'build.json').write_text(json.dumps({'fingerprint':'same'}))
            with patch.object(g, 'fingerprint', return_value='same'), patch.object(g, 'dependencies_ready', return_value=True), patch.object(g, 'build') as build:
                g.update(home)
            build.assert_not_called()
            self.assertEqual(plugin.read_bytes(), b'known-good')

    def test_changed_abi_rebuilds_and_keeps_private_previous_binary(self):
        with tempfile.TemporaryDirectory() as d:
            home = Path(d)
            plugin, source = self.fixture(home)
            def build(src, output):
                output.write_bytes(b'new-build')
            with patch.object(g, 'fingerprint', return_value='new-abi'), patch.object(g, 'dependencies_ready', return_value=True), patch.object(g, 'build', side_effect=build), patch.object(g, 'activate'):
                g.update(home)
            self.assertEqual(plugin.read_bytes(), b'new-build')
            copies = list((home/'.local/state/nothing-liquid-update').glob('backup-*/hyprglass.so'))
            self.assertEqual(len(copies), 1)
            self.assertEqual(copies[0].read_bytes(), b'known-good')
            self.assertEqual(copies[0].stat().st_mode & 0o777, 0o600)

    def test_failed_build_or_missing_dependency_preserves_installed_plugin(self):
        for failure in ('compile', 'dependency', 'concurrent-update'):
            with self.subTest(failure=failure), tempfile.TemporaryDirectory() as d:
                home = Path(d)
                plugin, source = self.fixture(home)
                def build(src, output):
                    if failure == 'compile':
                        raise RuntimeError('compiler failed')
                    output.write_bytes(b'bad-new-build')
                hashes = ['old', 'changed'] if failure == 'concurrent-update' else ['new','new']
                with patch.object(g, 'fingerprint', side_effect=hashes), patch.object(g, 'build', side_effect=build), patch.object(g, 'dependencies_ready', return_value=failure != 'dependency'):
                    with self.assertRaises(RuntimeError):
                        g.update(home)
                self.assertEqual(plugin.read_bytes(), b'known-good')
                self.assertFalse((home/'.local/state/nothing-liquid-update/build.json').exists())

    @patch.dict('os.environ', {'HYPRLAND_INSTANCE_SIGNATURE':'test'})
    def test_running_old_compositor_is_not_reloaded(self):
        version = {'abiHash':'old_abi'}
        with patch.object(g, 'output', side_effect=[json.dumps(version), 'Version ABI string: new_abi']), patch.object(g.subprocess, 'run') as run:
            self.assertFalse(g.activate())
        run.assert_not_called()

    @patch.dict('os.environ', {'HYPRLAND_INSTANCE_SIGNATURE':'test'})
    def test_matching_compositor_reloads_and_checks_plugin_health(self):
        version = {'abiHash':'same_abi'}
        health = {'active':True,'versionCheck':'match','shaders':'ready'}
        with patch.object(g, 'output', side_effect=[json.dumps(version), 'Version ABI string: same_abi', '{}', '', json.dumps(health)]), patch.object(g.subprocess, 'run') as run:
            self.assertTrue(g.activate())
        run.assert_called_once_with(['hyprctl','reload'], check=True)

    @patch.dict('os.environ', {'HYPRLAND_INSTANCE_SIGNATURE':'test'})
    def test_rejected_plugin_never_reports_success(self):
        version = {'abiHash':'same_abi'}
        with patch.object(g, 'output', side_effect=[json.dumps(version),'Version ABI string: same_abi','{}','',json.dumps({'active':False})]), patch.object(g.subprocess, 'run'):
            with self.assertRaises(RuntimeError):
                g.activate()

    @patch.dict('os.environ', {'HYPRLAND_INSTANCE_SIGNATURE':'test'})
    def test_healthy_running_plugin_is_never_unloaded(self):
        health = {'active':True,'versionCheck':'match','shaders':'ready'}
        with patch.object(g, 'output', side_effect=[json.dumps({'abiHash':'same'}), 'Version ABI string: same', json.dumps(health)]), patch.object(g.subprocess, 'run') as run:
            self.assertTrue(g.activate())
        run.assert_not_called()


if __name__ == '__main__':
    unittest.main()
