"""Small offline regression checks for the RaD catalog migration."""

import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import cycle_ops
import live_catalog
import structured_recomb
import zt_sym_block_build


class LiveCatalogTests(unittest.TestCase):
    def setUp(self):
        checkout = tempfile.TemporaryDirectory()
        self.addCleanup(checkout.cleanup)
        self.data = Path(checkout.name).resolve() / "data"
        self.catalog = self.data / "live-catalog/rank-catalog.json"
        self.catalog.parent.mkdir(parents=True)
        env = patch.dict(os.environ, MACHINA_VISUALIS_ROOT=checkout.name)
        env.start()
        self.addCleanup(env.stop)

    def test_retired_publication_paths(self):
        topic = Path(__file__).resolve().parents[1]
        for path in (topic / "SCORECARD.md", topic / "rank-catalog.json", topic / "code/build_scorecard.py",
                     topic / "runs/ats-catalog-imports/results", topic.parent / ".github/workflows/update-scorecard.yml"):
            self.assertFalse(path.exists(), f"Publish live records in hipotures/machina-visualis, not {path}")

    def test_catalog_and_seed_paths(self):
        for rel in ("schemes/example.scheme.txt", "../rank-bounds/example.scheme.txt"):
            with self.subTest(path=rel), patch.object(cycle_ops, "RESULTS_DIR", self.data / "absent"):
                seed = (self.catalog.parent / rel).resolve()
                seed.parent.mkdir(exist_ok=True)
                seed.touch()
                record = {"rank": 18, "ring": "Z_T", "path": rel}
                cell = {"best_overall": record, "best_zt": record}
                self.catalog.write_text(json.dumps({"formats": {"sg": {"3": cell}}}))
                self.assertEqual(cycle_ops.load_current_best()["sg3"]["best_rank"], 18)
                self.assertEqual(cycle_ops._zt_record("sg3", 19), 18)
                self.assertEqual(zt_sym_block_build.load_catalog_zt_path("sg", 3), seed)
                self.assertEqual(cycle_ops._resolve_result_src("sg3", 18), f"$MV_DATA/{seed.relative_to(self.data)}")

    def test_integer_overall_winner_without_separate_integer_slot(self):
        record = {"rank": 15, "ring": "Z"}
        cell = {"best_overall": record, "best_zt": None, "naive": 24}
        self.catalog.write_text(json.dumps({"formats": {"kt": {"4": cell}}}))
        with patch.object(structured_recomb.UR, "load_perminov_rank_table", return_value={}):
            oracle = structured_recomb.RankOracle("Z")
        self.assertEqual(oracle.ours_records["kt", 4]["Z"], 15)
        self.assertIsNone(oracle.ours_records["kt", 4]["ZT"])
        with patch.object(cycle_ops, "RESULTS_DIR", self.data / "absent"):
            self.assertEqual(cycle_ops._zt_record("kt4", 24), 24)

    def test_missing_or_empty_catalog_stops_comparisons(self):
        with self.assertRaisesRegex(FileNotFoundError, "MACHINA_VISUALIS_ROOT"):
            cycle_ops.load_current_best()
        with self.assertRaisesRegex(FileNotFoundError, "MACHINA_VISUALIS_ROOT"):
            cycle_ops._zt_record("sg3", 19)
        self.catalog.write_text('{"formats": {}}')
        with self.assertRaisesRegex(ValueError, "No structured formats"):
            live_catalog.load_formats()

    def test_missing_or_external_witness(self):
        with self.assertRaisesRegex(FileNotFoundError, "Missing witness"):
            live_catalog.witness_path({"path": "schemes/missing.scheme.txt"})
        with self.assertRaisesRegex(ValueError, "relative witness path"):
            live_catalog.witness_path({"path": "../../outside.scheme.txt"})


if __name__ == "__main__":
    unittest.main()
