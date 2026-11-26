"""Select trusted changed providers and run bounded, isolated live tests in CI."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from live_auth import mask_secret, teams_token, x_token
from release_scope import load_scope

ROOT = Path(__file__).resolve().parent.parent
REQUIRED = {
    'slack': ('SLACK_TEAM_ID', 'SLACK_BOT_TOKEN', 'SLACK_SIGNING_SECRET', 'SLACK_TEST_CHANNEL'),
    'whatsapp': ('WHATSAPP_PHONE_NUMBER_ID', 'WHATSAPP_ACCESS_TOKEN', 'WHATSAPP_APP_SECRET',
                 'WHATSAPP_VERIFY_TOKEN', 'WHATSAPP_TEST_RECIPIENT', 'WHATSAPP_TEST_TEMPLATE',
                 'WHATSAPP_TEMPLATE_LANGUAGE'),
    'discord': ('DISCORD_APPLICATION_ID', 'DISCORD_GUILD_ID', 'DISCORD_BOT_USER_ID',
                'DISCORD_BOT_TOKEN', 'DISCORD_PUBLIC_KEY', 'DISCORD_TEST_CHANNEL'),
    'teams': ('TEAMS_APP_ID', 'TEAMS_TENANT_ID',
              'TEAMS_SERVICE_URL', 'TEAMS_TEST_CONVERSATION'),
    'github': ('GITHUB_REPOSITORY', 'GITHUB_TOKEN', 'GITHUB_WEBHOOK_SECRET',
               'GITHUB_BOT_USERNAME', 'GITHUB_TEST_ISSUE'),
    'linear': ('LINEAR_ORGANIZATION_ID', 'LINEAR_APP_USER_ID', 'LINEAR_ACCESS_TOKEN',
               'LINEAR_WEBHOOK_SECRET', 'LINEAR_TEST_ISSUE'),
    'x': ('X_USER_ID', 'X_CONSUMER_SECRET', 'X_TEST_DM_PEER', 'X_LIVE_SPENDING_APPROVED'),
    'agentmail': ('AGENTMAIL_API_KEY', 'AGENTMAIL_TEST_INBOX'),
}
PROVIDERS = tuple(REQUIRED)
ECHO = ('slack', 'whatsapp')


def affected(paths):
    selected = set()
    for path in paths:
        if path in ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml') or path.startswith(
                ('crates/channelkit/', 'crates/channelkit-test-support/')):
            selected.update(PROVIDERS)
        for provider in PROVIDERS:
            if path.startswith(f'crates/channelkit-{provider}/'):
                selected.add(provider)
        if path.startswith(('examples/echo/', 'bindings/')):
            selected.update(ECHO)
        if path.startswith('examples/providers/'):
            selected.update(set(PROVIDERS) - set(ECHO))
    return [provider for provider in PROVIDERS if provider in selected]


def requested(value):
    if value == 'all':
        return list(PROVIDERS)
    names = [name.strip() for name in value.split(',')]
    if not names or any(name not in PROVIDERS for name in names):
        raise ValueError('providers must be all or a comma-separated supported provider list')
    return [provider for provider in PROVIDERS if provider in names]


def changed_paths(before, after, root=ROOT):
    if not all(re.fullmatch(r'[0-9a-f]{40}', sha) for sha in (before, after)):
        raise ValueError('invalid push revision')
    if after == '0' * 40:
        return []
    if before == '0' * 40:
        before = subprocess.check_output(
            ['git', 'merge-base', after, 'origin/main'], cwd=root, text=True).strip()
    output = subprocess.check_output(
        ['git', 'diff', '--name-only', '-z', '--no-renames', before, after], cwd=root)
    return [path.decode('utf-8', errors='surrogateescape') for path in output.split(b'\0') if path]


def select(event_name, event, root=ROOT):
    if event_name == 'workflow_dispatch':
        providers = requested(event['inputs']['providers'])
        if event['inputs'].get('auth_only') in (True, 'true') and any(provider not in ('teams', 'x') for provider in providers):
            raise ValueError('authentication-only checks support only teams,x; select them explicitly')
        return providers
    if event_name == 'push':
        packages = load_scope()['packages']
        return [provider for provider in affected(changed_paths(event['before'], event['after'], root))
                if f'channelkit-{provider}' in packages]
    raise ValueError('live tests only accept trusted push or manual dispatch events')


def child_environment(provider, config, inherited):
    missing = [name for name in REQUIRED[provider]
               if not isinstance(config.get(name), str) or not config[name].strip()]
    if missing:
        raise ValueError(f'{provider}: missing configuration: {", ".join(missing)}')
    if provider == 'teams' and not any(
            isinstance(config.get(name), str) and config[name].strip()
            for name in ('TEAMS_CLIENT_SECRET', 'TEAMS_ACCESS_TOKEN')):
        raise ValueError('teams: missing TEAMS_CLIENT_SECRET or TEAMS_ACCESS_TOKEN')
    if provider == 'x' and config['X_LIVE_SPENDING_APPROVED'] != 'true':
        raise ValueError('x: paid live calls require X_LIVE_SPENDING_APPROVED=true and an approved provider spending cap')
    if provider == 'agentmail' and config['AGENTMAIL_TEST_INBOX'] != 'everruns-testing@agentmail.to':
        raise ValueError('agentmail: only the designated testing inbox is permitted')
    # Do not leak other provider credentials or Doppler authentication to the binary.
    private = set(config) | {name for names in REQUIRED.values() for name in names}
    private.update(('CHANNELKIT_LIVE_CONFIG', 'DOPPLER_TOKEN', 'TEAMS_CLIENT_SECRET', 'TEAMS_ACCESS_TOKEN',
                    'DOPPLER_X_ROTATION_TOKEN', 'X_CLIENT_ID', 'X_CLIENT_SECRET', 'X_ACCESS_TOKEN', 'X_REFRESH_TOKEN'))
    env = {name: value for name, value in inherited.items() if name not in private}
    env.update({name: config[name] for name in REQUIRED[provider]})
    if provider == 'teams' and config.get('TEAMS_ACCESS_TOKEN'):
        env['TEAMS_ACCESS_TOKEN'] = config['TEAMS_ACCESS_TOKEN']
    env['CHANNELKIT_LIVE_PROVIDER'] = provider
    return env


def run(provider, config, root=ROOT, inherited=None):
    env = child_environment(provider, config, os.environ if inherited is None else inherited)
    if provider == 'teams' and config.get('TEAMS_CLIENT_SECRET'):
        env['TEAMS_ACCESS_TOKEN'] = teams_token(config)
        mask_secret(env['TEAMS_ACCESS_TOKEN'])
    if provider == 'x':
        env['X_ACCESS_TOKEN'] = x_token(config, (os.environ if inherited is None else inherited).get('DOPPLER_X_ROTATION_TOKEN'))
    if provider in ECHO:
        command = [str(root / 'target/debug/channelkit-echo'), f'--live-{provider}']
    elif provider == 'agentmail':
        command = [str(root / 'target/debug/channelkit-agentmail-live'), '--ignored', '--nocapture']
    else:
        command = [str(root / 'target/debug/channelkit-providers'), '--live', provider]
    try:
        result = subprocess.run(command, cwd=root, env=env, timeout=360, check=False)
    except subprocess.TimeoutExpired:
        raise ValueError(f'{provider}: live test timed out; acceptance/cleanup may be unknown; '
                         'do not automatically retry') from None
    return result.returncode if result.returncode >= 0 else 1


def summary(value):
    if path := os.environ.get('GITHUB_STEP_SUMMARY'):
        with open(path, 'a') as stream:
            stream.write(value + '\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    commands.add_parser('select')
    live = commands.add_parser('run')
    live.add_argument('--provider', choices=PROVIDERS, required=True)
    auth = commands.add_parser('auth', help='Teams/X OAuth only; no message/resource API operations')
    auth.add_argument('--provider', choices=('teams', 'x'), required=True)
    args = parser.parse_args()
    try:
        if args.command == 'select':
            event = json.loads(Path(os.environ['GITHUB_EVENT_PATH']).read_text())
            providers = select(os.environ['GITHUB_EVENT_NAME'], event)
            with open(os.environ['GITHUB_OUTPUT'], 'a') as output:
                output.write(f'providers={json.dumps(providers)}\n')
            label = 'authentication-only checks' if event.get('inputs', {}).get('auth_only') in (True, 'true') else 'external live tests'
            summary(f'Selected {label}: ' + (', '.join(providers) or 'none') +
                    '. Web runs in the ordinary host contract suite.')
            if os.environ['GITHUB_EVENT_NAME'] == 'push':
                for package, reason in load_scope()['deferred'].items():
                    summary(f'Source-only, outside this alpha release: {package}. {reason} '
                            'Offline contracts still run; this is not passing live evidence. '
                            'An explicit manual selection still requires every prerequisite.')
            return 0
        try:
            config = json.loads(os.environ['CHANNELKIT_LIVE_CONFIG'])
        except (KeyError, json.JSONDecodeError):
            raise ValueError('missing or invalid masked live configuration') from None
        if not isinstance(config, dict):
            raise ValueError('live configuration must be an object')
        if args.command == 'auth':
            token = teams_token(config) if args.provider == 'teams' else x_token(config, os.environ.get('DOPPLER_X_ROTATION_TOKEN'))
            mask_secret(token)
            message = f'{args.provider}: authentication-only PASS; no message/resource API operations attempted'
            print(message)
            summary(message)
            return 0
        status = run(args.provider, config)
        summary(f'{args.provider}: {"PASS" if status == 0 else "FAIL"}. '
                'API operations only; no provider-origin inbound or delivery claim.')
        return status
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
        message = str(error) if isinstance(error, ValueError) else 'configuration or revision check failed'
        print(message, file=sys.stderr)
        summary(f'Live gate FAIL: {message}')
        return 1


if __name__ == '__main__':
    sys.exit(main())
