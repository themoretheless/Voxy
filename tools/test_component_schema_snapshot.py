#!/usr/bin/env python3
"""Negative tests for the MCP component schema snapshot comparison."""

import unittest

from tools.component_schema_snapshot import (
    assert_component_schema_snapshot,
    compare_component_schema_ids,
)


class ComponentSchemaSnapshotTests(unittest.TestCase):
    expected = ["game.alpha.v1", "game.beta.v1"]

    def assert_difference(self, actual, kind, changed):
        differences = compare_component_schema_ids(actual, self.expected)
        self.assertEqual(differences[kind], changed)
        with self.assertRaisesRegex(AssertionError, kind):
            assert_component_schema_snapshot(actual, self.expected)

    def test_matching_ids_pass(self):
        actual = list(reversed(self.expected))
        self.assertEqual(assert_component_schema_snapshot(actual, self.expected), actual)

    def test_removed_id_fails(self):
        self.assert_difference(["game.alpha.v1"], "removed", ["game.beta.v1"])

    def test_added_id_fails(self):
        self.assert_difference(
            ["game.alpha.v1", "game.beta.v1", "game.gamma.v1"],
            "added",
            ["game.gamma.v1"],
        )

    def test_one_for_one_replacement_at_unchanged_count_fails(self):
        differences = compare_component_schema_ids(
            ["game.alpha.v1", "game.gamma.v1"], self.expected
        )
        self.assertEqual(differences["added"], ["game.gamma.v1"])
        self.assertEqual(differences["removed"], ["game.beta.v1"])
        with self.assertRaisesRegex(AssertionError, "added.*removed"):
            assert_component_schema_snapshot(
                ["game.alpha.v1", "game.gamma.v1"], self.expected
            )

    def test_duplicate_id_fails(self):
        self.assert_difference(
            ["game.alpha.v1", "game.beta.v1", "game.beta.v1"],
            "duplicates",
            ["game.beta.v1"],
        )


if __name__ == "__main__":
    unittest.main()
