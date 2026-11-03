#!/usr/bin/env python3
"""Require exact-main green quality/live/native runs and verify downloaded bytes."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
from oidc_release import successful_main_run

REPO = 'everruns/channelkit'


def gh(*args):
    return json.loads(subprocess.check_output(['gh', *args], text=True))


def verify(root=Path('.')):
    run_id = os.environ['BINDING_BUILD_RUN']
    if not re.fullmatch(r'[0-9]+', run_id):
        raise ValueError('invalid build run')
    if os.environ.get('GITHUB_REPOSITORY') != REPO or os.environ.get('GITHUB_REF') != 'refs/heads/main':
        raise ValueError('publication requires canonical main')
    revision = os.environ['GITHUB_SHA']
    build = gh('api', f'repos/{REPO}/actions/runs/{run_id}')
    if (build['head_sha'] != revision or build['head_branch'] != 'main'
            or build['path'] != '.github/workflows/bindings.yml'
            or build['status'] != 'completed' or build['conclusion'] != 'success'
            or build['repository']['full_name'] != REPO or build['event'] != 'push'):
        raise ValueError('only successful exact-main push artifacts may publish')
    for workflow in ('ci.yml','live.yml'):
        runs = gh('run','list','--repo',REPO,'--workflow',workflow,'--limit','100',
                  '--json','databaseId,headSha,headBranch,status,conclusion,event')
        run = successful_main_run(runs, revision)
        if workflow == 'live.yml':
            jobs = gh('run','view',str(run),'--repo',REPO,'--json','jobs')['jobs']
            # Binding changes must exercise both adapters, even when other providers are unchanged.
            names = {job['name']:job['conclusion'] for job in jobs}
            if any(names.get(f'live ({provider})') != 'success' for provider in ('slack','whatsapp')):
                raise ValueError('exact-source Slack and WhatsApp live API gates must pass')
    directory = root / 'target/native-distributions'
    manifest = json.loads((directory / 'manifest.json').read_text())
    if manifest['revision'] != revision or len(manifest['files']) != 5:
        raise ValueError('distribution manifest revision/inventory mismatch')
    expected = {'manifest.json'}
    for item in manifest['files']:
        path = Path(item['path'])
        if path.is_absolute() or '..' in path.parts or len(path.parts) != 2 or path.parts[0] not in ('npm','pypi'):
            raise ValueError('invalid distribution path')
        file = directory / path
        if file.is_symlink() or file.stat().st_size != item['bytes'] or hashlib.sha256(file.read_bytes()).hexdigest() != item['sha256']:
            raise ValueError('distribution checksum mismatch')
        expected.add(str(path))
    actual = {str(p.relative_to(directory)) for p in directory.rglob('*') if p.is_file()}
    if actual != expected:
        raise ValueError('unexpected distribution files')
    print('Exact-source main quality/live/native gates and distribution checksums PASS')


if __name__ == '__main__':
    verify()
