#!/usr/bin/env python3
"""Build docs and machine-readable discovery from canonical source, without network."""
from pathlib import Path
import hashlib
import html
import json
import re
import shutil
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'site/dist'
if OUT.exists():
    shutil.rmtree(OUT)
OUT.mkdir(parents=True)
# Public artifact layout mirrors source paths, keeping relative links resolvable.
paths = list(ROOT.glob('*.md'))
paths.extend(ROOT.glob('docs/visuals/*.svg'))
paths.extend(ROOT.glob('docs/visuals/*.png'))
preview = 'examples/echo/examples/ui.html'
paths.append(ROOT / preview)
playground = 'crates/channelkit-web/examples/playground.html'
paths.append(ROOT / playground)
gallery = 'crates/channelkit-web/examples/charts.html'
paths.append(ROOT / gallery)
paths.extend(ROOT.glob('crates/channelkit-charts/**/*.md'))
paths.extend(ROOT.glob('crates/channelkit*/docs/flow.svg'))
paths.extend(ROOT.glob('crates/channelkit-test-support/README.md'))
# Supporting files linked from the canonical Markdown and README badges.
paths.extend(ROOT / name for name in (
    'LICENSE', 'Cargo.toml', '.github/workflows/ci.yml', '.github/workflows/live.yml',
    'bindings/python/LICENSE', 'release/scope.json', 'release/evidence.example.json', 'scripts/everruns_consumer.py',
    'crates/channelkit/tests/generated_ui.rs',
    'crates/channelkit/tests/charts.rs',
    'crates/channelkit/src/chart_cases.json',
    'crates/channelkit-charts/tests/render.rs',
    'crates/channelkit-web/examples/charts.json',
    'crates/channelkit-web/examples/deployment.json',
    'crates/channelkit-web/src/ui.mjs',
    'crates/channelkit-slack/tests/incremental_stream.rs',
    'crates/channelkit-slack/tests/ingress_context.rs',
    'crates/channelkit-slack/tests/message_options.rs',
))
for directory in ('docs', 'knowledge', 'skills'):
    paths.extend(ROOT.glob(f'{directory}/**/*.md'))
for directory in ('channelkit', 'channelkit-slack', 'channelkit-whatsapp', 'channelkit-discord', 'channelkit-teams', 'channelkit-github', 'channelkit-linear', 'channelkit-x', 'channelkit-web', 'channelkit-agentmail'):
    paths.extend(ROOT.glob(f'crates/{directory}/**/*.md'))
for example in ('echo', 'hitl', 'providers', 'webhook-service'):
    for pattern in ('**/*.md', '**/*.rs', '**/*.sql', 'Cargo.toml'):
        paths.extend(ROOT.glob(f'examples/{example}/{pattern}'))
paths.extend(ROOT.glob('bindings/*/README.md'))
# Never bundle untracked local notes, ignored credentials or symlink targets.
tracked = set(subprocess.check_output(
    ['git', 'ls-files', '-z'], cwd=ROOT, text=True).split('\0'))
manifest = []
for path in sorted(paths):
    relative = path.relative_to(ROOT)
    if str(relative) not in tracked:
        continue
    if path.is_symlink() or path.resolve() != path:
        raise SystemExit(f'Refusing to bundle a symlink: {relative}')
    if str(relative) == gallery:
        data = subprocess.check_output([
            'cargo', 'run', '--offline', '--locked', '-p', 'channelkit-web',
            '--example', 'charts',
        ], cwd=ROOT)
        if b'{{charts}}' in data or b'{{renderer}}' in data or b'"stacked_bar"' not in data:
            raise SystemExit('Missing chart gallery payload')
    elif str(relative) == playground:
        data = subprocess.check_output([
            'cargo', 'run', '--offline', '--locked', '-p', 'channelkit-web',
            '--example', 'playground',
        ], cwd=ROOT)
        if b'{{renderer}}' in data or b'{{ui}}' in data or b'"select":' not in data:
            raise SystemExit('Missing generated UI playground')
    elif str(relative) == preview:
        # Render the tracked template from the same typed report used in the CLI.
        data = subprocess.check_output([
            'cargo', 'run', '--offline', '--locked', '-p', 'channelkit-echo',
            '--example', 'ui', '--', '--html',
        ], cwd=ROOT)
        if b'{{report}}' in data or b'"action_id":"approve"' not in data:
            raise SystemExit('Missing generated UI payload')
    else:
        data = path.read_bytes()
    target = OUT / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(data)
    manifest.append({'path': str(relative), 'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()})

(OUT / 'manifest.json').write_text(json.dumps({'schema_version': 1, 'producer': 'scripts/build_site.py', 'files': manifest}, indent=2) + '\n')
skill_files = [file for file in manifest if file['path'].startswith('skills/channelkit/')]
(OUT / '.well-known').mkdir()
(OUT / '.well-known/skills.json').write_text(json.dumps({'schema_version': 1, 'skills': [{'name': 'channelkit', 'description': 'Integrate Rust messaging adapters with application-owned agents', 'main_resource': 'skills/channelkit/SKILL.md', 'files': skill_files}]}, indent=2) + '\n')
with zipfile.ZipFile(OUT / 'channelkit-skill.zip', 'w', zipfile.ZIP_DEFLATED) as archive:
    for file in skill_files:
        path = OUT / file['path']
        archive.write(path, path.relative_to(OUT / 'skills'))
(OUT / 'llms.txt').write_text('# Channelkit\n\nRust library alpha 0.1.0-alpha.8. Teams and X are source-only. No service or database.\n\n' + '\n'.join(f'- [{file["path"]}]({file["path"]})' for file in manifest if file['path'].startswith(('docs/', 'crates/', 'skills/', 'examples/hitl/', 'examples/providers/', 'examples/webhook-service/'))) + '\n')

# The landing page links canonical Markdown and Rustdoc; docs remain readable raw text.
links = [('Python bindings', 'bindings/python/README.md'), ('Node bindings', 'bindings/node/README.md'), ('Getting started', 'api/channelkit/guide/index.html'), ('Slack guide', 'api/channelkit_slack/guide/index.html'), ('WhatsApp guide', 'api/channelkit_whatsapp/guide/index.html'), ('Provider tour', 'examples/providers/README.md'), ('Durable HITL example', 'docs/hitl.md'), ('HTTP and SQLite host', 'docs/webhook-service.md'), ('Embedding and Everruns', 'docs/embedding.md'), ('Security', 'docs/security.md'), ('Live verification', 'docs/live-testing.md'), ('Current limitations', 'knowledge/operations/status.md'), ('Integration skill', 'skills/channelkit/SKILL.md'), ('API reference', 'api/channelkit/index.html')]
links[3:3] = [('Discord guide', 'api/channelkit_discord/guide/index.html'), ('Teams guide', 'api/channelkit_teams/guide/index.html'), ('GitHub guide', 'api/channelkit_github/guide/index.html'), ('Linear guide', 'api/channelkit_linear/guide/index.html'), ('X guide', 'api/channelkit_x/guide/index.html'), ('Web guide', 'api/channelkit_web/guide/index.html'), ('AgentMail guide', 'api/channelkit_agentmail/guide/index.html')]
if (OUT / gallery).is_file():
    links.insert(0, ('Interactive chart gallery', gallery))
if (OUT / playground).is_file():
    links.insert(0, ('Deployment form playground', playground))
if (OUT / preview).is_file():
    links.insert(0, ('Interactive release review', preview))
links.insert(0, ('Generated UI and custom renderers', 'docs/ui.md'))
links.insert(0, ('All channel guides and examples', 'docs/README.md'))
items = ''.join(f'<li><a href="{html.escape(path)}">{html.escape(title)}</a></li>' for title, path in links)
(OUT / 'index.html').write_text('<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Channelkit documentation</title><style>body{font:18px/1.6 system-ui;max-width:48rem;margin:3rem auto;padding:0 1rem;color:#17212b}a{color:#174ea6}li{margin:.5rem 0}code{background:#eef1f4;padding:.1rem .3rem}</style><main><h1>Channelkit</h1><p>Async Rust messaging for application-owned agents. Slack, WhatsApp, Discord, Teams, GitHub, Linear, X, Web and AgentMail. A library with no service or database.</p><p>Rust 0.1.0-alpha.8 includes core, Slack, WhatsApp, Discord, Web and AgentMail. GitHub and Linear remain on alpha.7. Teams and X are source-only. See verification status before relying on a capability.</p><h2>Documentation</h2><ul>' + items + '</ul><p>Canonical Markdown, <a href="llms.txt">agent index</a>, <a href="manifest.json">SHA-256 manifest</a>, <a href=".well-known/skills.json">skill discovery</a>, and <a href="channelkit-skill.zip">downloadable skill</a>.</p></main></html>\n')
rustdoc = ROOT / 'target/doc'
if (rustdoc / 'channelkit/index.html').exists():
    shutil.copytree(rustdoc, OUT / 'api', ignore=shutil.ignore_patterns('.lock'))
else:
    raise SystemExit('Run cargo doc --workspace --no-deps first; API reference is required')
for file in manifest:
    data = (OUT / file['path']).read_bytes()
    assert hashlib.sha256(data).hexdigest() == file['sha256']
    assert len(data) == file['bytes']
    if file['path'].endswith('.md'):
        text = re.sub(r'```.*?```', '', data.decode(), flags=re.S)
        for link in re.findall(r'\]\(([^)]+)\)', text):
            target = link.split('#', 1)[0]
            if target and not re.match(r'\w+://', target):
                if not (OUT / file['path']).parent.joinpath(target).exists():
                    raise SystemExit(f"{file['path']}: missing site target {target}")
print(f'Documentation and skill build PASS: {len(manifest)} canonical files; API reference included')
