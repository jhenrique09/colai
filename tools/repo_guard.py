#!/usr/bin/env python3
"""Rejects files that must never be committed to this public repository.

- secrets: private keys, signing certificates, tokens, .env files;
- personal data: real home directories and e-mail addresses (Colaí's privacy
  promise starts with its own repository: logs and docs cite app names, sizes
  and timings, never contents, window titles or people);
- clutter: .DS_Store, files over 2 MB.

Usage: repo_guard.py [--all | --staged]
  --all     the working tree: tracked files plus untracked, non-ignored ones
  --staged  the Git index, as it would be committed
"""

from __future__ import annotations

import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import PurePosixPath

MAX_BYTES = 2 * 1024 * 1024

FORBIDDEN_NAMES = {".DS_Store", ".env", "credentials.json", "config.toml.bak"}
FORBIDDEN_SUFFIXES = {".p12", ".pfx", ".pem", ".key", ".mobileprovision", ".cer", ".keychain-db"}

# Built from parts so this file does not match itself.
_BEGIN = "-----BEGIN "
SECRET_PATTERNS = [
    ("private key", re.compile(re.escape(_BEGIN) + r"(?:[A-Z]+ )*PRIVATE KEY-----")),
    ("GitHub token", re.compile(r"\bgh[pousr]_[A-Za-z0-9]{36,}\b")),
    ("AWS access key", re.compile(r"\bAKIA[0-9A-Z]{16}\b")),
    ("Slack token", re.compile(r"\bxox[abprs]-[A-Za-z0-9-]{10,}")),
    ("Apple app-specific password", re.compile(r"\b[a-z]{4}-[a-z]{4}-[a-z]{4}-[a-z]{4}\b")),
]

# /Users/<name>/ and /home/<name>/ are real home directories unless <name> is a
# placeholder. Use ~ or $HOME in tracked files.
HOME_PATH = re.compile(r"/(?:Users|home)/([A-Za-z0-9._-]+)")
HOME_PLACEHOLDERS = {"you", "me", "user", "username", "runner", "example", "shared", "Shared"}

EMAIL = re.compile(r"\b[A-Za-z0-9._%+-]+@([A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,})\b")
EMAIL_DOMAINS_ALLOWED = {
    "example.com",
    "example.org",
    "users.noreply.github.com",
    "noreply.github.com",
}

# "icon@2x.png" is a file name, not an address.
FILE_EXTENSIONS = {"png", "jpg", "jpeg", "gif", "svg", "pdf", "webp", "icns", "tiff"}

# Files whose job is to contain the patterns above.
SKIP_CONTENT = {"tools/repo_guard.py", "tools/tests/test_repo_guard.py"}
# Generated lockfiles: third-party metadata, checked for size only.
SKIP_CONTENT_SUFFIXES = {"Cargo.lock", "pnpm-lock.yaml"}


@dataclass(frozen=True)
class Problem:
    path: str
    line: int
    what: str

    def __str__(self) -> str:
        where = f"{self.path}:{self.line}" if self.line else self.path
        return f"{where}: {self.what}"


def check_name(path: str) -> list[Problem]:
    p = PurePosixPath(path)
    if p.name in FORBIDDEN_NAMES or p.name.startswith(".env."):
        return [Problem(path, 0, f"{p.name} must not be committed")]
    if p.suffix.lower() in FORBIDDEN_SUFFIXES:
        return [Problem(path, 0, f"{p.suffix} files (keys, certificates) must not be committed")]
    return []


def check_content(path: str, data: bytes) -> list[Problem]:
    problems: list[Problem] = []
    if len(data) > MAX_BYTES:
        problems.append(Problem(path, 0, f"larger than {MAX_BYTES // 1024 // 1024} MB"))
    if path in SKIP_CONTENT or any(path.endswith(s) for s in SKIP_CONTENT_SUFFIXES):
        return problems
    if b"\0" in data[:8192]:
        return problems  # binary
    text = data.decode("utf-8", errors="replace")
    for number, line in enumerate(text.splitlines(), start=1):
        for what, pattern in SECRET_PATTERNS:
            if pattern.search(line):
                problems.append(Problem(path, number, f"looks like a secret ({what})"))
        for m in HOME_PATH.finditer(line):
            if m.group(1) not in HOME_PLACEHOLDERS:
                problems.append(Problem(path, number, "real home directory: use ~ or $HOME"))
        for m in EMAIL.finditer(line):
            domain = m.group(1).lower()
            if domain.rsplit(".", 1)[-1] in FILE_EXTENSIONS:
                continue
            if domain not in EMAIL_DOMAINS_ALLOWED:
                problems.append(Problem(path, number, "e-mail address: use an example.com one"))
    return problems


def git(*args: str) -> bytes:
    return subprocess.run(["git", *args], check=True, capture_output=True).stdout


def files(mode: str) -> list[tuple[str, bytes]]:
    if mode == "--staged":
        names = git("diff", "--cached", "--name-only", "--diff-filter=ACMR", "-z").split(b"\0")
        return [(n.decode(), git("show", f":{n.decode()}")) for n in names if n]
    names = git("ls-files", "--cached", "--others", "--exclude-standard", "-z").split(b"\0")
    out = []
    for n in names:
        if not n:
            continue
        name = n.decode()
        try:
            with open(name, "rb") as f:
                out.append((name, f.read()))
        except (FileNotFoundError, IsADirectoryError):
            pass  # deleted in the working tree
    return out


def main(argv: list[str]) -> int:
    mode = argv[1] if len(argv) > 1 else "--all"
    if mode not in {"--all", "--staged"}:
        print(__doc__, file=sys.stderr)
        return 2
    problems = []
    for path, data in files(mode):
        problems += check_name(path)
        problems += check_content(path, data)
    for p in problems:
        print(p, file=sys.stderr)
    if problems:
        print(f"repository guard: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
