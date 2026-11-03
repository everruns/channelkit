#!/usr/bin/env python3
"""Assemble the four tested platform artifacts into immutable registry distributions."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tarfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
TARGETS = ('darwin-arm64', 'darwin-x64', 'linux-x64-gnu', 'win32-x64-msvc')


def assemble(root=ROOT):
    out = root / 'target/native-distributions'
    version = tomllib.loads((root / 'Cargo.toml').read_text())['workspace']['package']['version']
    npm = json.loads((root / 'bindings/node/package.json').read_text())
    if npm['name'] != '@everruns/channelkit' or npm['version'] != version:
        raise ValueError('binding package/version mismatch')
    python_version = version.replace('-alpha.', 'a')
    wheels = list(out.glob('*.whl'))
    tags = ('macosx_11_0_arm64', 'macosx_11_0_x86_64', 'manylinux_2_35_x86_64', 'win_amd64')
    if sorted(w.name for w in wheels) != sorted(f'channelkit-{python_version}-cp310-abi3-{tag}.whl' for tag in tags):
        raise ValueError('four exact supported ABI3 wheels are required')
    for wheel in wheels:
        with zipfile.ZipFile(wheel) as archive:
            names = archive.namelist()
            for name in ('__init__.py', '__init__.pyi', 'py.typed'):
                if f'channelkit/{name}' not in names:
                    raise ValueError('wheel is missing its public API/type hints')
    if sorted(p.name for p in out.glob('*.node')) != sorted(f'channelkit.{target}.node' for target in TARGETS):
        raise ValueError('four exact native Node binaries are required')
    for target in TARGETS:
        shutil.copyfile(out / f'channelkit.{target}.node', root / f'bindings/node/channelkit.{target}.node')
    npm_out, pypi_out = out / 'npm', out / 'pypi'
    npm_out.mkdir()
    pypi_out.mkdir()
    subprocess.run(['npm.cmd' if __import__('os').name == 'nt' else 'npm', 'pack', './bindings/node',
                    '--pack-destination', str(npm_out)], cwd=root, check=True)
    tarball, = npm_out.glob('*.tgz')
    with tarfile.open(tarball) as archive:
        names = set(archive.getnames())
        expected = {f'package/{name}' for name in ('index.cjs','index.d.ts','package.json','README.md','LICENSE','THIRD_PARTY_NOTICES.txt')}
        expected.update(f'package/channelkit.{target}.node' for target in TARGETS)
        if names != expected:
            raise ValueError('unexpected npm archive inventory')
    for wheel in wheels:
        wheel.rename(pypi_out / wheel.name)
    for binary in out.glob('*.node'):
        binary.unlink()
    files = []
    for path in sorted(out.glob('*/*')):
        files.append(dict(path=str(path.relative_to(out)), bytes=path.stat().st_size,
                          sha256=hashlib.sha256(path.read_bytes()).hexdigest()))
    revision = subprocess.check_output(['git','rev-parse','HEAD'], cwd=root, text=True).strip()
    (out / 'manifest.json').write_text(json.dumps(dict(schema_version=1, revision=revision,
        rust_version=version, python_version=python_version, files=files), indent=2)+'\n')
    print('Four ABI3 wheels and four-platform npm package assembled and inventoried')


if __name__ == '__main__':
    assemble()
