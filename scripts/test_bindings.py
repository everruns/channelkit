#!/usr/bin/env python3
"""Test a real npm tarball from a clean consumer, on Windows as well as Unix."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def test_node(archive=None):
    npm = 'npm.cmd' if os.name == 'nt' else 'npm'
    with tempfile.TemporaryDirectory(prefix='channelkit-consumer-') as directory:
        work = Path(directory)
        if archive is None:
            subprocess.run([npm, 'pack', './bindings/node', '--pack-destination', str(work)], cwd=ROOT, check=True)
            archive, = work.glob('*.tgz')
        subprocess.run([npm, 'install', '--ignore-scripts', '--no-audit', '--no-fund',
                        '--no-package-lock', str(Path(archive).resolve())], cwd=work, check=True)
        env = dict(os.environ, CHANNELKIT_NODE_PACKAGE=str(work / 'node_modules/@everruns/channelkit'))
        subprocess.run(['node', '--test', *map(str, sorted((ROOT/'bindings/node/tests').glob('*.test.cjs')))],
                       cwd=work, env=env, check=True)
        # Verify Node's static CJS named-export detection also supports ESM consumers.
        subprocess.run(['node','--input-type=module','-e',
            'import {Slack,splitText} from "@everruns/channelkit"; if(typeof Slack!=="function" || splitText("🦀x",1).length!==2) process.exit(1);'],
            cwd=work, check=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--archive', type=Path)
    args = parser.parse_args()
    test_node(args.archive)
