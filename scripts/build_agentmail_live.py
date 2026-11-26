#!/usr/bin/env python3
"""Compile the opt-in test before credentials enter the live runner environment."""
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
output = subprocess.check_output([
    'cargo', 'test', '--locked', '-p', 'channelkit-agentmail', '--test', 'live',
    '--no-run', '--message-format=json',
], cwd=ROOT, text=True)
artifacts = [item for line in output.splitlines() if line.startswith('{')
             for item in [json.loads(line)] if item.get('executable')
             and Path(item['target']['src_path']) == ROOT / 'crates/channelkit-agentmail/tests/live.rs']
if len(artifacts) != 1:
    raise SystemExit('Expected exactly one AgentMail live-test executable')
shutil.copy2(artifacts[0]['executable'], ROOT / 'target/debug/channelkit-agentmail-live')
print('AgentMail live test compiled without provider credentials')
