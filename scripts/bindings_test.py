import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from build_bindings import node_target
from binding_distributions import assemble, validate_npm_version
from publish_bindings import verify


class Bindings(unittest.TestCase):
    def test_node_only_alpha_release_keeps_rust_compatibility(self):
        package=dict(name='@everruns/channelkit',version='0.1.0-alpha.3')
        self.assertEqual(validate_npm_version('0.1.0-alpha.1',package),'0.1.0-alpha.3')
        for version in ['0.1.0-alpha.0','0.1.0-alpha.02','0.2.0-alpha.2','0.1.0','0.1.0-beta.2']:
            with self.subTest(version=version), self.assertRaisesRegex(ValueError,'package/version'):
                validate_npm_version('0.1.0-alpha.1',dict(package,version=version))
        with self.assertRaisesRegex(ValueError,'package/version'):
            validate_npm_version('0.1.0-alpha.1',dict(package,name='channelkit'))

    def test_explicit_binary_platforms(self):
        for system,arch,target in [('Darwin','arm64','darwin-arm64'),('Darwin','x86_64','darwin-x64'),
                                   ('Linux','x86_64','linux-x64-gnu'),('Windows','AMD64','win32-x64-msvc')]:
            self.assertEqual(node_target(system,arch),target)
        with self.assertRaises(ValueError):
            node_target('Linux','aarch64')

    def test_incomplete_artifacts_cannot_assemble(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)
            (root/'bindings/node').mkdir(parents=True)
            (root/'Cargo.toml').write_text('[workspace.package]\nversion="0.1.0-alpha.1"\n')
            (root/'bindings/node/package.json').write_text(json.dumps(dict(name='@everruns/channelkit',version='0.1.0-alpha.1')))
            with self.assertRaisesRegex(ValueError,'four exact'):
                assemble(root)
            (root/'bindings/node/package.json').write_text('{}')
            with self.assertRaises((ValueError,KeyError)):
                assemble(root)

    def test_publication_requires_exact_main_proof_and_unchanged_bytes(self):
        revision='a'*40
        env=dict(BINDING_BUILD_RUN='123',GITHUB_REPOSITORY='everruns/channelkit',GITHUB_REF='refs/heads/main',GITHUB_SHA=revision)
        build=dict(head_sha=revision,head_branch='main',path='.github/workflows/bindings.yml',
                   status='completed',conclusion='success',repository=dict(full_name='everruns/channelkit'),event='push')
        runs=[dict(headSha=revision,headBranch='main',event='push',status='completed',conclusion='success',databaseId=456)]
        jobs=dict(jobs=[dict(name=f'live ({p})',conclusion='success') for p in ('slack','whatsapp')])
        with tempfile.TemporaryDirectory() as directory, patch.dict(os.environ,env):
            root=Path(directory)
            output=root/'target/native-distributions'
            (output/'pypi').mkdir(parents=True)
            (output/'npm').mkdir()
            files=[]
            for name in ['pypi/a.whl','pypi/b.whl','pypi/c.whl','pypi/d.whl','npm/a.tgz']:
                (output/name).write_bytes(b'tested')
                files.append(dict(path=name,bytes=6,sha256=hashlib.sha256(b'tested').hexdigest()))
            manifest=dict(revision=revision,files=files)
            (output/'manifest.json').write_text(json.dumps(manifest))
            def gh(*args):
                if args[0]=='api': return build
                return jobs if args[1]=='view' else runs
            with patch('publish_bindings.gh',side_effect=gh):
                verify(root)
                for field,value in [('head_sha','b'*40),('head_branch','codex/untrusted'),('path','.github/workflows/other.yml'),('conclusion','failure'),('event','workflow_dispatch')]:
                    before=build[field];build[field]=value
                    with self.assertRaises(ValueError): verify(root)
                    build[field]=before
                jobs['jobs'].pop()
                with self.assertRaisesRegex(ValueError,'live API'): verify(root)
                jobs['jobs'].append(dict(name='live (whatsapp)',conclusion='success'))
                (output/'pypi/a.whl').write_bytes(b'edited')
                with self.assertRaisesRegex(ValueError,'checksum'): verify(root)
                (output/'pypi/a.whl').write_bytes(b'tested')
                (output/'extra').write_bytes(b'extra')
                with self.assertRaisesRegex(ValueError,'unexpected'): verify(root)
                (output/'extra').unlink()
                manifest['files'][0]['path']='../escape'
                (output/'manifest.json').write_text(json.dumps(manifest))
                with self.assertRaisesRegex(ValueError,'invalid distribution path'): verify(root)
            with patch.dict(os.environ,GITHUB_REF='refs/heads/codex/untrusted'):
                with self.assertRaisesRegex(ValueError,'canonical main'): verify(root)
            with patch.dict(os.environ,BINDING_BUILD_RUN='bad;input'):
                with self.assertRaisesRegex(ValueError,'invalid build'): verify(root)
