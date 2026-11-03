#!/usr/bin/env python3
"""Collect license texts for the native normal/build dependency closure, excluding dev deps."""
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def notices(root=ROOT, check=False):
    closure=set()
    packages={}
    for target in ('aarch64-apple-darwin','x86_64-apple-darwin','x86_64-unknown-linux-gnu','x86_64-pc-windows-msvc'):
        metadata=json.loads(subprocess.check_output(['cargo','metadata','--locked','--format-version','1','--filter-platform',target],cwd=root))
        current={p['id']:p for p in metadata['packages']}
        packages.update(current)
        nodes={n['id']:n for n in metadata['resolve']['nodes']}
        pending=[p['id'] for p in current.values() if p['name'] in ('channelkit-python','channelkit-node')]
        visited=set()
        while pending:
            identity=pending.pop()
            if identity in visited: continue
            visited.add(identity)
            for dep in nodes[identity]['deps']:
                if any(kind['kind'] in (None,'build') for kind in dep['dep_kinds']):
                    pending.append(dep['pkg'])
        closure.update(visited)
    output=['Channelkit native dependency notices\n\nNormal/build dependency union for Python and Node across supported targets.\nBuild tools are included conservatively; dev dependencies are excluded.\n']
    for package in sorted((packages[key] for key in closure),key=lambda p:(p['name'],p['version'])):
        directory=Path(package['manifest_path']).parent
        files=sorted(p for p in directory.rglob('*') if p.is_file() and p.name.upper().startswith(('LICENSE','LICENCE','COPYING','NOTICE','UNLICENSE')))
        if package['source'] is None:
            files=[root/'LICENSE']
        output.append(f"\n{'='*72}\n{package['name']} {package['version']}\nSPDX: {package['license']}\n")
        if not files and package['name'] in ('napi','napi-build','napi-derive','napi-derive-backend','napi-sys'):
            # These registry crates omit the root license. Vendored from napi's
            # exact .cargo_vcs_info.json commit 417375ad5ef1d8cb4c49edf13d2cc6c0204bb5b1.
            files=[root/'bindings/licenses/napi-rs-MIT.txt']
        if not files:
            raise ValueError(f"missing license text: {package['name']}")
        for file in files:
            name=str(file.relative_to(directory)) if file.is_relative_to(directory) else file.name
            output.append(f'\n--- {name} ---\n'+file.read_text(encoding='utf-8'))
    text='\n'.join(output)+'\n'
    for destination in ('bindings/node/THIRD_PARTY_NOTICES.txt','bindings/python/THIRD_PARTY_NOTICES.txt'):
        if check:
            if (root/destination).read_text() != text:
                raise ValueError('native license notices are stale; regenerate before publication')
        else:
            (root/destination).write_text(text)
    print(f'Native license notices: {len(closure)} normal/build packages')


if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check',action='store_true')
    notices(check=parser.parse_args().check)
