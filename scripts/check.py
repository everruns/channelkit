#!/usr/bin/env python3
"""Validate the repository's canonical knowledge, links, and library boundaries."""
from pathlib import Path
import re
import tomllib
from dependency_policy import database_dependencies
from channel_docs import sync as check_channel_docs
from readme_visuals import generate as generate_readme_visuals

ROOT = Path(__file__).resolve().parents[1]
errors = []
check_channel_docs()
generate_readme_visuals(check=True)

def require(condition, message):
    if not condition:
        errors.append(message)

for path in sorted(ROOT.glob('knowledge/**/*.md')):
    text = path.read_text()
    match = re.match(r'---\n(.*?)\n---\n', text, re.S)
    require(match is not None, f'{path.relative_to(ROOT)}: missing frontmatter')
    if match:
        fields = dict(re.findall(r'^(\w+):\s*(.+)$', match[1], re.M))
        require(bool(fields.get('type')) and bool(fields.get('title')), f'{path.name}: type/title required')
    require('](' in text, f'{path.name}: concept needs a cross-link')
    if path.name == 'index.md':
        for child in path.parent.iterdir():
            if child == path or child.name.startswith('.'):
                continue
            expected = f'{child.name}/index.md' if child.is_dir() else child.name
            require(f']({expected})' in text, f'{path.relative_to(ROOT)}: missing index entry {expected}')

paths = list(ROOT.glob('*.md'))
for directory in ('docs', 'knowledge', 'skills', 'crates', 'examples'):
    paths.extend(ROOT.glob(f'{directory}/**/*.md'))
paths.extend(ROOT.glob('bindings/*/README.md'))
for path in paths:
    text = re.sub(r'```.*?```', '', path.read_text(), flags=re.S)
    for destination in re.findall(r'\[[^\]]+\]\(([^)]+)\)', text):
        target = destination.split('#', 1)[0]
        if not target or re.match(r'\w+://', target):
            continue
        require((path.parent / target).exists(), f'{path.relative_to(ROOT)}: broken link {target}')

lock = tomllib.loads((ROOT / 'Cargo.lock').read_text())
for package in lock['package']:
    name = package['name'].lower()
    require(not re.search(r'(telegram|teloxide|grammers|vk-api|vk-bot|vkontakte|odnoklassniki|tamtam|icq-bot|max-bot-api)', name), f'excluded provider dependency: {name}')

providers = re.search(r'pub enum Provider\s*\{([^}]+)', (ROOT / 'crates/channelkit/src/models.rs').read_text())
require(providers is not None and set(re.findall(r'^\s*(\w+),', providers[1], re.M)) == {'Teams', 'Github', 'Discord', 'Whatsapp', 'Slack', 'Web', 'Linear', 'X', 'Agentmail'}, 'official Provider set must match the approved nine-provider registry')
for crate in ('channelkit', 'channelkit-slack', 'channelkit-whatsapp', 'channelkit-discord', 'channelkit-teams', 'channelkit-github', 'channelkit-linear', 'channelkit-x', 'channelkit-web', 'channelkit-agentmail'):
    manifest = tomllib.loads((ROOT / f'crates/{crate}/Cargo.toml').read_text())
    require('description' in manifest['package'], f'{crate}: missing description')
    require((ROOT / f'crates/{crate}/docs').is_dir(), f'{crate}: missing packaged guide')
library_roots = [tomllib.loads(path.read_text())['package']['name'] for path in ROOT.glob('crates/*/Cargo.toml') if tomllib.loads(path.read_text())['package'].get('publish') is not False]
library_roots.extend(['channelkit-agentmail', 'channelkit-charts'])
library_roots.extend(tomllib.loads(path.read_text())['package']['name'] for path in ROOT.glob('bindings/*/Cargo.toml'))
for name in sorted(database_dependencies(lock['package'], library_roots)):
    require(False, f'database dependency reachable from library: {name}')
require('Sources of inspiration' in (ROOT / 'README.md').read_text(), 'README attribution missing')
require('No pull requests' in (ROOT / 'AGENTS.md').read_text(), 'direct-main policy missing')
for source in (ROOT / 'skills/channelkit').rglob('*'):
    if source.is_file():
        packaged = ROOT / 'crates/channelkit/skills/channelkit' / source.relative_to(ROOT / 'skills/channelkit')
        require(packaged.is_file() and packaged.read_bytes() == source.read_bytes(),
                f'{source.relative_to(ROOT)}: packaged consumer skill must match canonical bytes')
for workflow in ROOT.glob('.github/workflows/*.yml'):
    for action in re.findall(r'uses:\s*([^\s]+)', workflow.read_text()):
        require(bool(re.fullmatch(r'[^@]+@[a-f0-9]{40}', action)), f'unpinned action {action}')
if errors:
    raise SystemExit('\n'.join(errors))
print('Knowledge, documentation links, package boundaries, provider policy, and action pins PASS')
