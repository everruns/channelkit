import unittest
from dependency_policy import database_dependencies

def package(name, dependencies=(), version='1.0.0'):
    return dict(name=name, version=version, dependencies=list(dependencies))

class LibraryBoundary(unittest.TestCase):
    def test_example_database_is_not_a_library_dependency(self):
        graph=[package('channelkit'),package('service',['channelkit','rusqlite']),package('rusqlite',['libsqlite3-sys']),package('libsqlite3-sys')]
        self.assertEqual(database_dependencies(graph,['channelkit']),set())
        self.assertEqual(database_dependencies(graph,['service']),{'rusqlite','libsqlite3-sys'})
    def test_direct_transitive_and_cyclic_library_dependencies_fail(self):
        graph=[package('channelkit',['helper']),package('helper',['channelkit','sqlx-sqlite']),package('sqlx-sqlite')]
        self.assertEqual(database_dependencies(graph,['channelkit']),{'sqlx-sqlite'})
    def test_versions_are_resolved_by_locked_identity(self):
        graph=[package('channelkit',['helper 1.0.0']),package('helper'),package('helper',['rusqlite'],'2.0.0'),package('rusqlite')]
        self.assertEqual(database_dependencies(graph,['channelkit']),set())
        graph[0]['dependencies']=['helper 2.0.0']
        self.assertEqual(database_dependencies(graph,['channelkit']),{'rusqlite'})
    def test_missing_dependency_fails_closed(self):
        with self.assertRaises(ValueError):
            database_dependencies([package('channelkit',['missing'])],['channelkit'])
        with self.assertRaises(ValueError):
            database_dependencies([package('unrelated')],['channelkit'])
