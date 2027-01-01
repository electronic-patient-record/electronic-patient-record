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
FILES = [claims.AUTH, claims.ALERTS, *(page for page, _ in claims.PUBLIC_PATH_PAGES), *claims.ALERT_COUNT_PAGES,
         claims.RUNBOOK, claims.DRILL, claims.CHAIN, claims.VERIFY_ROUTE, claims.COMPOSE,
         claims.AUDIT_CHECK_PAGE]


class DocClaims(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.TemporaryDirectory()
        self.root = Path(self.work.name)
        for name in FILES:
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / name, self.root / name)
        shutil.copytree(ROOT / claims.MIGRATIONS, self.root / claims.MIGRATIONS)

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

    def assert_found(self, words):
        found = claims.problems(self.root)
        self.assertTrue(any(words in p for p in found), found)

    def test_an_option_the_drill_does_not_have_fails(self):
        self.change(claims.RUNBOOK, "--source-url", "--verify-api-url")
        self.assert_found("--verify-api-url")

    def test_an_option_renamed_in_the_drill_fails(self):
        path = self.root / claims.DRILL
        path.write_text(path.read_text(encoding="utf-8").replace("--target-url", "--onto"), encoding="utf-8")
        self.assert_found("--target-url")

    def test_a_table_the_drill_does_not_count_fails(self):
        self.change(claims.RUNBOOK, "`axa_outbox_events`", "`outbox_events`")
        self.assert_found("the row counts name")

    def test_a_counted_table_no_migration_creates_fails(self):
        self.change(claims.DRILL, "for tbl in ", "for tbl in gone_rows ")
        self.assert_found("no migration creates the table gone_rows")

    def test_a_field_the_service_does_not_answer_fails(self):
        self.change(claims.RUNBOOK, '"intact": true', '"ok": true')
        self.assert_found('no field "ok"')

    def test_a_key_setting_left_out_of_the_secrets_fails(self):
        self.change(claims.RUNBOOK, "`EPR_INTEGRITY_MAC_KEYS_RETIRED`", "the old keys")
        self.assert_found("leaves it out")

    def test_a_key_setting_compose_does_not_pass_fails(self):
        self.change(claims.COMPOSE, "  EPR_INTEGRITY_MAC_KEYS_RETIRED:", "  EPR_OTHER:")
        self.assert_found("does not pass EPR_INTEGRITY_MAC_KEYS_RETIRED")

    def test_an_alarm_under_service_fails(self):
        self.change(claims.AUDIT_CHECK_PAGE, "[Service]\n", "[Service]\nOnFailure=epr-alert@%n.service\n")
        self.assert_found("only under [Unit]")

    def test_a_daily_check_with_no_alarm_fails(self):
        self.change(claims.AUDIT_CHECK_PAGE, "\nOnFailure=", "\nX-OnFailure=")
        self.assert_found("raises no alarm")

    def test_a_check_that_cannot_find_the_paths_fails(self):
        self.change(claims.AUTH, "fn is_public_path", "fn is_open_path")
        self.assertTrue(claims.problems(self.root))


if __name__ == "__main__":
    unittest.main()
