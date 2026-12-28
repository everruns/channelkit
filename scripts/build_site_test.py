"""Regression checks for files included in the public documentation artifact."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile


class SiteBuild(unittest.TestCase):
    def test_only_tracked_guides_enter_the_site_and_skill_zip(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            script = root / 'scripts/build_site.py'
            script.parent.mkdir()
            shutil.copyfile(Path(__file__).with_name('build_site.py'), script)
            skill = root / 'skills/channelkit'
            skill.mkdir(parents=True)
            (skill / 'SKILL.md').write_text('[Instructions](guide.md)')
            (skill / 'guide.md').write_text('Example')
            index = root / 'target/doc/channelkit/index.html'
            index.parent.mkdir(parents=True)
            index.touch()
            subprocess.run(['git', 'init', '-q'], cwd=root, check=True)
            subprocess.run(['git', 'add', 'skills'], cwd=root, check=True)
            (skill / 'private.md').write_text('Untracked notes')
            (skill / '.env').touch()

            subprocess.run([sys.executable, script], cwd=root, check=True)
            site = root / 'site/dist'
            self.assertFalse((site / 'skills/channelkit/private.md').exists())
            with zipfile.ZipFile(site / 'channelkit-skill.zip') as archive:
                self.assertCountEqual(archive.namelist(),
                                      ['channelkit/SKILL.md', 'channelkit/guide.md'])

            (skill / 'guide.md').unlink()
            result = subprocess.run([sys.executable, script], cwd=root,
                                    capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('missing site target guide.md', result.stderr)
