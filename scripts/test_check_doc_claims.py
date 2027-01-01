"""check-doc-claims fails on a page that says something the code does not (RV-69)."""
import importlib.util
import os
import shutil
import tempfile
import unittest
from pathlib import Path

HERE = Path(os.path.dirname(os.path.abspath(__file__)))
spec = importlib.util.spec_from_file_location("check_doc_claims", HERE / "check-doc-claims.py")
claims = importlib.util.module_from_spec(spec)
spec.loader.exec_module(claims)

ROOT = HERE.parent
FILES = [claims.AUTH, claims.ALERTS, *(page for page, _ in claims.PUBLIC_PATH_PAGES), *claims.ALERT_COUNT_PAGES]


class DocClaims(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.TemporaryDirectory()
        self.root = Path(self.work.name)
        for name in FILES:
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / name, self.root / name)

    def tearDown(self):
        self.work.cleanup()

    def change(self, name, old, new):
        path = self.root / name
        text = path.read_text(encoding="utf-8")
        self.assertIn(old, text, name)
        path.write_text(text.replace(old, new, 1), encoding="utf-8")

    def test_the_pages_as_they_are_pass(self):
        self.assertEqual(claims.problems(self.root), [])

    def test_a_new_public_path_must_be_listed_on_every_page(self):
        self.change(claims.AUTH, '| "/metrics"', '| "/metrics" | "/_new"')
        found = claims.problems(self.root)
        self.assertEqual(len(found), len(claims.PUBLIC_PATH_PAGES), found)

    def test_a_path_left_off_a_page_fails(self):
        for page, mark in claims.PUBLIC_PATH_PAGES:
            with self.subTest(page):
                text = (ROOT / page).read_text(encoding="utf-8")
                line = next(line for line in text.splitlines() if mark in line)
                self.change(page, line, line.replace("`/_dependencies`", "that one"))
                self.assertTrue(any(page in p and "/_dependencies" in p for p in claims.problems(self.root)))

    def test_a_wrong_count_of_alert_rules_fails(self):
        self.change(claims.ALERTS, "- alert: EprDown", "- alert: EprDown\n      - alert: EprNew")
        self.assertTrue(any("rules" in p for p in claims.problems(self.root)))

    def test_a_check_that_cannot_find_the_paths_fails(self):
        self.change(claims.AUTH, "fn is_public_path", "fn is_open_path")
        self.assertTrue(claims.problems(self.root))


if __name__ == "__main__":
    unittest.main()
