"""Regression tests for the five temporary maintenance exceptions."""
from datetime import timedelta
from pathlib import Path
import runpy
import unittest

POLICY = runpy.run_path(str(Path(__file__).with_name("check-maintenance.py")))


class MaintenancePolicy(unittest.TestCase):
    def test_only_the_exact_version_before_expiry_is_accepted(self):
        review = POLICY["REVIEW"]
        before = review - timedelta(days=1)
        check = POLICY["check"]
        for advisory, (name, version) in POLICY["EXCEPTIONS"].items():
            with self.subTest(advisory=advisory):
                locked = {"name": name, "version": version}
                other = {"name": name, "version": "0.0.0"}
                check(before, [advisory], [locked])
                check(review, [], [locked])
                for today, packages in [(review, [locked]), (before, []),
                                        (before, [other]), (before, [locked, other])]:
                    with self.assertRaises(SystemExit):
                        check(today, [advisory], packages)


if __name__ == "__main__":
    unittest.main()
