import unittest

from cbpf_remote_verification.product import package_names


class ProductTests(unittest.TestCase):
    def test_package_count(self):
        self.assertEqual(package_names("app v0.1.0\nlib v1.0.0\nlib v1.0.0 (*)\n"),
                         {"app v0.1.0", "lib v1.0.0"})


if __name__ == "__main__":
    unittest.main()
