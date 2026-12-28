#!/usr/bin/env python3
"""Package and consume all libraries through an isolated temporary sparse registry.

Upstream index/archive requests use the existing Cargo cache, falling back only to
public crates.io endpoints. No registry writes, publishing credentials, or path
patches are used by the consumer. The server is bound to loopback and discarded.
"""
from pathlib import Path
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import re
import subprocess
import tarfile
import tempfile
import threading
import tomllib
import urllib.request
from dependency_policy import database_dependencies

ROOT = Path(__file__).resolve().parents[1]
CARGO_HOME = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo'))
CRATES = ('channelkit', 'channelkit-slack', 'channelkit-whatsapp', 'channelkit-discord', 'channelkit-teams', 'channelkit-github', 'channelkit-linear', 'channelkit-x', 'channelkit-web', 'channelkit-agentmail')
VERSION = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']
local_index = {}
local_archives = {}

def upstream_index(path):
    for index in (CARGO_HOME / 'registry/index').glob('index.crates.io-*'):
        cached = index / '.cache' / path
        if cached.is_file():
            rows = [part for part in cached.read_bytes().split(b'\0') if part.startswith(b'{') and b'"vers"' in part]
            if rows:
                return b'\n'.join(rows) + b'\n'
    with urllib.request.urlopen(f'https://index.crates.io/{path}', timeout=30) as response:
        return response.read()

def archive(name, version):
    if name in local_archives:
        if version != VERSION:
            raise FileNotFoundError(version)
        return local_archives[name].read_bytes()
    for cache in (CARGO_HOME / 'registry/cache').glob('index.crates.io-*'):
        path = cache / f'{name}-{version}.crate'
        if path.is_file():
            return path.read_bytes()
    with urllib.request.urlopen(f'https://static.crates.io/crates/{name}/{name}-{version}.crate', timeout=30) as response:
        return response.read()

class Registry(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass
    def do_GET(self):
        path = self.path.split('?', 1)[0].strip('/')
        try:
            if path == 'config.json':
                body = json.dumps({'dl': f'http://127.0.0.1:{self.server.server_port}/api/v1/crates/{{crate}}/{{version}}/download'}).encode()
            elif match := re.fullmatch(r'api/v1/crates/([a-zA-Z0-9_-]+)/([a-zA-Z0-9.+_-]+)/download', path):
                body = archive(*match.groups())
            elif re.fullmatch(r'[a-zA-Z0-9_/-]+', path) and '..' not in path:
                name = path.rsplit('/', 1)[-1]
                if name in CRATES:
                    body = local_index[name]
                else:
                    body = upstream_index(path)
            else:
                raise FileNotFoundError(path)
        except (KeyError, FileNotFoundError, urllib.error.HTTPError):
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

def entry(name, path):
    with tarfile.open(path, 'r:gz') as tar:
        manifest = tomllib.loads(tar.extractfile(f'{name}-{VERSION}/Cargo.toml').read().decode())
        files = tar.getnames()
        assert any('/docs/' in file and file.endswith('.md') for file in files), f'{name}: canonical guide missing from package'
        assert f'{name}-{VERSION}/docs/flow.svg' in files, f'{name}: missing README diagram'
        assert f'{name}-{VERSION}/README.md' in files, f'{name}: packaged README missing'
        assert f'{name}-{VERSION}/LICENSE' in files, f'{name}: packaged license missing'
    dependencies = []
    for table, kind in [('dependencies', 'normal'), ('build-dependencies', 'build'), ('dev-dependencies', 'dev')]:
        for depname, dep in manifest.get(table, {}).items():
            if isinstance(dep, str):
                dep = {'version': dep}
            dependencies.append({'name': depname, 'req': dep['version'], 'features': dep.get('features', []), 'optional': dep.get('optional', False), 'default_features': dep.get('default-features', True), 'target': None, 'kind': kind, 'registry': None, 'package': dep.get('package')})
    return json.dumps({'name': name, 'vers': VERSION, 'deps': dependencies, 'cksum': hashlib.sha256(path.read_bytes()).hexdigest(), 'features': {}, 'features2': manifest.get('features', {}), 'yanked': False, 'links': None, 'rust_version': manifest['package']['rust-version'], 'v': 2}).encode() + b'\n'

server = ThreadingHTTPServer(('127.0.0.1', 0), Registry)
threading.Thread(target=server.serve_forever, daemon=True).start()
try:
    with tempfile.TemporaryDirectory(prefix='channelkit-registry-') as temporary:
        directory = Path(temporary)
        home = directory / 'cargo-home'
        home.mkdir()
        (home / 'config.toml').write_text('[source.crates-io]\nreplace-with = "channelkit-staging"\n[source.channelkit-staging]\nregistry = "sparse+http://127.0.0.1:' + str(server.server_port) + '/"\n')
        env = dict(os.environ, CARGO_HOME=str(home), CARGO_TARGET_DIR=str(ROOT / 'target/registry-consumer'))
        for name in CRATES:
            # Package core first, then resolve adapter siblings against its staged index.
            subprocess.run(['cargo', 'package', '--locked', '--allow-dirty', '-p', name], cwd=ROOT, env=env, check=True)
            path = ROOT / f'target/registry-consumer/package/{name}-{VERSION}.crate'
            local_archives[name] = path
            local_index[name] = entry(name, path)
        consumer = directory / 'consumer'
        (consumer / 'src').mkdir(parents=True)
        (consumer / 'Cargo.toml').write_text('[package]\nname = "published-consumer"\nversion = "0.0.0"\nedition = "2024"\n[dependencies]\n' + '\n'.join(f'{name} = "={VERSION}"' for name in CRATES) + '\n')
        (consumer / 'src/main.rs').write_text('''use channelkit::{Channels, Button, card};
use channelkit_slack::Slack;
use channelkit_whatsapp::WhatsApp;
fn main() -> channelkit::Result<()> {
    fn discord_is_adapter<T: channelkit::Adapter>() {}
    discord_is_adapter::<channelkit_discord::Discord>();
    fn teams_is_adapter<T: channelkit::Adapter>() {}
    teams_is_adapter::<channelkit_teams::Teams>();
    fn github_is_adapter<T: channelkit::Adapter>() {}
    github_is_adapter::<channelkit_github::GitHub>();
    fn linear_is_adapter<T: channelkit::Adapter>() {}
    linear_is_adapter::<channelkit_linear::Linear>();
    fn x_is_adapter<T: channelkit::Adapter>() {}
    x_is_adapter::<channelkit_x::X>();
    fn web_is_adapter<T: channelkit::Adapter>() {}
    web_is_adapter::<channelkit_web::Web>();
    let _email = channelkit_agentmail::AgentMail::new("synthetic".into(), "test@agentmail.to".into(), std::sync::Arc::new(channelkit::http::ReqwestTransport::new()?))?;
    assert_eq!(channelkit_agentmail::recipient_tag("test@agentmail.to", "test+one@agentmail.to"), Some("one"));
    let slack = Slack::new("slack", "T1", "synthetic", "synthetic")?;
    let whatsapp = WhatsApp::new("whatsapp", "P1", "synthetic", "synthetic", "verify")?;
    let _channels = Channels::builder().adapter(slack).adapter(whatsapp).on_message(|ctx| async move { let _ = ctx.message(); Ok(()) }).build()?;
    let card = card! { title: "Choose", body: "Next step", actions: [Button::new("a", "A")] }?;
    assert_eq!(card.actions.len(), 1);
    println!("Registry-only consumer PASS");
    Ok(())
}
''')
        subprocess.run(['cargo', 'run', '--manifest-path', str(consumer / 'Cargo.toml')], env=env, check=True)
        lock = tomllib.loads((consumer / 'Cargo.lock').read_text())
        assert not database_dependencies(lock['package'], CRATES), 'SQL dependency leaked into registry-only consumer'
        for name in CRATES:
            package = next(package for package in lock['package'] if package['name'] == name)
            assert package['source'].startswith('registry+'), f'{name}: path dependency leaked into consumer'
        print('All crate archives and isolated registry-only consumer PASS; nothing published')
finally:
    server.shutdown()
    server.server_close()
