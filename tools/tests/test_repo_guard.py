import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import repo_guard  # noqa: E402


def content(path: str, text: str) -> list[str]:
    return [p.what for p in repo_guard.check_content(path, text.encode())]


class NameTests(unittest.TestCase):
    def test_rejects_keys_and_env_files(self):
        for name in ["cert.p12", "a/b/key.pem", ".env", ".env.local", "x/.DS_Store"]:
            self.assertTrue(repo_guard.check_name(name), name)

    def test_accepts_ordinary_files(self):
        for name in ["README.md", "app/src/App.svelte", "env.rs", "keyboard.rs"]:
            self.assertEqual(repo_guard.check_name(name), [], name)


class ContentTests(unittest.TestCase):
    def test_home_directories(self):
        self.assertTrue(content("a.md", "see /Users/alice/Library"))
        self.assertTrue(content("a.md", "see /home/bob/.config"))
        self.assertEqual(content("a.md", "see ~/Library and /Users/you/Library"), [])
        self.assertEqual(content("a.md", "/Users/runner/work"), [])

    def test_emails(self):
        self.assertTrue(content("a.md", "write to someone@gmail.com"))
        self.assertEqual(content("a.md", "write to someone@example.com"), [])
        self.assertEqual(content("a.md", "1+jdoe@users.noreply.github.com"), [])
        self.assertEqual(content("a.json", '"icons/128x128@2x.png"'), [])

    def test_secrets(self):
        key = "-----BEGIN " + "OPENSSH PRIVATE KEY-----"
        self.assertTrue(content("a.txt", key))
        self.assertTrue(content("a.txt", "token ghp_" + "a" * 36))
        self.assertTrue(content("a.txt", "AKIA" + "ABCDEFGHIJKLMNOP"))

    def test_large_files(self):
        data = b"x" * (repo_guard.MAX_BYTES + 1)
        self.assertTrue(repo_guard.check_content("big.bin", data))

    def test_binary_files_skip_text_checks(self):
        self.assertEqual(repo_guard.check_content("i.png", b"\0someone@gmail.com"), [])

    def test_lockfiles_skip_text_checks(self):
        self.assertEqual(content("Cargo.lock", "someone@gmail.com"), [])


if __name__ == "__main__":
    unittest.main()
