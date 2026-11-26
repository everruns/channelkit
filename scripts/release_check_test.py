import copy
import json
from pathlib import Path
import tempfile
import tomllib
import unittest
from release_check import ALPHA_GATES, FULL_GATES, validate
from release_scope import load_scope


class ReleaseChecks(unittest.TestCase):
    def test_agentmail_release_requires_explicit_scope_and_live_evidence(self):
        root = Path(__file__).resolve().parents[1]
        scope = load_scope(root)
        self.assertNotIn('channelkit-agentmail', scope['deferred'])
        self.assertIn('channelkit-agentmail', scope['packages'])
        manifest = tomllib.loads((root / 'crates/channelkit-agentmail/Cargo.toml').read_text())
        self.assertIsNot(manifest['package'].get('publish'), False)
        self.assertIn('agentmail_provider_origin_e2e', FULL_GATES)
        evidence = copy.deepcopy(self.evidence)
        del evidence['gates']['live_agentmail']
        self.assertTrue(self.check(evidence=evidence))

    def setUp(self):
        self.scope = load_scope()
        self.packages = set(self.scope['packages'])
        gates = ALPHA_GATES | {'live_' + name.removeprefix('channelkit-')
                              for name in self.packages - {'channelkit', 'channelkit-web'}}
        self.evidence = dict(schema_version=1, candidate_revision='a' * 40,
                             release_kind='alpha', scope=self.scope,
                             gates={gate: {'status': 'passed', 'artifact': 'sanitized-evidence'}
                                    for gate in gates})

    def check(self, **kwargs):
        args = dict(evidence=self.evidence, revision='a' * 40, clean=True,
                    version='0.1.0-alpha.1', scope=self.scope,
                    publishable=self.packages, alpha=True)
        args.update(kwargs)
        return validate(**args)

    def test_alpha_requires_every_scoped_gate_and_exact_source(self):
        self.assertEqual(self.check(), [])
        for gate in self.evidence['gates']:
            evidence = copy.deepcopy(self.evidence)
            evidence['gates'][gate]['status'] = 'blocked'
            self.assertTrue(self.check(evidence=evidence), gate)
            evidence['gates'][gate] = {'status': 'passed'}
            self.assertTrue(self.check(evidence=evidence), gate)
        for arguments in ({'clean': False}, {'revision': 'b' * 40},
                          {'version': '0.1.0'}, {'version': '0.1.0-beta.1'},
                          {'publishable': self.packages | {'channelkit-teams'}}):
            self.assertTrue(self.check(**arguments), arguments)
        evidence = copy.deepcopy(self.evidence)
        evidence['scope']['deferred']['channelkit-x'] = 'changed'
        self.assertTrue(self.check(evidence=evidence))

    def test_alpha_never_satisfies_full_release_gate(self):
        self.assertTrue(self.check(alpha=False))
        evidence = dict(schema_version=1, candidate_revision='a' * 40,
                        release_kind='full', gates={gate: {'status': 'passed', 'artifact': 'proof'}
                                                   for gate in FULL_GATES})
        self.assertEqual(self.check(evidence=evidence, version='0.1.0', alpha=False), [])
        del evidence['gates']['teams_provider_origin_e2e']
        self.assertTrue(self.check(evidence=evidence, version='0.1.0', alpha=False))

    def test_scope_cannot_silently_drop_or_add_a_library(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'release').mkdir()
            path = root / 'release/scope.json'
            path.write_text(json.dumps(self.scope))
            self.assertEqual(load_scope(root), self.scope)
            for scope in (dict(self.scope, packages=['channelkit']),
                          dict(self.scope, packages=self.scope['packages'] + ['channelkit']),
                          dict(self.scope, deferred={}),
                          dict(self.scope, channel='stable')):
                path.write_text(json.dumps(scope))
                with self.assertRaises(ValueError):
                    load_scope(root)
