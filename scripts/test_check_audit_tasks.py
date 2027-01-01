"""check-audit-tasks fails on an audit finding that tasks.md does not name (RV-54)."""
import importlib.util
import os
import tempfile
import unittest
from pathlib import Path

HERE = Path(os.path.dirname(os.path.abspath(__file__)))
spec = importlib.util.spec_from_file_location("check_audit_tasks", HERE / "check-audit-tasks.py")
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)

BY_ID = """# An audit

| Finding | What |
|---|---|
| AD-1 | one |

**AD-2 · Medium · two.** As AD-1.

### 3. XY-7 · three
"""
BY_NUMBER = """# Another

### 1. One
### 2. Two

| No. | Finding |
| --- | --- |
| 3 | three |
"""
TASKS = """# Tasks

## The first audit

- [x] **AD-1, AD-2 and XY-7.**

## The second audit

The [audit](docs/audits/b.md): RV-1 to RV-2 are its findings 1
to 2. Its finding 3 is RV-3.
"""


class AuditTasks(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.TemporaryDirectory()
        self.root = Path(self.work.name)
        (self.root / "docs/audits").mkdir(parents=True)
        (self.root / "docs/audits/a.md").write_text(BY_ID, encoding="utf-8")
        (self.root / "docs/audits/b.md").write_text(BY_NUMBER, encoding="utf-8")
        (self.root / "tasks.md").write_text(TASKS, encoding="utf-8")

    def tearDown(self):
        self.work.cleanup()

    def change(self, name, old, new):
        path = self.root / name
        text = path.read_text(encoding="utf-8")
        self.assertIn(old, text, name)
        path.write_text(text.replace(old, new, 1), encoding="utf-8")

    def assert_found(self, words):
        found = audit.problems(self.root)
        self.assertTrue(any(words in p for p in found), found)

    def test_every_finding_named_passes(self):
        self.assertEqual(audit.problems(self.root), [])

    def test_an_id_with_no_task_fails(self):
        self.change("tasks.md", "AD-1, AD-2", "AD-1")
        self.assert_found("not named in tasks.md: AD-2")

    def test_another_id_that_starts_a_heading_is_a_finding(self):
        self.change("tasks.md", " and XY-7", "")
        self.assert_found("XY-7")

    def test_a_longer_id_does_not_name_a_shorter_one(self):
        self.change("tasks.md", "AD-1, AD-2", "AD-1, AD-20")
        self.assert_found("AD-2")

    def test_a_numbered_finding_left_out_fails(self):
        self.change("tasks.md", "Its finding 3 is RV-3.", "")
        self.assert_found("takes up finding 3")

    def test_a_new_row_in_the_numbering_fails(self):
        self.change("docs/audits/b.md", "| 3 | three |", "| 3 | three |\n| 4 | four |")
        self.assert_found("takes up finding 4")

    def test_the_numbers_count_only_where_the_audit_is_linked(self):
        self.change("tasks.md", "(docs/audits/b.md)", "(docs/audits/a.md)")
        self.assert_found("takes up finding 1, 2, 3")

    def test_an_audit_of_an_unknown_shape_fails(self):
        (self.root / "docs/audits/c.md").write_text("# Prose only\n", encoding="utf-8")
        self.assert_found("no finding id and no numbered finding")

    def test_no_audits_at_all_is_a_broken_check(self):
        for path in (self.root / "docs/audits").iterdir():
            path.unlink()
        self.assert_found("no audit was found")


if __name__ == "__main__":
    unittest.main()
