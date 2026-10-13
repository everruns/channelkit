#!/usr/bin/env python3
"""Compile/run a disposable check against an existing Everruns source checkout."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
source = Path(sys.argv[1] if len(sys.argv) > 1 else os.environ.get('EVERRUNS_SOURCE_ROOT', ROOT.parent / 'everruns')).resolve()
contracts = source / 'crates/contracts'
if not (contracts / 'Cargo.toml').is_file():
    raise SystemExit('Everruns contracts source missing; supply checkout path')
with tempfile.TemporaryDirectory(prefix='channelkit-everruns-') as temporary:
    consumer = Path(temporary)
    (consumer / 'src').mkdir()
    (consumer / 'Cargo.toml').write_text('[package]\nname = "channelkit-everruns-check"\nversion = "0.0.0"\nedition = "2024"\n[dependencies]\nchannelkit = { path = ' + json.dumps(str(ROOT / 'crates/channelkit')) + ' }\neverruns-contracts = { path = ' + json.dumps(str(contracts)) + ', default-features = false, features = ["runtime"] }\nserde_json = "1"\n')
    (consumer / 'src/main.rs').write_bytes((ROOT / 'examples/everruns-bridge/main.rs').read_bytes())
    env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / 'target/everruns-consumer'))
    subprocess.run(['cargo', 'run', '--manifest-path', str(consumer / 'Cargo.toml')], env=env, check=True)
print('Disposable Everruns contract consumer PASS; adopter checkout unchanged')
