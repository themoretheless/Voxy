"""Validation of the photoreal hairstyle preset library and its documentation."""
from __future__ import annotations

import json
import math
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCHEMA_PATH = ROOT / "assets/characters/hair-controls.json"
PRESETS_DIR = ROOT / "assets/characters/hair-presets"
LABELS_PATH = ROOT / "tools/hair-constructor/preset-labels.json"
README_PATH = PRESETS_DIR / "README.md"

EXPECTED_KEYS = [
    "style",
    "length_m",
    "density",
    "volume_lift",
    "layering",
    "parting",
    "parting_depth",
    "part_width",
    "hairline_height",
    "temple_recession",
    "widow_peak",
    "hairline_irregularity",
    "baby_hair_strength",
    "baby_hair_length_m",
    "fringe_length_m",
    "fringe_width_m",
    "fringe_side_sweep",
    "wave_amplitude_m",
    "wave_frequency",
    "curl_radius_m",
    "curl_tightness",
    "frizz",
    "flyaways",
    "clump_strength",
    "clump_size",
    "tie_style",
    "tie_height",
    "tie_tightness",
    "tie_hold",
    "wrap_band_darkness",
    "strand_thickness_mm",
    "eumelanin",
    "pheomelanin",
    "gray",
    "roughness",
    "cuticle",
    "ao_strength",
    "self_shadow_strength",
    "tip_eumelanin_delta",
    "tip_pheomelanin_delta",
    "tip_gray_delta",
    "highlight_strength",
    "highlight_frequency",
    "lowlight_strength",
    "color_variation",
]

EXPECTED_ENUMS = {
    "style": [
        "short-layered",
        "straight",
        "sleek-long",
        "soft-waves",
        "beach-waves",
        "bob",
        "lob",
        "pixie",
        "curly",
        "coily",
        "afro",
        "side-swept-bangs",
        "long-layered",
        "high-ponytail",
        "low-ponytail",
        "bun",
        "low-bun",
        "half-up",
        "twin-tails",
        "braid",
        "braided-crown",
        "fishtail-braid",
        "space-buns",
        "french-braid",
        "dutch-braid",
        "braided-bun",
        "half-up-bun",
        "chignon",
        "bubble-ponytail",
        "braided-half-up",
        "loose-tendrils",
        "wolf-cut",
        "fishtail-crown",
    ],
    "parting": ["none", "center", "left", "right"],
    "tie_style": [
        "auto",
        "none",
        "ponytail",
        "high-ponytail",
        "low-ponytail",
        "bun",
        "low-bun",
        "half-up",
        "twin-tails",
        "braid",
        "braided-crown",
        "fishtail-braid",
        "space-buns",
        "french-braid",
        "dutch-braid",
        "braided-bun",
        "half-up-bun",
        "chignon",
        "bubble-ponytail",
        "braided-half-up",
        "loose-tendrils",
        "fishtail-crown",
    ],
}

EXPECTED_DEFAULTS = {
    "style": "short-layered",
    "length_m": 0.30,
    "density": 1.0,
    "volume_lift": 0.0,
    "layering": 0.30,
    "parting": "none",
    "parting_depth": 0.5,
    "part_width": 0.5,
    "hairline_height": 0.5,
    "temple_recession": 0.5,
    "widow_peak": 0.5,
    "hairline_irregularity": 0.0,
    "baby_hair_strength": 0.0,
    "baby_hair_length_m": 0.026,
    "fringe_length_m": 0.05,
    "fringe_width_m": 0.08,
    "fringe_side_sweep": 0.0,
    "wave_amplitude_m": 0.0,
    "wave_frequency": 0.0,
    "curl_radius_m": 0.010,
    "curl_tightness": 0.0,
    "frizz": 0.0,
    "flyaways": 0.0,
    "clump_strength": 0.0,
    "clump_size": 0.5,
    "tie_style": "auto",
    "tie_height": 0.75,
    "tie_tightness": 0.70,
    "tie_hold": 0.90,
    "wrap_band_darkness": 0.35,
    "strand_thickness_mm": 0.08,
    "eumelanin": 0.80,
    "pheomelanin": 0.20,
    "gray": 0.0,
    "roughness": 0.35,
    "cuticle": 0.50,
    "ao_strength": 1.0,
    "self_shadow_strength": 1.0,
    "tip_eumelanin_delta": 0.0,
    "tip_pheomelanin_delta": 0.0,
    "tip_gray_delta": 0.0,
    "highlight_strength": 0.0,
    "highlight_frequency": 2.0,
    "lowlight_strength": 0.0,
    "color_variation": 0.0,
}

REQUIRED_STYLES = {
    "sleek-long",
    "soft-waves",
    "beach-waves",
    "bob",
    "lob",
    "pixie",
    "curly",
    "afro",
    "side-swept-bangs",
    "high-ponytail",
    "low-bun",
    "half-up",
    "twin-tails",
    "braid",
    "braided-crown",
    "fishtail-braid",
    "space-buns",
    "french-braid",
    "dutch-braid",
    "braided-bun",
    "half-up-bun",
    "chignon",
    "long-layered",
    "bubble-ponytail",
    "braided-half-up",
    "loose-tendrils",
    "wolf-cut",
    "fishtail-crown",
}

TIED_STYLES = {
    "high-ponytail",
    "low-ponytail",
    "bun",
    "low-bun",
    "half-up",
    "twin-tails",
    "braid",
    "braided-crown",
    "fishtail-braid",
    "space-buns",
    "french-braid",
    "dutch-braid",
    "braided-bun",
    "half-up-bun",
    "chignon",
    "bubble-ponytail",
    "braided-half-up",
    "loose-tendrils",
    "fishtail-crown",
}


def load() -> tuple[list[dict], dict[str, dict], dict[str, dict[str, str]]]:
    schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
    controls = {entry["key"]: entry for entry in schema}
    presets = {}
    for path in sorted(PRESETS_DIR.glob("*.json")):
        presets[path.stem] = json.loads(path.read_text(encoding="utf-8"))
    labels = json.loads(LABELS_PATH.read_text(encoding="utf-8"))
    return schema, presets, labels


class SchemaContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.schema, cls.presets, cls.labels = load()
        cls.controls = {entry["key"]: entry for entry in cls.schema}

    def test_control_keys_groups_and_order(self):
        self.assertEqual([entry["key"] for entry in self.schema], EXPECTED_KEYS)
        groups = []
        for entry in self.schema:
            self.assertTrue(entry["group"].strip(), entry["key"])
            self.assertTrue(entry["label"].strip(), entry["key"])
            if entry.get("kind", "number") == "number":
                self.assertIsInstance(entry["unit"], str, entry["key"])
            if entry["group"] not in groups:
                groups.append(entry["group"])
        self.assertEqual(
            groups,
            [
                "Причёска",
                "Линия роста и пробор",
                "Чёлка",
                "Текстура",
                "Причёски с завязкой",
                "Волос",
                "Свет и цвет",
            ],
        )
        self.assertGreaterEqual(len(groups), 7)

    def test_enum_controls_match_contract(self):
        for key, options in EXPECTED_ENUMS.items():
            entry = self.controls[key]
            self.assertEqual(entry.get("kind"), "enum", key)
            self.assertEqual(entry["options"], options, key)
            self.assertIn(entry["default"], options, key)
            for absent in ("min", "max", "step"):
                self.assertNotIn(absent, entry, f"{key} enum must not carry {absent}")
        for key, entry in self.controls.items():
            if key not in EXPECTED_ENUMS:
                self.assertEqual(entry.get("kind", "number"), "number", key)

    def test_numeric_controls_ranges_defaults_and_steps(self):
        for key, default in EXPECTED_DEFAULTS.items():
            entry = self.controls[key]
            self.assertAlmostEqual(entry["default"], default, msg=key)
            if key in EXPECTED_ENUMS:
                continue
            self.assertIsInstance(entry["default"], (int, float), key)
            self.assertNotIsInstance(entry["default"], bool, key)
            self.assertLessEqual(entry["min"], entry["default"], key)
            self.assertLessEqual(entry["default"], entry["max"], key)
            self.assertGreater(entry["step"], 0, key)
            self.assertTrue(math.isfinite(entry["min"]) and math.isfinite(entry["max"]))
            # Defaults and typical ranges are sane for a 1.64 m character.
            if key.endswith("_m"):
                self.assertLessEqual(entry["max"], 1.0, key)
        for key in EXPECTED_DEFAULTS:
            self.assertIn(key, self.controls)
        self.assertNotIn("unit", self.controls["style"])
        self.assertEqual(self.controls["length_m"]["unit"], "m")
        self.assertEqual(self.controls["strand_thickness_mm"]["unit"], "mm")

    def test_schema_group_sizes(self):
        counts: dict[str, int] = {}
        for entry in self.schema:
            counts[entry["group"]] = counts.get(entry["group"], 0) + 1
        self.assertEqual(sum(counts.values()), 45)
        self.assertEqual(counts["Причёска"], 5)
        self.assertEqual(counts["Линия роста и пробор"], 9)
        self.assertEqual(counts["Чёлка"], 3)
        self.assertEqual(counts["Текстура"], 8)
        self.assertEqual(counts["Причёски с завязкой"], 5)
        self.assertEqual(counts["Волос"], 6)
        self.assertEqual(counts["Свет и цвет"], 9)


class PresetLibraryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.schema, cls.presets, cls.labels = load()
        cls.controls = {entry["key"]: entry for entry in cls.schema}

    def test_library_size_and_style_coverage(self):
        self.assertGreaterEqual(len(self.presets), 44)
        styles = sorted({preset["style"] for preset in self.presets.values()})
        self.assertGreaterEqual(len(styles), 28)
        self.assertTrue(REQUIRED_STYLES.issubset(styles), sorted(REQUIRED_STYLES - set(styles)))
        for preset_id in (
            "sleek-long",
            "soft-waves",
            "beach-waves",
            "bob",
            "lob",
            "pixie",
            "curly",
            "coily-afro",
            "side-swept-bangs",
            "high-ponytail",
            "low-bun",
            "half-up",
            "twin-tails",
            "braided-crown",
            "braid",
            "fishtail-braid",
            "space-buns",
            "curly-fringe",
            "wavy-bob",
            "afro-puff",
            "long-curtain-bangs",
            "brown-to-blonde-ombre",
            "sun-kissed-balayage",
            "auburn-highlights",
            "platinum-roots",
            "salt-and-pepper",
            "bob-with-bangs",
            "curly-pixie",
            "long-layers",
            "french-braid",
            "dutch-braid",
            "braided-bun",
            "half-up-bun",
            "chignon",
            "bubble-ponytail",
            "ponytail-wrap",
            "braided-half-up",
            "low-twist",
            "loose-tendrils",
            "wolf-cut",
            "bob-with-curtain-bangs",
            "fishtail-crown",
        ):
            self.assertIn(preset_id, self.presets)
        tied = sorted(style for style in styles if style in TIED_STYLES)
        self.assertGreaterEqual(len(tied), 16)
        self.assertTrue(all(style in self.controls["style"]["options"] for style in styles))

    def test_every_preset_is_a_full_valid_map(self):
        keys = set(EXPECTED_KEYS)
        for preset_id, payload in self.presets.items():
            with self.subTest(preset=preset_id):
                self.assertIsInstance(payload, dict)
                self.assertEqual(set(payload), keys)
                self.assertIn(payload["style"], self.controls["style"]["options"])
                self.assertIn(payload["parting"], self.controls["parting"]["options"])
                self.assertIn(payload["tie_style"], self.controls["tie_style"]["options"])
                for key, value in payload.items():
                    control = self.controls[key]
                    if key in EXPECTED_ENUMS:
                        continue
                    self.assertNotIsInstance(value, bool, key)
                    self.assertIsInstance(value, (int, float), key)
                    self.assertTrue(math.isfinite(value), key)
                    self.assertGreaterEqual(value, control["min"], key)
                    self.assertLessEqual(value, control["max"], key)

    def test_presets_are_unique_and_not_all_defaults(self):
        canonical = {}
        for preset_id, payload in self.presets.items():
            encoded = json.dumps(payload, sort_keys=True, ensure_ascii=False)
            self.assertNotIn(encoded, canonical, f"{preset_id} duplicates {canonical.get(encoded)}")
            canonical[encoded] = preset_id
            changed = [
                key
                for key, value in payload.items()
                if not (
                    (isinstance(value, str) and value == EXPECTED_DEFAULTS[key])
                    or (
                        isinstance(value, (int, float))
                        and abs(value - EXPECTED_DEFAULTS[key]) < 1e-9
                    )
                )
            ]
            self.assertGreaterEqual(len(changed), 2, preset_id)

    def test_minimum_parameter_distance_between_presets(self):
        def vector(payload):
            numeric = []
            enums = []
            for key in EXPECTED_KEYS:
                control = self.controls[key]
                value = payload[key]
                if key in EXPECTED_ENUMS:
                    enums.append(value)
                else:
                    numeric.append((value - control["min"]) / (control["max"] - control["min"]))
            return numeric, enums

        vectors = {preset_id: vector(payload) for preset_id, payload in self.presets.items()}
        ids = sorted(self.presets)
        minimum = 1.0
        minimum_pair = None
        minimum_distinct_style = 1.0
        minimum_distinct_pair = None
        for index, left in enumerate(ids):
            left_numeric, left_enums = vectors[left]
            for right in ids[index + 1 :]:
                right_numeric, right_enums = vectors[right]
                distance = sum(
                    abs(a - b) for a, b in zip(left_numeric, right_numeric)
                ) / len(left_numeric)
                enum_distance = sum(
                    1 for a, b in zip(left_enums, right_enums) if a != b
                ) / len(left_enums)
                combined = distance + enum_distance
                if combined < minimum:
                    minimum = combined
                    minimum_pair = (left, right)
                if self.presets[left]["style"] != self.presets[right]["style"] and combined < minimum_distinct_style:
                    minimum_distinct_style = combined
                    minimum_distinct_pair = (left, right)
        self.assertIsNotNone(minimum_pair)
        self.assertGreaterEqual(
            minimum,
            0.015,
            f"parameter distance too small between {minimum_pair}: {minimum}",
        )
        self.assertIsNotNone(minimum_distinct_pair)
        self.assertGreaterEqual(
            minimum_distinct_style,
            0.15,
            f"distinct styles too close in parameter space: {minimum_distinct_pair}: {minimum_distinct_style}",
        )

    def test_style_ranges_cover_short_medium_long_and_tied(self):
        by_style = {}
        for preset_id, payload in self.presets.items():
            by_style.setdefault(payload["style"], []).append((preset_id, payload))
        lengths = [payload["length_m"] for payload in self.presets.values()]
        self.assertLessEqual(min(lengths), 0.12)
        self.assertGreaterEqual(max(lengths), 0.55)
        for style in (
            "high-ponytail",
            "low-bun",
            "twin-tails",
            "half-up",
            "braid",
            "braided-crown",
            "fishtail-braid",
            "space-buns",
            "french-braid",
            "dutch-braid",
            "braided-bun",
            "half-up-bun",
            "chignon",
            "bubble-ponytail",
            "braided-half-up",
            "loose-tendrils",
            "fishtail-crown",
        ):
            self.assertIn(style, by_style, style)
            for preset_id, payload in by_style[style]:
                self.assertGreaterEqual(payload["tie_hold"], 0.80, preset_id)
        # Wavy and curly presets really enable their signature controls.
        for preset_id in ("soft-waves", "beach-waves"):
            self.assertGreater(self.presets[preset_id]["wave_amplitude_m"], 0.0, preset_id)
            self.assertGreater(self.presets[preset_id]["wave_frequency"], 0.0, preset_id)
        self.assertGreater(self.presets["curly"]["curl_tightness"], 0.0)
        self.assertGreater(self.presets["coily-afro"]["frizz"], 0.3)
        self.assertGreaterEqual(self.presets["coily-afro"]["volume_lift"], 0.4)
        # Fringe presets set a real fringe; sleek/bob/lob/tied variants have none or a short one.
        self.assertGreaterEqual(self.presets["side-swept-bangs"]["fringe_length_m"], 0.10)
        self.assertGreater(self.presets["side-swept-bangs"]["fringe_side_sweep"], 0.5)
        self.assertGreaterEqual(self.presets["bob"]["fringe_length_m"], 0.05)

    def test_pigment_variants_share_canonical_geometry_and_differ_in_colour(self):
        variants = ["platinum-blonde", "copper-red", "jet-black", "silver-gray"]
        for preset_id in variants:
            payload = self.presets[preset_id]
            self.assertEqual(payload["style"], "short-layered", preset_id)
            changed = [
                key
                for key in payload
                if key not in ("eumelanin", "pheomelanin", "gray", "roughness", "cuticle")
                and payload[key] != EXPECTED_DEFAULTS[key]
            ]
            self.assertEqual(changed, [], f"{preset_id} changes geometry: {changed}")
        eum = [self.presets[item]["eumelanin"] for item in variants]
        self.assertGreaterEqual(max(eum) - min(eum), 0.8)
        self.assertGreaterEqual(self.presets["silver-gray"]["gray"], 0.8)
        self.assertGreaterEqual(self.presets["copper-red"]["pheomelanin"], 0.8)
        self.assertLessEqual(self.presets["platinum-blonde"]["eumelanin"], 0.15)
        self.assertGreaterEqual(self.presets["jet-black"]["eumelanin"], 0.95)


class DocumentationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.schema, cls.presets, cls.labels = load()
        cls.readme = README_PATH.read_text(encoding="utf-8")

    def test_labels_cover_every_preset_and_are_well_formed(self):
        self.assertEqual(set(self.labels), set(self.presets))
        titles = [meta["title"] for meta in self.labels.values()]
        self.assertEqual(len(titles), len(set(titles)))
        for preset_id, meta in self.labels.items():
            with self.subTest(preset=preset_id):
                self.assertTrue(meta["title"].strip())
                self.assertTrue(meta["description"].strip())
                self.assertGreaterEqual(len(meta["description"]), 20)
                self.assertNotEqual(meta["title"], preset_id)

    def test_readme_table_matches_presets_and_labels(self):
        rows = {}
        for line in self.readme.splitlines():
            match = re.match(
                r"^\| `([a-z0-9_-]+)\.json` \| ([^|]+) \| `([a-z-]+)` \| ([0-9.]+) \| [^|]+ \| ([^|]+) \|$",
                line,
            )
            if match:
                preset_id, title, style, length, keys = match.groups()
                rows[preset_id] = (title.strip(), style, float(length), keys.strip())
        self.assertEqual(set(rows), set(self.presets))
        token_keys = {
            "density": "density",
            "volume_lift": "volume_lift",
            "layering": "layering",
            "frizz": "frizz",
            "flyaways": "flyaways",
            "clump": "clump_strength",
            "clump_size": "clump_size",
            "tie_height": "tie_height",
            "tie_tightness": "tie_tightness",
            "tie_hold": "tie_hold",
            "roughness": "roughness",
            "cuticle": "cuticle",
            "eum": "eumelanin",
            "pheo": "pheomelanin",
            "gray": "gray",
            "roughness": "roughness",
            "cuticle": "cuticle",
            "ao_strength": "ao_strength",
            "tip_eumelanin_delta": "tip_eumelanin_delta",
            "tip_pheomelanin_delta": "tip_pheomelanin_delta",
            "tip_gray_delta": "tip_gray_delta",
            "highlight_strength": "highlight_strength",
            "highlight_frequency": "highlight_frequency",
            "lowlight_strength": "lowlight_strength",
            "color_variation": "color_variation",
            "baby_hair_strength": "baby_hair_strength",
            "baby_hair_length_m": "baby_hair_length_m",
            "wrap_band_darkness": "wrap_band_darkness",
            "part_width": "part_width",
            "widow_peak": "widow_peak",
            "hairline_irregularity": "hairline_irregularity",
            "self_shadow_strength": "self_shadow_strength",
        }
        for preset_id, payload in self.presets.items():
            title, style, length, keys = rows[preset_id]
            with self.subTest(preset=preset_id):
                self.assertEqual(title, self.labels[preset_id]["title"])
                self.assertEqual(style, payload["style"])
                self.assertAlmostEqual(length, payload["length_m"], places=2)
                self.assertIn(f"style={payload['style']}, length={length:g} м", keys)
                for token, key in token_keys.items():
                    for value in re.findall(rf"(?<![a-z_]){token}=(-?[0-9.]+)", keys):
                        self.assertAlmostEqual(
                            float(value),
                            payload[key],
                            places=3,
                            msg=f"{preset_id}: README {token}={value} != preset {key}={payload[key]}",
                        )
                if payload["parting"] != "none":
                    self.assertIn(f"parting={payload['parting']}", keys)
                if payload["fringe_length_m"] > 0:
                    self.assertIn(f"fringe_length={payload['fringe_length_m']:g} м", keys)
                if payload["wave_amplitude_m"] > 0:
                    self.assertIn(f"wave={payload['wave_amplitude_m']:g} м", keys)
        self.assertIn("hair-controls.json", self.readme)
        self.assertIn(f"{len(self.presets)} пресетов", self.readme)
        self.assertIn("29 архетипов", self.readme)
        self.assertIn("доступны 33", self.readme)
        for control in (
            "part_width",
            "widow_peak",
            "hairline_irregularity",
            "self_shadow_strength",
        ):
            self.assertIn(control, self.readme)
        self.assertIn("walk", self.readme)
        self.assertIn("jog", self.readme)
        # Round-29 material controls are live via the composed shader; the
        # presets README must describe that instead of the round-28 caveat.
        self.assertIn("живые", self.readme)
        self.assertIn("hair_material_shader", self.readme)
        self.assertIn("ao_strength", self.readme)
        self.assertIn("color.a", self.readme)
        self.assertNotIn("не потребляет", self.readme)
        self.assertNotIn("различаются цветом, шероховатостью и кутикулой", self.readme)

    def test_constructor_docs_cover_usage_and_limits(self):
        path = ROOT / "docs/hair-constructor.md"
        self.assertTrue(path.is_file())
        text = path.read_text(encoding="utf-8")
        for needle in (
            "tools/hair-constructor/server.py",
            "hair_constructor",
            "8792",
            "assets/characters/hair-controls.json",
            "assets/characters/hair-presets",
            "with_hair_parameter_file",
            "render_hair_gallery.py",
            "tools.test_hair_constructor",
            "Ограничения",
            "loopback",
            "262144",
            "атомарно",
        ):
            self.assertIn(needle, text)
        self.assertIn("face-constructor.md", text)

    def test_readme_links_and_commands_exist(self):
        for path in (
            "tools/hair-constructor",
            "crates/voxy_app/examples/hair_gallery.rs",
            "tools/render_hair_gallery.py",
            "tools/test_hair_presets.py",
            "tools/test_hair_constructor.py",
            "tools/hair-constructor/preset-labels.json",
            "assets/characters/hair-controls.json",
        ):
            self.assertTrue((ROOT / path).exists(), path)
        self.assertIn("server.py", self.readme)
        self.assertIn("hair_constructor", self.readme)
        self.assertIn("render_hair_gallery.py", self.readme)


if __name__ == "__main__":
    unittest.main()
