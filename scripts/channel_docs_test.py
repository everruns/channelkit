from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from channel_docs import sync


class ChannelDocs(unittest.TestCase):
    @patch('channel_docs.LIBRARIES', {'channelkit', 'channelkit-slack'})
    def test_index_render_and_read_only_drift_check(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            guide = root / 'crates/channelkit-slack/docs/slack.md'
            guide.parent.mkdir(parents=True)
            guide.write_text('# Slack\n\n```rust,no_run\nfn main() {}\n```\n')
            page = root / 'docs/slack.md'
            page.parent.mkdir()
            index = page.parent / 'README.md'
            index.write_text('# Channel guides\n')
            with self.assertRaisesRegex(SystemExit, 'Add slack.md'):
                sync(root=root)
            index.write_text('[Slack](slack.md)\n')
            sync(write=True, root=root)
            sync(root=root)
            self.assertIn('```rust\n', page.read_text())
            self.assertIn('rust,no_run', guide.read_text())
            page.write_text('manual edit')
            with self.assertRaisesRegex(SystemExit, 'Outdated pages'):
                sync(root=root)
            self.assertEqual(page.read_text(), 'manual edit')
