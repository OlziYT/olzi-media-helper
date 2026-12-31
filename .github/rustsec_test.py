import unittest

from rustsec import REGISTRY, patch_lock, targets


def crate(version="1.2.3", checksum="a", source=REGISTRY):
    return f"""[[package]]
name = "example"
version = "{version}"
source = "{source}"
checksum = "{checksum * 64}"
"""


class PatchTests(unittest.TestCase):
    def test_patch_preserves_unrelated_resolutions(self):
        before = crate() + 'dependencies = ["windows-sys 0.61.2"]\n'
        after = crate("1.2.4", "b") + 'dependencies = ["windows-sys 0.52.0"]\n'
        self.assertEqual(patch_lock(before, after),
                         crate("1.2.4", "b") + 'dependencies = ["windows-sys 0.61.2"]\n')

    def test_rejects_graph_source_checksum_and_version_changes(self):
        for candidate in (crate("2.0.0"), crate("1.3.0"), crate("1.2.2"),
                          crate("1.2.4-beta.1"), crate(source="git+https://example.org"),
                          crate(checksum="b"), crate() + crate("2.0.0"), crate("1.2.4", "x")):
            with self.subTest(candidate=candidate), self.assertRaises(ValueError):
                patch_lock(crate(), candidate)

    def test_only_blocking_findings_are_targeted_once(self):
        item = {"package": {"name": "example", "version": "1.2.3", "source": REGISTRY}}
        report = {"vulnerabilities": {"list": []}, "warnings": {"unmaintained": [item]}}
        with self.assertRaises(ValueError):
            targets(report)
        report["warnings"]["yanked"] = [item, item]
        self.assertEqual(targets(report), ["example@1.2.3"])


if __name__ == "__main__":
    unittest.main()
