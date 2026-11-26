import os
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import contextlib
import io

from live_ci import PROVIDERS, REQUIRED, affected, changed_paths, child_environment, main, requested, run, select


class LiveCI(unittest.TestCase):
    def test_provider_changes_are_isolated_and_shared_code_selects_all(self):
        for provider in PROVIDERS:
            self.assertEqual(affected([f'crates/channelkit-{provider}/src/lib.rs']), [provider])
        for path in ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml',
                     'crates/channelkit/src/lib.rs', 'crates/channelkit-test-support/src/lib.rs'):
            self.assertEqual(affected([path]), list(PROVIDERS))

    def test_shared_examples_and_nonruntime_changes(self):
        for path in ('examples/echo/src/main.rs', 'bindings/core/src/lib.rs', 'bindings/node/index.cjs', 'bindings/python/channelkit/__init__.py'):
            self.assertEqual(affected([path]), ['slack', 'whatsapp'])
        self.assertEqual(affected(['examples/providers/Cargo.toml']), list(PROVIDERS[2:]))
        self.assertEqual(affected(['README.md', 'docs/live-testing.md', '.github/workflows/live.yml',
                                   'scripts/live_ci.py', 'crates/channelkit-web/src/lib.rs']), [])
        self.assertEqual(affected(['crates/channelkit-slack/a', 'crates/channelkit-slack/b',
                                   'crates/channelkit-discord/deleted.rs']), ['slack', 'discord'])

    def test_only_explicit_supported_manual_choices_and_trusted_events(self):
        self.assertEqual(requested('all'), list(PROVIDERS))
        self.assertEqual(requested('discord, slack,slack'), ['slack', 'discord'])
        self.assertEqual(select('workflow_dispatch', {'inputs': {'providers': 'linear'}}), ['linear'])
        for value in ('', 'web', 'unknown', 'slack,', '$(command)', '../slack'):
            with self.assertRaises(ValueError):
                requested(value)
        with self.assertRaises(ValueError):
            select('pull_request', {})
        self.assertEqual(select('workflow_dispatch', {'inputs': {'providers': 'teams,x', 'auth_only': 'true'}}), ['teams', 'x'])
        with self.assertRaisesRegex(ValueError, 'authentication-only checks'):
            select('workflow_dispatch', {'inputs': {'providers': 'all', 'auth_only': True}})

    def test_push_scope_reports_deferrals_without_weakening_manual_checks(self):
        with patch('live_ci.changed_paths', return_value=['Cargo.toml']):
            self.assertEqual(select('push', {'before': 'a' * 40, 'after': 'b' * 40}),
                             ['slack', 'whatsapp', 'discord', 'github', 'linear', 'agentmail'])
        with patch('live_ci.changed_paths', return_value=['crates/channelkit-teams/src/lib.rs']):
            self.assertEqual(select('push', {'before': 'a' * 40, 'after': 'b' * 40}), [])
        self.assertEqual(select('workflow_dispatch', {'inputs': {'providers': 'teams,x'}}), ['teams', 'x'])
        for provider in ('teams', 'x'):
            with self.assertRaises(ValueError):
                child_environment(provider, {}, {})

    def test_git_boundaries_handle_deletions_and_unusual_names(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            def git(*args):
                return subprocess.check_output(['git', *args], cwd=root, stderr=subprocess.DEVNULL).decode().strip()
            git('init')
            file = root / 'crates/channelkit-slack/line\nbreak.rs'
            file.parent.mkdir(parents=True)
            file.write_text('before')
            git('add', 'crates')
            before = git('write-tree')
            base = git('-c', 'user.name=Mykhailo Chalyi', '-c', 'user.email=mike@chaliy.name',
                       'commit-tree', before, '-m', 'test: base')
            git('update-ref', 'refs/remotes/origin/main', base)
            file.unlink()
            git('add', 'crates')
            after = git('write-tree')
            head = git('-c', 'user.name=Mykhailo Chalyi', '-c', 'user.email=mike@chaliy.name',
                       'commit-tree', after, '-p', base, '-m', 'test: delete provider fixture')
            self.assertEqual(changed_paths(before, after, root), ['crates/channelkit-slack/line\nbreak.rs'])
            self.assertEqual(changed_paths('0' * 40, head, root), ['crates/channelkit-slack/line\nbreak.rs'])
            self.assertEqual(select('push', {'before': before, 'after': after}, root), ['slack'])
            self.assertEqual(changed_paths(before, '0' * 40, root), [])
            with self.assertRaises(ValueError):
                changed_paths('--output=bad', after, root)

    def test_missing_configuration_fails_with_names_without_values(self):
        for provider in PROVIDERS:
            config = {name: 'synthetic-private-value' for name in REQUIRED[provider]}
            del config[REQUIRED[provider][-1]]
            with self.assertRaises(ValueError) as error:
                child_environment(provider, config, {})
            self.assertIn(REQUIRED[provider][-1], str(error.exception))
            self.assertNotIn('synthetic-private-value', str(error.exception))

    def test_only_selected_credentials_reach_the_binary(self):
        config = {name: 'synthetic' for names in REQUIRED.values() for name in names}
        config['X_REFRESH_TOKEN'] = 'synthetic'
        inherited = dict(config, DOPPLER_TOKEN='synthetic', CHANNELKIT_LIVE_CONFIG='synthetic', PATH='/bin')
        env = child_environment('slack', config, inherited)
        self.assertEqual(set(env), set(REQUIRED['slack']) | {'PATH', 'CHANNELKIT_LIVE_PROVIDER'})
        self.assertEqual(env['CHANNELKIT_LIVE_PROVIDER'], 'slack')

    def test_real_child_exit_status_and_missing_config_never_retry(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / 'target/debug/channelkit-providers'
            binary.parent.mkdir(parents=True)
            binary.write_text('''#!/usr/bin/env python3
import os, pathlib, sys
assert sys.argv[1:] == ['--live', 'discord']
assert os.environ['DISCORD_BOT_TOKEN'] == 'synthetic'
assert os.environ['CHANNELKIT_LIVE_PROVIDER'] == 'discord'
assert 'DOPPLER_TOKEN' not in os.environ
assert 'CHANNELKIT_LIVE_CONFIG' not in os.environ
with pathlib.Path('attempts').open('a') as output:
    output.write('attempt\\n')
sys.exit(7)
''')
            binary.chmod(0o700)
            config = {name: 'synthetic' for name in REQUIRED['discord']}
            self.assertEqual(run('discord', config, root, dict(os.environ, DOPPLER_TOKEN='synthetic')), 7)
            with self.assertRaises(ValueError):
                run('discord', {}, root)
            self.assertEqual((root / 'attempts').read_text(), 'attempt\n')

    def test_agentmail_runner_is_scoped_and_never_retries(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / 'target/debug/channelkit-agentmail-live'
            binary.parent.mkdir(parents=True)
            binary.write_text("""#!/usr/bin/env python3
import os, pathlib, sys
assert sys.argv[1:] == ['--ignored', '--nocapture']
assert os.environ['AGENTMAIL_TEST_INBOX'] == 'everruns-testing@agentmail.to'
assert os.environ['AGENTMAIL_API_KEY'] == 'synthetic'
assert not any(key in os.environ for key in ('SLACK_BOT_TOKEN', 'DOPPLER_TOKEN', 'CHANNELKIT_LIVE_CONFIG'))
with pathlib.Path('attempts').open('a') as output:
    output.write('attempt\\n')
sys.exit(7)
""")
            binary.chmod(0o700)
            config = dict(AGENTMAIL_API_KEY='synthetic', AGENTMAIL_TEST_INBOX='everruns-testing@agentmail.to', SLACK_BOT_TOKEN='synthetic')
            self.assertEqual(run('agentmail', config, root, dict(os.environ, DOPPLER_TOKEN='synthetic')), 7)
            for inbox in ('someone@agentmail.to', 'everruns-testing+alias@agentmail.to'):
                with self.assertRaisesRegex(ValueError, 'designated testing inbox'):
                    run('agentmail', dict(config, AGENTMAIL_TEST_INBOX=inbox), root)
            self.assertEqual((root / 'attempts').read_text(), 'attempt\n')

    def test_entrypoint_outputs_matrix_and_sanitizes_invalid_configuration(self):
        script = Path(__file__).with_name('live_ci.py').resolve()
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            event, output, summary = (root / name for name in ('event.json', 'output', 'summary'))
            event.write_text(json.dumps({'inputs': {'providers': 'discord,slack'}}))
            env = dict(os.environ, GITHUB_EVENT_PATH=str(event), GITHUB_EVENT_NAME='workflow_dispatch',
                       GITHUB_OUTPUT=str(output), GITHUB_STEP_SUMMARY=str(summary))
            result = subprocess.run(['python3', str(script), 'select'], env=env, capture_output=True)
            self.assertEqual(result.returncode, 0)
            self.assertEqual(json.loads(output.read_text().split('=', 1)[1]), ['slack', 'discord'])
            self.assertIn('slack, discord', summary.read_text())
            env['CHANNELKIT_LIVE_CONFIG'] = '{synthetic-private-value'
            result = subprocess.run(['python3', str(script), 'run', '--provider', 'slack'],
                                    env=env, capture_output=True)
            self.assertEqual(result.returncode, 1)
            self.assertNotIn(b'synthetic-private-value', result.stderr + result.stdout)
            self.assertNotIn('synthetic-private-value', summary.read_text())
            self.assertIn('Live gate FAIL', summary.read_text())

    def test_authentication_only_entrypoint_never_launches_messaging(self):
        for provider, helper in (('teams', 'teams_token'), ('x', 'x_token')):
            output = io.StringIO()
            with patch('sys.argv', ['live_ci.py', 'auth', '--provider', provider]), \
                    patch.dict(os.environ, CHANNELKIT_LIVE_CONFIG='{}', GITHUB_ACTIONS='false', GITHUB_STEP_SUMMARY=''), \
                    patch('live_ci.' + helper, return_value='synthetic-runtime-token'), \
                    patch('live_ci.run', side_effect=AssertionError('must never send')), \
                    contextlib.redirect_stdout(output):
                self.assertEqual(main(), 0)
            self.assertIn('authentication-only PASS', output.getvalue())
            self.assertNotIn('synthetic-runtime-token', output.getvalue())
