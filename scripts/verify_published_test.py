import hashlib
import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest
from verify_published import verify_archive


class PublishedArtifacts(unittest.TestCase):
    def test_real_archive_checks_revision_checksum_and_packaged_docs(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            crate = root / 'crates/channelkit'
            for name in ('README.md', 'LICENSE', 'docs/getting-started.md', 'docs/flow.svg',
                         'skills/channelkit/SKILL.md'):
                path = crate / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text('synthetic public document: ' + name)
            data = io.BytesIO()
            with tarfile.open(fileobj=data, mode='w:gz') as archive:
                for path in crate.rglob('*'):
                    if path.is_file():
                        archive.add(path, arcname='channelkit-0.1.0-alpha.1/' + str(path.relative_to(crate)))
                vcs = json.dumps({'git': {'sha1': 'a' * 40}}).encode()
                info = tarfile.TarInfo('channelkit-0.1.0-alpha.1/.cargo_vcs_info.json')
                info.size = len(vcs)
                archive.addfile(info, io.BytesIO(vcs))
            payload = data.getvalue()
            checksum = hashlib.sha256(payload).hexdigest()
            def verify(revision='a' * 40, digest=checksum):
                return verify_archive('channelkit', '0.1.0-alpha.1', revision, payload, digest, root)
            self.assertEqual(verify()['sha256'], checksum)
            with self.assertRaisesRegex(ValueError, 'checksum mismatch'):
                verify(digest='0' * 64)
            with self.assertRaisesRegex(ValueError, 'revision mismatch'):
                verify(revision='b' * 40)
            diagram = crate / 'docs/flow.svg'
            original = diagram.read_bytes()
            diagram.write_text('changed diagram')
            with self.assertRaisesRegex(ValueError, 'docs/flow.svg'):
                verify()
            diagram.write_bytes(original)
            (crate / 'skills/channelkit/SKILL.md').write_text('changed skill')
            with self.assertRaisesRegex(ValueError, 'documentation/skill mismatch'):
                verify()
