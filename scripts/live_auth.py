"""Maintainer CI authentication; no credential storage in published libraries."""
import base64
import json
import os
import re
import urllib.error
import urllib.parse
import urllib.request
import uuid


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, request, response, code, message, headers, new_url):
        return None


def read_json(request, label):
    try:
        opener = urllib.request.build_opener(NoRedirect)
        with opener.open(request, timeout=15) as response:
            encoded = response.read(65537)
            if len(encoded) > 65536:
                raise ValueError(f'{label}: response exceeds limit')
            return json.loads(encoded)
    except urllib.error.HTTPError as error:
        error.close()
        raise ValueError(f'{label}: secure request failed; no send attempted') from None
    except (urllib.error.URLError, OSError, UnicodeError, json.JSONDecodeError):
        # OAuth errors can contain credential-bearing request/response material.
        raise ValueError(f'{label}: secure request failed; no send attempted') from None


def token_response(url, body):
    return read_json(urllib.request.Request(url, data=body, headers={
        'Content-Type': 'application/x-www-form-urlencoded', 'Accept': 'application/json',
    }, method='POST'), 'teams OAuth')


def mask_secret(value):
    if os.environ.get('GITHUB_ACTIONS') == 'true':
        escaped = value.replace('%', '%25').replace('\r', '%0D').replace('\n', '%0A')
        print(f'::add-mask::{escaped}', flush=True)


def access_token(response, provider):
    if not isinstance(response, dict):
        raise ValueError(f'{provider}: invalid OAuth response')
    token, kind, expiry = (response.get(key) for key in ('access_token', 'token_type', 'expires_in'))
    if (not isinstance(token, str) or not re.fullmatch(r'[A-Za-z0-9._~+/-]+=*', token)
            or not isinstance(kind, str) or kind.lower() != 'bearer'
            or type(expiry) is not int or expiry < 360):
        raise ValueError(f'{provider}: invalid OAuth token or insufficient lifetime')
    return token


def teams_token(config, exchange=token_response):
    identifiers = {}
    for name in ('TEAMS_APP_ID', 'TEAMS_TENANT_ID'):
        try:
            value = config[name]
            identifier = str(uuid.UUID(value))
            if identifier != value.lower():
                raise ValueError()
            identifiers[name] = identifier
        except (ValueError, KeyError, TypeError, AttributeError):
            raise ValueError(f'teams: invalid {name}; expected a UUID') from None
    secret = config.get('TEAMS_CLIENT_SECRET')
    if not isinstance(secret, str) or not secret.strip():
        raise ValueError('teams: missing TEAMS_CLIENT_SECRET')
    url = f'https://login.microsoftonline.com/{identifiers["TEAMS_TENANT_ID"]}/oauth2/v2.0/token'
    body = urllib.parse.urlencode({
        'grant_type': 'client_credentials',
        'client_id': identifiers['TEAMS_APP_ID'],
        'client_secret': secret,
        'scope': 'https://api.botframework.com/.default',
    }).encode()
    response = exchange(url, body)
    return access_token(response, 'teams')


X_STORE = 'https://api.doppler.com/v3/configs/config/secrets'
X_DOWNLOAD = X_STORE + '/download?project=channelkit&config=xci&format=json'


def x_token(config, rotation_token, exchange=read_json):
    for name in ('X_CLIENT_ID', 'X_CLIENT_SECRET'):
        if not isinstance(config.get(name), str) or not config[name].strip():
            raise ValueError(f'x: missing {name}')
    if not isinstance(rotation_token, str) or not re.fullmatch(r'dp\.st\.[A-Za-z0-9._-]+', rotation_token):
        raise ValueError('x: missing or invalid DOPPLER_X_ROTATION_TOKEN')
    store_headers = {'Authorization': f'Bearer {rotation_token}', 'Accept': 'application/json'}
    read_store = urllib.request.Request(X_DOWNLOAD, headers=store_headers)
    current = exchange(read_store, 'x token store')
    if not isinstance(current, dict) or not isinstance(current.get('X_REFRESH_TOKEN'), str) or not current['X_REFRESH_TOKEN'].strip():
        raise ValueError('x: missing X_REFRESH_TOKEN in channelkit/xci')
    basic = base64.b64encode(f'{config["X_CLIENT_ID"]}:{config["X_CLIENT_SECRET"]}'.encode()).decode()
    refresh = urllib.request.Request('https://api.x.com/2/oauth2/token', data=urllib.parse.urlencode({
        'grant_type': 'refresh_token', 'refresh_token': current['X_REFRESH_TOKEN'],
    }).encode(), headers={'Authorization': f'Basic {basic}',
                         'Content-Type': 'application/x-www-form-urlencoded', 'Accept': 'application/json'}, method='POST')
    response = exchange(refresh, 'x OAuth refresh (status may require reconnect)')
    try:
        token = access_token(response, 'x')
    except ValueError:
        raise ValueError('x: refreshed grant invalid; rotation may have occurred; reconnect before retrying') from None
    replacement = response.get('refresh_token')
    if not isinstance(replacement, str) or not re.fullmatch(r'[\x21-\x7e]{16,8192}', replacement):
        raise ValueError('x: invalid replacement refresh token; reconnect before retrying')
    mask_secret(token)
    mask_secret(replacement)
    pair = {'X_ACCESS_TOKEN': token, 'X_REFRESH_TOKEN': replacement}
    save = urllib.request.Request(X_STORE, data=json.dumps({
        'project': 'channelkit', 'config': 'xci', 'secrets': pair,
    }).encode(), headers=dict(store_headers, **{'Content-Type': 'application/json'}), method='POST')
    try:
        exchange(save, 'x token persistence')
    except ValueError:
        # A lost response can still mean the write landed. Read back, never re-refresh.
        pass
    saved = exchange(read_store, 'x token persistence readback; reconnect if unconfirmed')
    if not isinstance(saved, dict) or any(saved.get(name) != value for name, value in pair.items()):
        raise ValueError('x: rotated token persistence unconfirmed; no send attempted; reconnect before retrying')
    if not isinstance(response.get('scope'), str) or not {'dm.write', 'tweet.read', 'users.read'} <= set(response['scope'].split()):
        raise ValueError('x: refreshed grant lacks required DM scopes; no send attempted')
    return token
