#!/usr/bin/env python3
"""Build docs and machine-readable discovery from canonical source, without network."""
from pathlib import Path
import hashlib
import json
import re
import shutil
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'site/.generated'
if OUT.exists():
    shutil.rmtree(OUT)
OUT.mkdir(parents=True)
# Public artifact layout mirrors source paths, keeping relative links resolvable.
paths = list(ROOT.glob('*.md'))
paths.append(ROOT / 'site/README.md')
paths.extend(ROOT / name for name in ('logo.svg', 'logo-dark.svg', 'logo-mono.svg'))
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
