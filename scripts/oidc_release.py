#!/usr/bin/env python3
"""Validate immutable alpha release sources and publish without a saved credential."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib
from release_check import validate
from release_scope import LIBRARIES, load_scope
from verify_published import download, verify_archive

REPOSITORY = 'everruns/channelkit'


def tag_version(tag):
    if not re.fullmatch(r'v0\.1\.0-alpha\.[1-9][0-9]*', tag):
        raise ValueError('Expected an immutable v0.1.0-alpha.N release tag')
    return tag[1:]


def successful_main_run(runs, revision):
    main = [run for run in runs if run['headSha'] == revision
            and run['headBranch'] == 'main' and run['event'] == 'push']
    if not main or main[0]['status'] != 'completed' or main[0]['conclusion'] != 'success':
        raise ValueError('The latest exact-source main workflow must be completed and green')
    return main[0]['databaseId']


def require_live_jobs(jobs, packages):
    expected = {f'live ({name.removeprefix("channelkit-")})'
                for name in packages if name not in ('channelkit', 'channelkit-web')}
    passed = {job['name'] for job in jobs
              if job['status'] == 'completed' and job['conclusion'] == 'success'}
    if not expected <= passed:
        raise ValueError('Exact-source live API jobs are missing or not green')


def git(root, *arguments):
    return subprocess.check_output(['git', *arguments], cwd=root, text=True).strip()


def gh_json(*arguments):
    return json.loads(subprocess.check_output(['gh', *arguments], text=True))


def prepare(root, tag):
    version = tag_version(tag)
    if os.environ.get('GITHUB_REF') != 'refs/heads/main' or os.environ.get('GITHUB_REPOSITORY') != REPOSITORY:
        raise ValueError('Publishing workflow must be dispatched from everruns/channelkit main')
    revision = git(root, 'rev-parse', f'refs/tags/{tag}^{{commit}}')
    subprocess.run(['git', 'merge-base', '--is-ancestor', revision, 'origin/main'], cwd=root, check=True)
    manifest = tomllib.loads(git(root, 'show', revision + ':Cargo.toml'))
    if manifest['workspace']['package']['version'] != version:
        raise ValueError('Immutable tag and package version differ')
    scope = json.loads(git(root, 'show', revision + ':release/scope.json'))
    publishable = {name for name in LIBRARIES if tomllib.loads(git(
        root, 'show', revision + f':crates/{name}/Cargo.toml'))['package'].get('publish') is not False}
    with tempfile.TemporaryDirectory(prefix='channelkit-candidate-evidence-') as directory:
        subprocess.run(['gh', 'release', 'download', tag, '--repo', REPOSITORY,
                        '--pattern', 'candidate-evidence.json', '--dir', directory], check=True)
        evidence = json.loads((Path(directory) / 'candidate-evidence.json').read_text())
    failures = validate(evidence, revision, True, version, scope, publishable, alpha=True)
    if failures:
        raise ValueError('Candidate evidence failed: ' + '; '.join(failures))
    for workflow in ('ci.yml', 'live.yml'):
        runs = gh_json('run', 'list', '--repo', REPOSITORY, '--workflow', workflow,
                       '--commit', revision, '--limit', '30', '--json',
                       'headSha,headBranch,event,status,conclusion,databaseId')
        run = successful_main_run(runs, revision)
        if workflow == 'live.yml':
            require_live_jobs(gh_json('run', 'view', str(run), '--repo', REPOSITORY,
                                     '--json', 'jobs')['jobs'], scope['packages'])
    if output := os.environ.get('GITHUB_OUTPUT'):
        with open(output, 'a') as stream:
            stream.write(f'revision={revision}\n')
    print(f'Immutable release {tag}: exact-main quality/live runs and alpha evidence PASS')
    return revision


def publish(root, revision):
    if not re.fullmatch(r'[a-f0-9]{40}', revision) or git(root, 'rev-parse', 'HEAD') != revision:
        raise ValueError('Publication checkout differs from the validated immutable source')
    if git(root, 'status', '--porcelain'):
        raise ValueError('Publication source must be clean')
    if not os.environ.get('CARGO_REGISTRY_TOKEN'):
        raise ValueError('Missing short-lived OIDC publishing credential')
    version = tomllib.loads((root / 'Cargo.toml').read_text())['workspace']['package']['version']
    tag_version('v' + version)
    for name in load_scope(root)['packages']:
        url = f'https://crates.io/api/v1/crates/{name}/{version}'
        import urllib.error
        try:
            existing = json.loads(download(url))['version']
        except urllib.error.HTTPError as error:
            if error.code != 404:
                raise
            existing = None
        if not existing:
            # Cargo waits for registry availability. An unsuccessful upload stops the
            # job; recovery inspects immutable registry state rather than repeating it.
            subprocess.run(['cargo', 'publish', '--locked', '--registry', 'crates-io', '-p', name],
                           cwd=root, check=True, timeout=600)
            existing = json.loads(download(url))['version']
        if existing['num'] != version or existing['yanked']:
            raise ValueError(f'{name}: unexpected or yanked registry state')
        archive = download(f'https://static.crates.io/crates/{name}/{name}-{version}.crate')
        verify_archive(name, version, revision, archive, existing['checksum'], root)
        print(f'{name}: exact immutable registry source verified; no repeated version upload')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('operation', choices=('prepare', 'publish'))
    parser.add_argument('--root', type=Path, default=Path.cwd())
    parser.add_argument('--tag')
    parser.add_argument('--revision')
    args = parser.parse_args()
    if args.operation == 'prepare':
        if not args.tag:
            raise ValueError('A release tag is required')
        prepare(args.root.resolve(), args.tag)
    else:
        if not args.revision:
            raise ValueError('A validated source revision is required')
        publish(args.root.resolve(), args.revision)


if __name__ == '__main__':
    main()
