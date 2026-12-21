"""Run after cargo build --locked --bins (add --features eframe/x11 on Linux)."""
import json
import os
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parent / 'MakerDesktop'
BIN = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target')) / 'debug' / ('gridscene.exe' if os.name == 'nt' else 'gridscene')


class EndingTests(unittest.TestCase):
    def test_both_endings(self):
        for route, expected in [('R,1,R,R,1,R', 'together'), ('R,2,R,R,SAVE,1,LOAD,1,R', 'alone')]:
            with self.subTest(route=route):
                result = json.loads(subprocess.check_output([BIN.resolve(), 'play', 'example.json', route], cwd=ROOT, timeout=30))
                self.assertTrue(result['ok'])
                self.assertTrue(result['won'])
                self.assertEqual(result['ending_id'], expected)


if __name__ == '__main__':
    unittest.main()
