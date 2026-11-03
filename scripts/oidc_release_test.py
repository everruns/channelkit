import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from oidc_release import main, prepare, publish, require_live_jobs, successful_main_run, tag_version


class OIDCRelease(unittest.TestCase):
    def test_only_explicit_alpha_tags_can_reach_source_lookup(self):
        self.assertEqual(tag_version('v0.1.0-alpha.1'), '0.1.0-alpha.1')
        for value in ('v0.1.0', 'main', 'v0.1.0-alpha.0', 'v0.1.0-alpha.1;command', '--help', ''):
            with self.assertRaises(ValueError):
                tag_version(value)
        with patch.dict(os.environ, GITHUB_REF='refs/heads/codex/untrusted', GITHUB_REPOSITORY='everruns/channelkit'), \
                patch('oidc_release.git', side_effect=AssertionError('no source lookup')):
            with self.assertRaisesRegex(ValueError, 'main'):
                prepare(Path('.'), 'v0.1.0-alpha.1')

    def test_branch_pass_old_pass_and_incomplete_run_never_substitute_for_main(self):
        good = dict(headSha='a'*40, headBranch='main', event='push', status='completed',
                    conclusion='success', databaseId=123)
        self.assertEqual(successful_main_run([good], 'a'*40), 123)
        for bad in (dict(good, headBranch='codex/release'), dict(good, event='workflow_dispatch'),
                    dict(good, status='in_progress'), dict(good, conclusion='failure')):
            runs = [bad, good] if bad['headBranch'] == 'main' and bad['event'] == 'push' else [bad]
            with self.assertRaises(ValueError):
                successful_main_run(runs, 'a'*40)
        with self.assertRaises(ValueError):
            successful_main_run([good], 'b'*40)

    def test_authentication_only_and_empty_selection_are_not_live_proof(self):
        packages = ['channelkit', 'channelkit-slack', 'channelkit-web']
        with self.assertRaises(ValueError):
            require_live_jobs([dict(name='auth (slack)', status='completed', conclusion='success')], packages)
        require_live_jobs([dict(name='live (slack)', status='completed', conclusion='success')], packages)
        with self.assertRaises(ValueError):
            require_live_jobs([], packages)

    def test_bad_revision_dirty_source_or_missing_oidc_never_upload(self):
        with patch('oidc_release.subprocess.run', side_effect=AssertionError('no upload')):
            with self.assertRaises(ValueError):
                publish(Path('.'), '--bad-revision')
            with patch('oidc_release.git', side_effect=['a'*40, 'modified file']):
                with self.assertRaisesRegex(ValueError, 'clean'):
                    publish(Path('.'), 'a'*40)
            with patch('oidc_release.git', side_effect=['a'*40, '']), patch.dict(os.environ, CARGO_REGISTRY_TOKEN=''):
                with self.assertRaisesRegex(ValueError, 'OIDC'):
                    publish(Path('.'), 'a'*40)

    def test_workflow_authentication_only_has_no_publish_step_or_saved_token_fallback(self):
        workflow = (Path(__file__).resolve().parents[1] / '.github/workflows/publish.yml').read_text()
        self.assertNotIn('secrets.', workflow)
        self.assertIn("if: ${{ !inputs.auth_only }}\n        env:", workflow)
        self.assertIn('persist-credentials: false', workflow)
        self.assertIn('environment: channelkit-publish', workflow)
        self.assertIn('default: true', workflow)
        self.assertIn('id-token: write', workflow)
