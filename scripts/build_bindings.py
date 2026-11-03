#!/usr/bin/env python3
"""Build native bindings for the current host; no install-time network/downloads."""
import argparse
import os
from pathlib import Path
import platform
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def node_target(system=None, machine=None):
    system = system or platform.system()
    machine = machine or platform.machine()
    targets = {('Darwin', 'arm64'): 'darwin-arm64', ('Darwin', 'x86_64'): 'darwin-x64',
               ('Linux', 'x86_64'): 'linux-x64-gnu', ('Windows', 'AMD64'): 'win32-x64-msvc'}
    if (system, machine) not in targets:
        raise ValueError('unsupported native binding host')
    return targets[system, machine]


def build_node():
    target = node_target()
    env = dict(os.environ)
    if platform.system() == 'Darwin':
        # Also avoids the old LLVM strip/chained-fixup alignment bug on macOS 27.
        env['MACOSX_DEPLOYMENT_TARGET'] = '11.0'
        env['CARGO_PROFILE_RELEASE_STRIP'] = 'none'
    subprocess.run(['cargo', 'build', '--locked', '--release', '-p', 'channelkit-node'],
                   cwd=ROOT, env=env, check=True)
    filename = ('channelkit_node.dll' if platform.system() == 'Windows' else
                'libchannelkit_node.dylib' if platform.system() == 'Darwin' else 'libchannelkit_node.so')
    source = Path(env.get('CARGO_TARGET_DIR', str(ROOT / 'target'))) / 'release' / filename
    if not source.is_absolute():
        source = ROOT / source
    output = ROOT / f'bindings/node/channelkit.{target}.node'
    shutil.copyfile(source, output)
    print(output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('language', choices=('node',))
    parser.parse_args()
    build_node()
