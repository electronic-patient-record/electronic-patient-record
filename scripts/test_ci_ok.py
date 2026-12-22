"""ci-ok passes only on results it knows to be a pass (AD-4)."""
import importlib.util
import json
import os
import re
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "ci-ok.py")
spec = importlib.util.spec_from_file_location("ci_ok", SCRIPT)
ci_ok = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ci_ok)


def needs(**over):
    return {job: {"result": r, "outputs": {}} for job, r in {"changes": "success", "api": "success", **over}.items()}


class CiOk(unittest.TestCase):
    def test_success_and_a_job_left_out_pass(self):
        self.assertEqual(ci_ok.problems(needs()), [])
        self.assertEqual(ci_ok.problems(needs(api="skipped")), [])

    def test_a_job_that_never_got_a_runner_does_not_pass(self):
        self.assertEqual(ci_ok.problems(needs(api="abandoned")), ["api: abandoned"])

    def test_failure_cancellation_and_words_not_known_do_not_pass(self):
        for word in ("failure", "cancelled", "something-new", "", None):
            self.assertTrue(ci_ok.problems(needs(api=word)), word)

    def test_nothing_passes_when_the_choice_of_jobs_did_not_run(self):
        for word in ("skipped", "failure", "abandoned"):
            self.assertTrue(ci_ok.problems(needs(changes=word, api="skipped")), word)
        self.assertTrue(ci_ok.problems({"api": {"result": "success"}}))
        self.assertTrue(ci_ok.problems({}))

    def test_the_script_exits_by_the_answer(self):
        def code(text):
            return subprocess.run([sys.executable, SCRIPT], env={**os.environ, "NEEDS": text},
                                  capture_output=True).returncode
        self.assertEqual(code(json.dumps(needs())), 0)
        self.assertEqual(code(json.dumps(needs(api="abandoned"))), 1)
        self.assertEqual(code(""), 1)

    def test_ci_ok_waits_for_every_other_job(self):
        with open(os.path.join(HERE, "..", ".github", "workflows", "ci.yml"), encoding="utf-8") as f:
            text = f.read()
        jobs = set(re.findall(r"^  ([a-z][a-z0-9-]*):$", text.split("\njobs:\n", 1)[1], re.M))
        block = text.split("\n  ci-ok:\n", 1)[1]
        waits = set(re.search(r"needs: \[([^\]]*)\]", block).group(1).replace(" ", "").split(","))
        self.assertEqual(jobs - waits - {"ci-ok", "nightly-report"}, set())


if __name__ == "__main__":
    unittest.main()
