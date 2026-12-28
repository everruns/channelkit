#!/usr/bin/env python3
"""Read back immutable registry artifacts, public docs, and a registry-only consumer."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import tomllib
import urllib.request
from dependency_policy import database_dependencies
from release_scope import ROOT, load_scope


def download(url):
    request = urllib.request.Request(url, headers={
        'User-Agent': 'channelkit-release-verification (github.com/everruns/channelkit)'})
    with urllib.request.urlopen(request, timeout=30) as response:
        data = response.read(10 * 1024 * 1024 + 1)
    if len(data) > 10 * 1024 * 1024:
        raise ValueError('Published artifact exceeds verification bound')
    return data


def verify_archive(name, version, revision, data, checksum, root=ROOT):
    if hashlib.sha256(data).hexdigest() != checksum:
        raise ValueError(f'{name}: registry checksum mismatch')
    with tarfile.open(fileobj=io.BytesIO(data), mode='r:gz') as archive:
        prefix = f'{name}-{version}/'
        vcs = json.loads(archive.extractfile(prefix + '.cargo_vcs_info.json').read())
        if vcs['git']['sha1'] != revision or vcs['git'].get('dirty', False):
            raise ValueError(f'{name}: published source revision mismatch or dirty source')
        files = [root / f'crates/{name}/README.md', root / f'crates/{name}/LICENSE']
        files.extend((root / f'crates/{name}/docs').rglob('*.md'))
        files.extend((root / f'crates/{name}/docs').rglob('*.svg'))
        if name == 'channelkit':
            files.extend(path for path in (root / 'crates/channelkit/skills').rglob('*') if path.is_file())
        for source in files:
            relative = source.relative_to(root / f'crates/{name}')
            if archive.extractfile(prefix + str(relative)).read() != source.read_bytes():
                raise ValueError(f'{name}: packaged documentation/skill mismatch: {relative}')
    return {'package': name, 'version': version, 'sha256': checksum, 'source_revision': revision}


def consumer(packages, version):
    with tempfile.TemporaryDirectory(prefix='channelkit-public-consumer-') as directory:
        root = Path(directory)
        (root / 'src').mkdir()
        (root / 'Cargo.toml').write_text(
            '[package]\nname = "channelkit-public-consumer"\nversion = "0.0.0"\nedition = "2024"\n'
            '[dependencies]\n' + '\n'.join(f'{name} = "={version}"' for name in packages)
            + '\ntokio = { version = "1", features = ["rt-multi-thread", "net"] }\nserde_json = "1"\nurl = "2"\n')
        (root / 'src/main.rs').write_bytes((ROOT / 'examples/echo/src/main.rs').read_bytes())
        (root / 'src/bin').mkdir()
        (root / 'src/bin/adapters.rs').write_text('fn adapter<T: channelkit::Adapter>() {}\nfn main() {\n' +
            '\n'.join(f'adapter::<{name.replace("-", "_")}::{kind}>();' for name, kind in
                      [('channelkit-discord', 'Discord'), ('channelkit-github', 'GitHub'),
                       ('channelkit-linear', 'Linear'), ('channelkit-web', 'Web')] if name in packages) + ('''
    let _email = channelkit_agentmail::AgentMail::new("synthetic".into(), "test@agentmail.to".into(), std::sync::Arc::new(channelkit::http::ReqwestTransport::new().unwrap())).unwrap();
    assert_eq!(channelkit_agentmail::recipient_tag("test@agentmail.to", "test+one@agentmail.to"), Some("one"));
''' if 'channelkit-agentmail' in packages else '') + '\n}\n')
        # A fresh Cargo home excludes workstation source replacements and path patches.
        home = root / 'cargo-home'
        home.mkdir()
        env = dict(os.environ, CARGO_HOME=str(home), CARGO_TARGET_DIR=str(ROOT / 'target/public-consumer'))
        env.pop('CARGO_REGISTRY_TOKEN', None)
        for binary, arguments in [('channelkit-public-consumer', ['--offline']), ('adapters', [])]:
            subprocess.run(['cargo', 'run', '--manifest-path', str(root / 'Cargo.toml'),
                            '--bin', binary, '--', *arguments], cwd=root, env=env, check=True)
        lock = tomllib.loads((root / 'Cargo.lock').read_text())
        if database_dependencies(lock['package'], packages):
            raise ValueError('SQL dependency reachable from a published library')
        for name in packages:
            package = next(package for package in lock['package'] if package['name'] == name)
            if package.get('version') != version or not package.get('source', '').startswith('registry+'):
                raise ValueError(f'{name}: consumer did not resolve the exact registry version')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=ROOT / 'target/published-evidence.json')
    args = parser.parse_args()
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']
    revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
    packages = load_scope()['packages']
    records = []
    for name in packages:
        metadata = json.loads(download(f'https://crates.io/api/v1/crates/{name}/{version}'))['version']
        if metadata['num'] != version or metadata['yanked']:
            raise ValueError(f'{name}: unexpected or yanked registry version')
        data = download(f'https://static.crates.io/crates/{name}/{name}-{version}.crate')
        record = verify_archive(name, version, revision, data, metadata['checksum'])
        module = name.replace('-', '_')
        for suffix in ('index.html', 'guide/index.html'):
            url = f'https://docs.rs/{name}/{version}/{module}/{suffix}'
            html = download(url)
            if b'rustdoc' not in html:
                raise ValueError(f'{name}: versioned Rustdoc missing')
        record['documentation'] = f'https://docs.rs/{name}/{version}/{module}/'
        records.append(record)
        print(f'{name} {version}: registry checksum, source, packaged docs/skills and public Rustdoc PASS')
    consumer(packages, version)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps({'candidate_revision': revision, 'packages': records,
                                      'registry_only_consumer': 'passed'}, indent=2) + '\n')
    print('Exact published-registry consumption and no-SQL dependency boundary PASS')


if __name__ == '__main__':
    main()
