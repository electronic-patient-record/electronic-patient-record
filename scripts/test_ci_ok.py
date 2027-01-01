"""ci-ok passes only on results it knows to be a pass (AD-4)."""
import importlib.util
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "ci-ok.py")
spec = importlib.util.spec_from_file_location("ci_ok", SCRIPT)
ci_ok = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ci_ok)


WORKFLOW = os.path.join(HERE, "..", ".github", "workflows", "ci.yml")
CHOICES = {"rust": "true", "service": "false", "ui": "false", "swift": "false", "kotlin": "false"}


def needs(**over):
    jobs = {job: {"result": r, "outputs": {}} for job, r in {"changes": "success", "api": "success", **over}.items()}
    jobs["changes"]["outputs"] = dict(CHOICES)
    return jobs


def changes_job():
    with open(WORKFLOW, encoding="utf-8") as f:
        return f.read().split("\n  changes:\n", 1)[1].split("\n  matcher:\n", 1)[0]


def run_choice(git_diff_status=0, classifier_status=0):
    """The `changes` job's step, run as GitHub runs it (`bash -e`), with a git and a classifier that can fail."""
    body = changes_job().split("        run: |\n", 1)[1]
    script = "\n".join(line[10:] for line in body.splitlines())
    with tempfile.TemporaryDirectory() as work:
        os.makedirs(os.path.join(work, "scripts"))
        with open(os.path.join(work, "scripts", "ci-changes.sh"), "w", encoding="utf-8") as f:
            f.write(f"cat >/dev/null\n[ {classifier_status} = 0 ] || exit {classifier_status}\n"
                    "printf 'rust=false\\nservice=false\\nui=true\\nswift=false\\nkotlin=false\\n'\n")
        with open(os.path.join(work, "git"), "w", encoding="utf-8") as f:
            f.write('#!/bin/sh\ncase "$1" in\n  merge-base) echo abc ;;\n'
                    f'  diff) echo a/file; exit {git_diff_status} ;;\nesac\n')
        os.chmod(os.path.join(work, "git"), 0o755)
        output = os.path.join(work, "outputs")
        env = {**os.environ, "PATH": work + os.pathsep + os.environ["PATH"], "EVENT": "pull_request",
               "BASE": "abc", "BRANCH": "topic", "GITHUB_OUTPUT": output}
        run = subprocess.run(["bash", "--noprofile", "--norc", "-e", "-c", script], cwd=work, env=env,
                             capture_output=True, text=True)
        written = ""
        if os.path.exists(output):
            with open(output, encoding="utf-8") as f:
                written = f.read()
        return run.returncode, written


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

    def test_a_choice_of_jobs_that_says_nothing_about_a_project_does_not_pass(self):
        for name in CHOICES:
            for word in (None, "", "yes"):
                jobs = needs(api="skipped")
                if word is None:
                    del jobs["changes"]["outputs"][name]
                else:
                    jobs["changes"]["outputs"][name] = word
                self.assertEqual(ci_ok.problems(jobs), [f"changes: no answer for {name}"], (name, word))

    def test_every_answer_the_workflow_declares_is_required(self):
        declared = set(re.findall(r"^      (\w+): \$\{\{ steps\.which\.outputs\.\1 \}\}$", changes_job(), re.M))
        self.assertEqual(declared, set(ci_ok.CHOICES))

    def test_the_choice_of_jobs_fails_when_the_list_or_the_classifier_fails(self):
        status, written = run_choice()
        self.assertEqual((status, "ui=true" in written), (0, True))
        self.assertNotEqual(run_choice(git_diff_status=128)[0], 0)
        self.assertNotEqual(run_choice(classifier_status=2)[0], 0)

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
