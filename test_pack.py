import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parent
BIN = 'GridMaker.exe' if os.name == 'nt' else 'GridMaker'


class PackTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.level = self.root / 'level.json'
        self.out = self.root / 'output'
        self.out.mkdir()
        self.put(BIN, b'native').chmod(0o755)
        self.put('MakerDesktop/starter.json', (ROOT / 'MakerDesktop/starter.json').read_bytes())
        self.map = {'w': 1, 'h': 1, 'cells': [{'t': 'coin'}]}

    def put(self, name, data):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return path

    def build(self, fail=False):
        self.level.write_text(json.dumps(self.map), encoding='utf8')
        self.assertTrue((ROOT / 'pack.py').is_file(), 'missing pack.py')
        shutil.copy(ROOT / 'pack.py', self.root)
        p = subprocess.run([sys.executable, self.root / 'pack.py', self.level, '-o', self.out],
                           cwd=self.out, capture_output=True, text=True)
        self.assertEqual(p.returncode == 0, not fail, p.stderr)
        if not fail:
            return Path(p.stdout.strip())

    def test_starter_no_overwrite(self):
        self.map = json.loads((self.root / 'MakerDesktop/starter.json').read_bytes())['maps'][0]
        self.map['title'] = '../../unsafe'
        first = self.build()
        self.assertEqual(first.parent, self.out)
        with zipfile.ZipFile(first) as z:
            self.assertCountEqual(z.namelist(), [BIN, 'Game.json'])
            self.assertEqual(z.read('Game.json'), self.level.read_bytes())
            self.assertTrue(z.getinfo(BIN).external_attr >> 16 & 0o111)
        first.write_bytes(b'keep')
        self.assertNotEqual(first, self.build())
        self.assertEqual(first.read_bytes(), b'keep')

    def test_alias_default_clip_first_sheet_and_no_cache(self):
        lib = {'tiles': [{'id': 'coin', 'art': 'A', 'clip': 'B'}],
               'sheets': [['A', 'art/a.png'], ['A', 'unused.png'], ['B', 'art/b.png'], ['C', 'art/c.png'], ['D', 'unused.png']],
               'bg': [['', '', 'mini.png', 'C']]}
        self.put('MakerDesktop/library.json', json.dumps(lib).encode())
        self.map['cells'][0]['bg'] = 'mini.png'
        for k in 'abc':
            self.put(f'art/{k}.png', b'original')
        with zipfile.ZipFile(self.build()) as z:
            self.assertCountEqual(z.namelist(), [BIN, 'Game.json', 'art/a.png', 'art/b.png', 'art/c.png'])
            self.assertEqual(z.read('art/c.png'), b'original')
        (self.root / 'art/c.png').unlink()
        self.build(True)

    def test_default_player(self):
        self.put("MakerDesktop/library.json", json.dumps({"sheets": [["EventStatePlayerOn", "player.png"]]}).encode())
        self.put("player.png", b"player")
        with zipfile.ZipFile(self.build()) as z:
            self.assertIn("player.png", z.namelist())

    def test_nested_audio_and_defaults(self):
        self.map.update(audio={'maps': {'0': 'm.ogg'}, 'cues': {'step': 's.wav'}, 'frames': {'A': [{'sound': 'f.flac'}]}}, others=[[{'pages': [{'choices': [{'sound': 'c.mp3'}]}]}]])
        self.put('MakerDesktop/sound-links.json', b'{"step":"unused.wav","win":"w.wav"}')
        names = ['Audio/' + n for n in ('m.ogg', 's.wav', 'f.flac', 'c.mp3', 'w.wav')]
        for n in names:
            self.put(n, b'audio')
        with zipfile.ZipFile(self.build()) as z:
            self.assertCountEqual(z.namelist(), [BIN, 'Game.json', *names])

    def test_bad_dependencies_leave_no_archive(self):
        for name in ('missing.wav', '../escape.wav', 'C:\\bad.wav', '/bad.wav', 'NUL.mp3', 'bad.txt'):
            self.map['sound'] = name
            self.build(True)
        self.map.pop('sound')
        self.map['cells'][0]['bg'] = '../escape.png'
        self.build(True)
        self.assertFalse(list(self.out.iterdir()))

    @unittest.skipIf(os.name == 'nt', 'symlink permissions')
    def test_link_escape(self):
        (self.root / 'Audio').symlink_to(self.out)
        self.put('output/private.wav', b'secret')
        self.map['sound'] = 'private.wav'
        self.build(True)
        self.assertFalse(list(self.out.glob('*.zip')))
