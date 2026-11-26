#!/usr/bin/env python3
"""Require exact-candidate evidence; alpha publication never satisfies the full v0.1 gate."""
import argparse
import json
import re
import subprocess
import tomllib
from release_scope import ROOT, LIBRARIES, load_scope

FULL_GATES = {
    'slack_provider_origin_e2e', 'whatsapp_provider_origin_e2e',
    'everruns_candidate_integration', 'target_feature_completion',
    'fuzz_and_mutation', 'public_docs', 'main_ci',
    'teams_provider_origin_e2e', 'linear_provider_origin_e2e', 'web_host_e2e',
    'x_provider_origin_e2e', 'discord_provider_origin_e2e', 'github_provider_origin_e2e',
    'agentmail_provider_origin_e2e'}
ALPHA_GATES = {
    'quality', 'coverage', 'coverage_host', 'offline_examples', 'parser_probes',
    'packaging', 'public_docs_build', 'consumer_contract', 'main_ci'}


def validate(evidence, revision, clean, version, scope, publishable, alpha=False):
    failures = []
    if evidence.get('schema_version') != 1:
        failures.append('Unsupported evidence schema')
    if not clean:
        failures.append('Candidate working tree must be clean; keep generated evidence ignored')
    if evidence.get('candidate_revision') != revision:
        failures.append('Evidence must identify the exact current candidate revision')
    required = FULL_GATES
    if alpha:
        if not re.fullmatch(r'0\.1\.0-alpha\.[1-9][0-9]*', version):
            failures.append('Alpha publication requires a 0.1.0-alpha.N version')
        if evidence.get('release_kind') != 'alpha' or evidence.get('scope') != scope:
            failures.append('Alpha evidence must record the exact publication scope and deferrals')
        if publishable != set(scope['packages']):
            failures.append('Cargo publication flags must match the explicit release scope')
        required = ALPHA_GATES | {
            'live_' + name.removeprefix('channelkit-') for name in scope['packages']
            if name not in ('channelkit', 'channelkit-web')}
    elif '-' in version or evidence.get('release_kind', 'full') != 'full':
        failures.append('The full release gate cannot accept prerelease evidence')
    for gate in sorted(required):
        proof = evidence.get('gates', {}).get(gate, {})
        if proof.get('status') != 'passed' or not proof.get('artifact'):
            failures.append(f'{gate}: {proof.get("reason", "candidate evidence missing")}')
    return failures


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--alpha', action='store_true')
    args = parser.parse_args()
    path = ROOT / 'release/evidence.json'
    if not path.is_file():
        raise SystemExit('Release blocked: release/evidence.json is required; no live evidence is implied by local checks')
    evidence = json.loads(path.read_text())
    revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
    clean = not subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT).strip()
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']
    publishable = {name for name in LIBRARIES if tomllib.loads(
        (ROOT / f'crates/{name}/Cargo.toml').read_text())['package'].get('publish') is not False}
    failures = validate(evidence, revision, clean, version, load_scope(), publishable, args.alpha)
    if subprocess.check_output(['git', 'rev-parse', 'origin/main'], cwd=ROOT, text=True).strip() != revision:
        failures.append('Release candidate must equal the validated origin/main revision')
    if failures:
        raise SystemExit('Release blocked:\n' + '\n'.join(failures))
    print(f'Exact-candidate {"alpha" if args.alpha else "full"} release prerequisites PASS; publication is a separate explicit step')


if __name__ == '__main__':
    main()
