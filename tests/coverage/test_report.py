import tempfile
import unittest
from pathlib import Path
import report


class CoverageGateTests(unittest.TestCase):
    def test_gate_compares_counts_before_rounding(self):
        sources = {group: (group, b"x\n") for group in report.GROUPS}
        observed = {group: {1: 1} for group in report.GROUPS}
        first = report.GROUPS[0]
        others = len(sources) - 1
        sources[first] = (first, b"x\n" * (20001 - others))
        observed[first] = {
            n: int(n <= 16000 - others) for n in range(1, 20002 - others)
        }
        result, _ = report.report(sources, [observed], 80)
        self.assertEqual(result["total"]["percent"], 80.0)
        self.assertFalse(result["passed"])
        observed[first][20001 - others] = 1
        self.assertTrue(report.report(sources, [observed], 80)[0]["passed"])

    def test_missing_and_uncovered_sources_have_different_results(self):
        sources = {g: (g, b"body") for g in report.GROUPS}
        observed = {g: {1: 0} for g in sources}
        result, lcov = report.report(sources, [observed], 80)
        self.assertEqual(result["total"]["covered"], 0)
        self.assertIn("DA:1,0", lcov)
        del observed[report.SWIFT]
        with self.assertRaisesRegex(ValueError, "Missing executable"):
            report.report(sources, [observed], 80)

    def test_one_line_mapped_by_multiple_objects_counts_once(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "fixture.lcov"
            source = report.ROOT / "studio/gamepad.js"
            path.write_text(
                f"SF:{source}\nDA:1,0\nDA:2,0\nend_of_record\nSF:{source}\nDA:1,5\nend_of_record\n"
            )
            self.assertEqual(
                report.lcov_lines(path), {"studio/gamepad.js": {1: 5, 2: 0}}
            )


if __name__ == "__main__":
    unittest.main()
