import base64
import contextlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import json
import os
from pathlib import Path
import tempfile
import threading
import unittest
from unittest.mock import patch
import urllib.parse
import urllib.request

from live_auth import mask_secret, read_json, x_token
from live_ci import child_environment, run

ROTATION_TOKEN = 'dp.st.synthetic-rotation-token'
CONFIG = {'X_CLIENT_ID': 'synthetic-client', 'X_CLIENT_SECRET': 'synthetic-private&secret',
          'X_USER_ID': '1', 'X_CONSUMER_SECRET': 'synthetic-consumer', 'X_TEST_DM_PEER': '2',
          'X_LIVE_SPENDING_APPROVED': 'true'}
OLD = {'X_ACCESS_TOKEN': 'synthetic-old-access', 'X_REFRESH_TOKEN': 'synthetic-old-refresh'}
NEW = {'access_token': 'synthetic-fresh', 'refresh_token': 'synthetic-next-refresh%2F',
       'token_type': 'bearer', 'expires_in': 7200, 'scope': 'dm.write tweet.read users.read'}


@contextlib.contextmanager
def rotation_server(save='ok', grant=NEW):
    records, state = [], {'pair': dict(OLD)}
    class Handler(BaseHTTPRequestHandler):
        def respond(self, code, body):
            encoded = json.dumps(body).encode()
            self.send_response(code)
            self.send_header('Content-Type', 'application/json')
            self.send_header('Content-Length', str(len(encoded)))
            self.end_headers()
            self.wfile.write(encoded)
        def do_GET(self):
            records.append((self.path, dict(self.headers), b''))
            self.respond(200, state['pair'])
        def do_POST(self):
            body = self.rfile.read(int(self.headers['Content-Length']))
            records.append((self.path, dict(self.headers), body))
            if self.path == '/2/oauth2/token':
                self.respond(200, grant)
            else:
                update = json.loads(body)
                if save != 'failed':
                    state['pair'].update(update['secrets'])
                self.respond(200 if save == 'ok' else 500, {'message': 'synthetic-private-response'})
        def log_message(self, *args):
            pass
    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    def exchange(request, label):
        path = urllib.parse.urlsplit(request.full_url)
        # Preserve wire method, form/JSON bytes and headers while using a real local socket.
        target = path.path + ('?' + path.query if path.query else '')
        local = urllib.request.Request(f'http://127.0.0.1:{server.server_port}{target}',
                                       data=request.data, headers=dict(request.header_items()),
                                       method=request.get_method())
        return read_json(local, label)
    try:
        yield exchange, records, state
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


class XLiveAuth(unittest.TestCase):
    def test_rotation_is_persisted_and_verified_before_returning_access_token(self):
        with rotation_server() as (exchange, records, state):
            self.assertEqual(x_token(CONFIG, ROTATION_TOKEN, exchange), 'synthetic-fresh')
            self.assertEqual(state['pair'], {'X_ACCESS_TOKEN': NEW['access_token'], 'X_REFRESH_TOKEN': NEW['refresh_token']})
            self.assertEqual(len(records), 4)
            refresh = records[1]
            self.assertEqual(refresh[0], '/2/oauth2/token')
            basic = refresh[1]['Authorization'].removeprefix('Basic ')
            self.assertEqual(base64.b64decode(basic).decode(), 'synthetic-client:synthetic-private&secret')
            self.assertEqual(urllib.parse.parse_qs(refresh[2].decode()), {
                'grant_type': ['refresh_token'], 'refresh_token': [OLD['X_REFRESH_TOKEN']],
            })
            update = json.loads(records[2][2])
            self.assertEqual(update, {'project': 'channelkit', 'config': 'xci', 'secrets': state['pair']})
            self.assertEqual(records[0][1]['Authorization'], 'Bearer ' + ROTATION_TOKEN)
            self.assertIn('project=channelkit&config=xci&format=json', records[0][0])

    def test_unknown_store_acceptance_is_read_back_without_repeating_refresh_or_write(self):
        for save in ('accepted_error', 'failed'):
            with self.subTest(save=save), rotation_server(save=save) as (exchange, records, state):
                if save == 'accepted_error':
                    self.assertEqual(x_token(CONFIG, ROTATION_TOKEN, exchange), NEW['access_token'])
                else:
                    with self.assertRaisesRegex(ValueError, 'persistence unconfirmed') as error:
                        x_token(CONFIG, ROTATION_TOKEN, exchange)
                    self.assertNotIn('synthetic-private-response', str(error.exception))
                    self.assertEqual(state['pair'], OLD)
                self.assertEqual(len(records), 4)

    def test_rotation_scopes_fail_after_preserving_new_pair_and_never_send(self):
        with rotation_server(grant=dict(NEW, scope='users.read')) as (exchange, records, state):
            with self.assertRaisesRegex(ValueError, 'lacks required DM scopes'):
                x_token(CONFIG, ROTATION_TOKEN, exchange)
            self.assertEqual(state['pair']['X_REFRESH_TOKEN'], NEW['refresh_token'])
            self.assertEqual(len(records), 4)

    def test_invalid_input_and_unapproved_spending_never_exchange_or_send(self):
        def forbidden(*_):
            self.fail('preflight must finish before private network requests')
        for credential in ('', 'dp.st.bad\r\nheader', 'personal-token'):
            with self.assertRaisesRegex(ValueError, 'DOPPLER_X_ROTATION_TOKEN'):
                x_token(CONFIG, credential, forbidden)
        for name in ('X_CLIENT_ID', 'X_CLIENT_SECRET'):
            with self.assertRaisesRegex(ValueError, name):
                x_token(dict(CONFIG, **{name: ''}), ROTATION_TOKEN, forbidden)
        with self.assertRaisesRegex(ValueError, 'paid live calls require'):
            child_environment('x', dict(CONFIG, X_LIVE_SPENDING_APPROVED='false'), {})

    def test_actual_child_receives_only_fresh_access_token_after_persistence(self):
        with tempfile.TemporaryDirectory() as directory, rotation_server() as (exchange, records, state):
            root = Path(directory)
            binary = root / 'target/debug/channelkit-providers'
            binary.parent.mkdir(parents=True)
            binary.write_text('''#!/usr/bin/env python3
import os, pathlib, sys
assert sys.argv[1:] == ['--live', 'x']
assert os.environ['X_ACCESS_TOKEN'] == 'synthetic-fresh'
for name in ['X_CLIENT_SECRET', 'X_REFRESH_TOKEN', 'DOPPLER_X_ROTATION_TOKEN', 'CHANNELKIT_LIVE_CONFIG']:
    assert name not in os.environ
pathlib.Path('accepted').write_text('fresh token only')
''')
            binary.chmod(0o700)
            def auth(config, rotation_token):
                return x_token(config, rotation_token, exchange)
            with patch('live_ci.x_token', side_effect=auth):
                status = run('x', CONFIG, root, dict(os.environ, DOPPLER_X_ROTATION_TOKEN=ROTATION_TOKEN))
            self.assertEqual(status, 0)
            self.assertEqual((root / 'accepted').read_text(), 'fresh token only')
            self.assertEqual(state['pair']['X_REFRESH_TOKEN'], NEW['refresh_token'])

    def test_new_runtime_secret_masking_escapes_workflow_command_data(self):
        output = io.StringIO()
        with patch.dict(os.environ, GITHUB_ACTIONS='true'), contextlib.redirect_stdout(output):
            mask_secret('synthetic%0Avalue\r\n')
        self.assertEqual(output.getvalue(), '::add-mask::synthetic%250Avalue%0D%0A\n')
