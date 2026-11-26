"""The explicit initial publication scope, shared by release checks and live CI."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LIBRARIES = {'channelkit'} | {
    f'channelkit-{name}' for name in
    ('slack', 'whatsapp', 'discord', 'teams', 'github', 'linear', 'x', 'web', 'agentmail')}


def load_scope(root=ROOT):
    scope = json.loads((root / 'release/scope.json').read_text())
    packages, deferred = scope.get('packages', []), scope.get('deferred', {})
    if (scope.get('channel') != 'alpha' or not isinstance(packages, list)
            or not packages or packages[0] != 'channelkit'
            or len(packages) != len(set(packages)) or not isinstance(deferred, dict)
            or set(packages) & set(deferred)
            or set(packages) | set(deferred) != LIBRARIES
            or any(not isinstance(reason, str) or not reason.strip() for reason in deferred.values())):
        raise ValueError('Invalid explicit alpha publication scope')
    return scope
