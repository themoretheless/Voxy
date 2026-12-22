#!/usr/bin/env python3
"""Compare the live MCP component schema IDs with the reviewed snapshot."""

import argparse
import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SNAPSHOT_PATH = Path(__file__).with_name("component_schema_ids.json")


def load_component_schema_ids(path=SNAPSHOT_PATH):
    ids = json.loads(Path(path).read_text(encoding="utf-8"))
    if not isinstance(ids, list) or not all(isinstance(item, str) for item in ids):
        raise AssertionError(f"{path} must contain a JSON array of schema ID strings")
    if ids != sorted(set(ids)):
        raise AssertionError(f"{path} must contain sorted, unique schema IDs")
    return ids


def component_schema_ids(payload):
    """Extract IDs from component_schemas content or a transported ID list."""
    if isinstance(payload, dict):
        entries = payload["schemas"]
        assert payload["count"] == len(entries), (
            f"component_schemas count {payload['count']} != {len(entries)} entries"
        )
    else:
        entries = payload
    ids = [entry["schema"] if isinstance(entry, dict) else entry for entry in entries]
    assert all(isinstance(item, str) and item for item in ids), ids
    return ids


def compare_component_schema_ids(actual, expected):
    """Return all observable set and multiplicity differences."""
    actual_counts = Counter(actual)
    expected_counts = Counter(expected)
    return {
        "added": sorted(actual_counts.keys() - expected_counts.keys()),
        "removed": sorted(expected_counts.keys() - actual_counts.keys()),
        "duplicates": sorted(item for item, count in actual_counts.items() if count > 1),
    }


def assert_component_schema_snapshot(payload, expected=None):
    actual = component_schema_ids(payload)
    expected = load_component_schema_ids() if expected is None else expected
    differences = compare_component_schema_ids(actual, expected)
    assert not any(differences.values()), (
        "component schema snapshot mismatch: " + json.dumps(differences, sort_keys=True)
    )
    return actual


def capture_component_schema_ids(binary):
    if __package__:
        from .test_voxy_mcp import StdioClient
    else:
        from test_voxy_mcp import StdioClient

    client = StdioClient(binary)
    try:
        client.request("initialize", {"protocolVersion": "2025-11-25"})
        client.send_raw({"jsonrpc": "2.0", "method": "notifications/initialized"})
        ids = component_schema_ids(client.call("component_schemas")["structuredContent"])
        differences = compare_component_schema_ids(ids, sorted(set(ids)))
        assert not differences["duplicates"], differences
        return sorted(ids)
    finally:
        client.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/voxy_mcp")
    parser.add_argument("--write", action="store_true", help="review and replace the canonical snapshot")
    parser.add_argument("--snapshot", type=Path, default=SNAPSHOT_PATH)
    args = parser.parse_args()

    actual = capture_component_schema_ids(args.binary)
    if args.write:
        args.snapshot.write_text(json.dumps(actual, indent=2) + "\n", encoding="utf-8")
        print(f"wrote {len(actual)} sorted component schema IDs to {args.snapshot}")
        return
    assert_component_schema_snapshot(actual, load_component_schema_ids(args.snapshot))
    print(f"component schema snapshot PASS: {len(actual)} IDs")


if __name__ == "__main__":
    main()
