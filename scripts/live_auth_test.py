import contextlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import tempfile
import threading
import unittest
from unittest.mock import patch
import urllib.parse

from live_auth import teams_token, token_response
from live_ci import REQUIRED, child_environment, run

CONFIG = {'TEAMS_APP_ID': '00000000-0000-0000-0000-000000000001',
          'TEAMS_TENANT_ID': '00000000-0000-0000-0000-000000000002',
          'TEAMS_CLIENT_SECRET': 'synthetic private&secret=+%'}
TOKEN = {'access_token': 'synthetic-bearer', 'token_type': 'Bearer', 'expires_in': 3600}


@contextlib.contextmanager
def oauth_server(status=200, response=TOKEN):
    records = []
    class Handler(BaseHTTPRequestHandler):
        def do_POST(self):
            records.append((self.path, self.headers, self.rfile.read(int(self.headers['Content-Length']))))
            self.send_response(status)
            self.send_header('Content-Type', 'application/json')
            self.send_header('Location', '/must-not-follow')
            body = response if isinstance(response, bytes) else json.dumps(response).encode()
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        def do_GET(self):
            records.append((self.path, self.headers, b''))
            self.send_error(500)
        def log_message(self, *args):
            pass
    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f'http://127.0.0.1:{server.server_port}/token', records
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


class LiveAuth(unittest.TestCase):
    def test_actual_http_form_encodes_secret_and_requests_connector_scope(self):
        with oauth_server() as (local_url, records):
            endpoints = []
            def exchange(url, body):
                endpoints.append(url)
                return token_response(local_url, body)
            self.assertEqual(teams_token(CONFIG, exchange), 'synthetic-bearer')
            self.assertEqual(endpoints, [
                'https://login.microsoftonline.com/00000000-0000-0000-0000-000000000002/oauth2/v2.0/token'])
            self.assertEqual(len(records), 1)
            path, headers, body = records[0]
            self.assertEqual(path, '/token')
            self.assertEqual(headers['Content-Type'], 'application/x-www-form-urlencoded')
            self.assertEqual(urllib.parse.parse_qs(body.decode()), {
                'client_id': [CONFIG['TEAMS_APP_ID']], 'client_secret': [CONFIG['TEAMS_CLIENT_SECRET']],
                'grant_type': ['client_credentials'], 'scope': ['https://api.botframework.com/.default'],
            })

    def test_redirect_errors_and_bounded_invalid_responses_are_sanitized_without_retry(self):
        for status, response in ((302, b'private-response'), (307, b'private-response'),
                                 (401, b'private-response'), (500, b'private-response'),
                                 (200, b'{private-response'), (200, b'x' * 65537)):
            with self.subTest(status=status, size=len(response)), oauth_server(status, response) as (url, records):
                with self.assertRaises(ValueError) as error:
                    token_response(url, b'client_secret=synthetic-private')
                self.assertNotIn('private-response', str(error.exception))
                self.assertNotIn('synthetic-private', str(error.exception))
                self.assertEqual(len(records), 1)

    def test_identifiers_cannot_redirect_credential_submission(self):
        for key in ('TEAMS_APP_ID', 'TEAMS_TENANT_ID'):
            for value in ('', '../common', 'https://untrusted.invalid', 'common'):
                with self.assertRaises(ValueError):
                    teams_token(dict(CONFIG, **{key: value}), lambda *_: self.fail('must not send credentials'))

    def test_invalid_or_short_lived_tokens_fail_closed(self):
        for response in ([], {}, dict(TOKEN, token_type='Basic'), dict(TOKEN, expires_in=60),
                         dict(TOKEN, expires_in='3600'), dict(TOKEN, access_token='bad\r\nheader')):
            with self.assertRaises(ValueError):
                teams_token(CONFIG, lambda *_: response)

    def test_client_secret_is_not_forwarded_and_existing_token_remains_supported(self):
        base = {name: 'synthetic' for name in REQUIRED['teams']}
        for auth in ({'TEAMS_CLIENT_SECRET': 'synthetic-secret'}, {'TEAMS_ACCESS_TOKEN': 'synthetic-token'}):
            env = child_environment('teams', dict(base, **auth), dict(auth))
            self.assertNotIn('TEAMS_CLIENT_SECRET', env)
            self.assertEqual(env.get('TEAMS_ACCESS_TOKEN'), auth.get('TEAMS_ACCESS_TOKEN'))
        with self.assertRaisesRegex(ValueError, 'TEAMS_CLIENT_SECRET or TEAMS_ACCESS_TOKEN'):
            child_environment('teams', base, {})

    def test_runner_forwards_fresh_token_without_client_secret_to_actual_child(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / 'target/debug/channelkit-providers'
            binary.parent.mkdir(parents=True)
            binary.write_text('''#!/usr/bin/env python3
import os, pathlib, sys
assert sys.argv[1:] == ['--live', 'teams']
assert os.environ['TEAMS_ACCESS_TOKEN'] == 'synthetic-fresh'
assert 'TEAMS_CLIENT_SECRET' not in os.environ
assert 'CHANNELKIT_LIVE_CONFIG' not in os.environ
pathlib.Path('accepted').write_text('fresh token only')
''')
            binary.chmod(0o700)
            config = dict(CONFIG, TEAMS_SERVICE_URL='https://smba.trafficmanager.net/teams',
                          TEAMS_TEST_CONVERSATION='designated-test', TEAMS_ACCESS_TOKEN='synthetic-stale')
            with patch('live_ci.teams_token', return_value='synthetic-fresh'):
                self.assertEqual(run('teams', config, root, dict(os.environ, **CONFIG)), 0)
            self.assertEqual((root / 'accepted').read_text(), 'fresh token only')
            del config['TEAMS_TEST_CONVERSATION']
            with patch('live_ci.teams_token', side_effect=AssertionError('must preflight before OAuth')):
                with self.assertRaisesRegex(ValueError, 'TEAMS_TEST_CONVERSATION'):
                    run('teams', config, root)
