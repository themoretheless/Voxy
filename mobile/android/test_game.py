"""A game APK must identify one validated input and keep QA data out of normal builds."""
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
from xml.etree import ElementTree

from test_build import build


class PackagedGame(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.stage = Path(temp.name)
        self.input = self.stage / 'one.vpak'
        self.input.write_bytes(b'game')
        self.player = self.stage / 'host player'
        self.player.touch()
        self.tape = self.stage / 'one.json'
        self.tape.write_bytes(b'{}')

    def prepare(self, qa=False, replay=None, orientation=None, watch=None):
        with patch.object(subprocess, 'run', return_value=subprocess.CompletedProcess(
                [], 0, stdout='{"name":"Sky & River"}')) as run:
            result = build.prepare_game(self.stage, self.input, self.player, None, qa, replay, orientation, watch)
            command = run.call_args.args[0]
            self.assertIn('--headless', command)
            self.assertEqual(str(self.player.resolve()), str(command[0]))
            self.assertIn(str(self.stage/'game.vpak'), [str(a) for a in command])
            self.assertEqual('--replay' in command, replay is not None or bool(watch))
            return result

    def test_live_watch_ids_are_isolated_and_validated_by_the_host(self):
        for qa, replay in ((False, None), (True, self.tape)):
            with self.assertRaises(ValueError):
                self.prepare(qa, replay, watch=['a'])
        self.assertTrue(self.prepare(qa=True, watch=['a', 'b']).endswith('.qa'))
        doc = json.loads((self.stage/'watch.json').read_bytes())
        self.assertEqual(doc, dict(version=1, viewport=[960, 540], ticks=1, samples=[0], watch=['a','b']))
        self.assertFalse((self.stage/'replay.json').exists())

    def test_validated_copy_and_isolated_manifest(self):
        plain = self.prepare()
        self.input.write_bytes(b'changed')
        self.assertEqual((self.stage/'game.vpak').read_bytes(), b'game')
        android = '{http://schemas.android.com/apk/res/android}'
        def manifest():
            root = ElementTree.parse(self.stage / 'AndroidManifest.xml').getroot()
            self.assertIn(hashlib.sha256((self.stage/'game.vpak').read_bytes()).hexdigest()[:20],
                          root.attrib['package'])
            return root.find('application').attrib
        self.assertEqual(manifest()[android+'label'], 'Sky & River')
        self.assertNotIn(android+'debuggable', manifest())
        other = self.prepare()
        self.assertNotEqual(other, plain)
        live = self.prepare(qa=True)
        self.assertEqual(manifest()[android+'debuggable'], 'true')
        replay = self.prepare(qa=True, replay=self.tape)
        self.assertEqual((self.stage/'replay.json').read_bytes(), b'{}')
        self.assertEqual(len({plain, live, other, replay}), 4)

    def test_game_orientation_is_optional_and_independent_of_archive_identity(self):
        key = '{http://schemas.android.com/apk/res/android}screenOrientation'
        ordinary = self.prepare()
        for setting, expected in [(None, None), ('portrait', 'sensorPortrait'), ('landscape', 'sensorLandscape')]:
            self.assertEqual(ordinary, self.prepare(orientation=setting))
            activity = ElementTree.parse(self.stage / 'AndroidManifest.xml').find('application/activity')
            self.assertEqual(activity.get(key), expected)
        with self.assertRaises(ValueError):
            self.prepare(orientation='typo')

    def test_reject_configuration_and_input_budgets_before_build(self):
        with self.assertRaises(ValueError):
            self.prepare(replay=self.tape)
        self.tape.write_bytes(bytes(256*1024+1))
        with self.assertRaises(ValueError):
            self.prepare(qa=True, replay=self.tape)
        self.input.write_bytes(b'')
        with self.assertRaises(ValueError):
            self.prepare()
        self.input.write_bytes(b'x')
        with self.input.open('ab') as stream:
            stream.truncate(256*1024*1024+1)
        with self.assertRaises(ValueError):
            self.prepare()

    def test_rejects_bad_game_before_signing(self):
        with patch.object(subprocess, 'run', side_effect=subprocess.CalledProcessError(1, [])):
            with self.assertRaises(subprocess.CalledProcessError):
                build.prepare_game(self.stage, self.input, self.player, None, False, None)
        self.assertFalse((self.stage/'AndroidManifest.xml').exists())
