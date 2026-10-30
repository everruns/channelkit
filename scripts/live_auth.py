"""Maintainer CI authentication; no credential storage in published libraries."""
import json
import re
import urllib.error
import urllib.parse
import urllib.request
import uuid


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, request, response, code, message, headers, new_url):
        return None


def token_response(url, body):
    request = urllib.request.Request(url, data=body, headers={
        'Content-Type': 'application/x-www-form-urlencoded', 'Accept': 'application/json',
    }, method='POST')
    try:
        opener = urllib.request.build_opener(NoRedirect)
        with opener.open(request, timeout=15) as response:
            encoded = response.read(65537)
            if len(encoded) > 65536:
                raise ValueError('teams: OAuth response exceeds limit')
            return json.loads(encoded)
    except urllib.error.HTTPError as error:
        error.close()
        raise ValueError('teams: OAuth token acquisition failed; no send attempted') from None
    except (urllib.error.URLError, OSError, UnicodeError, json.JSONDecodeError):
        # OAuth errors can contain credential-bearing request/response material.
        raise ValueError('teams: OAuth token acquisition failed; no send attempted') from None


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
    if not isinstance(response, dict):
        raise ValueError('teams: invalid OAuth response')
    token, kind, expiry = (response.get(key) for key in ('access_token', 'token_type', 'expires_in'))
    if (not isinstance(token, str) or not re.fullmatch(r'[A-Za-z0-9._~+/-]+=*', token)
            or not isinstance(kind, str) or kind.lower() != 'bearer'
            or type(expiry) is not int or expiry < 360):
        raise ValueError('teams: invalid OAuth token or insufficient lifetime')
    return token
