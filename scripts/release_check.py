#!/usr/bin/env python3
"""Fail closed until the full v0.1 target has exact-candidate evidence."""
from pathlib import Path
import json
import subprocess

ROOT = Path(__file__).resolve().parents[1]
required = {'slack_provider_origin_e2e', 'whatsapp_provider_origin_e2e', 'everruns_candidate_integration', 'target_feature_completion', 'fuzz_and_mutation', 'public_docs', 'main_ci'}
required.update({'teams_provider_origin_e2e', 'linear_provider_origin_e2e', 'web_host_e2e', 'x_provider_origin_e2e', 'discord_provider_origin_e2e', 'github_provider_origin_e2e'})
path = ROOT / 'release/evidence.json'
if not path.is_file():
    raise SystemExit('Release blocked: release/evidence.json is required; no live evidence is implied by local checks')
evidence = json.loads(path.read_text())
failures = []
if evidence.get('schema_version') != 1:
    failures.append('Unsupported evidence schema')
clean = subprocess.run(['git', 'status', '--porcelain'], cwd=ROOT, capture_output=True, text=True)
if clean.returncode != 0 or clean.stdout.strip():
    failures.append('Candidate working tree must be clean; keep generated evidence ignored')
for gate in sorted(required):
    proof = evidence.get('gates', {}).get(gate, {})
    if proof.get('status') != 'passed' or not proof.get('artifact'):
        failures.append(f'{gate}: {proof.get("reason", "candidate evidence missing")}')
revision = subprocess.run(['git', 'rev-parse', 'HEAD'], cwd=ROOT, capture_output=True, text=True)
if revision.returncode != 0 or evidence.get('candidate_revision') != revision.stdout.strip():
    failures.append('Evidence must identify the exact current candidate revision')
if failures:
    raise SystemExit('Release blocked:\n' + '\n'.join(failures))
print('Recorded exact-candidate release prerequisites PASS; publishing is a separate explicit step')
