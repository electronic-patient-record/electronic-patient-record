"""Exercise the arithmetic gate on mixed production and test items (QA-17)."""

from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


class ArithmeticGate(unittest.TestCase):
    def run_gate(self, source, *args):
        with tempfile.TemporaryDirectory() as root:
            scripts = Path(root, "scripts")
            scripts.mkdir()
            gate = shutil.copy(Path(__file__).with_name("check-checked-arithmetic.py"), scripts)
            Path(root, "sample.rs").write_text(source, encoding="utf-8")
            return subprocess.run([sys.executable, gate, *args], capture_output=True, text=True)

    def test_each_production_item_is_checked_at_its_original_line(self):
        result = self.run_gate("""#[cfg(test)]
const INPUT: [u32; 1] = [
    0_u32.wrapping_add(1),
];
fn first() { let _ = 1_u32.saturating_add(2); }
#[cfg(test)]
pub(super) fn test_helper() {
    let _ = 0_u32.checked_add(1).unwrap();
}
fn second() { let _ = 1_u32.checked_add(2).unwrap(); }
#[cfg(test)]
mod tests {
    fn nested() {
        let _ = 0_u32.wrapping_add(1);
    }
}
fn third() { let _ = text.parse::<u32>().unwrap_or(2); }
""")
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertCountEqual([line.split(": ")[:2] for line in result.stdout.splitlines()], [
            ["sample.rs:5", "RCA-INT-4/5"],
            ["sample.rs:10", "RCA-NONE-1"],
            ["sample.rs:17", "RCA-ENF-7"],
        ])

    def test_fallback_listing_resumes_after_the_test_module(self):
        result = self.run_gate("""#[cfg(test)]
mod tests {
    fn helper() { let _ = n.checked_add(1).unwrap_or(2); }
}
fn limit() { let _ = n.checked_add(1).unwrap_or(3); }
""", "--list-fallbacks")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "sample.rs:5\n")


if __name__ == "__main__":
    unittest.main()
