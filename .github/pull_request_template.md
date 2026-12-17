## What and why

<!-- What this pull request changes, and the problem it solves. Link the issue: "Fixes #123". -->

## How it was tested

<!-- tools/check.sh passes. For a change in what gets pasted: the target app and its
version (Teams 25xxx, WhatsApp 2.25.x…), the macOS version, and what you saw. Never
paste real conversations, window titles or names: use made-up text. -->

## Checklist

- [ ] `tools/check.sh` passes on every commit.
- [ ] Each commit is one change, with an imperative subject under 72 characters and a body that says why.
- [ ] A change in behavior comes with tests in the same commit (golden files for a renderer change).
- [ ] User-facing text is in both `locales/en` and `locales/pt-BR`.
- [ ] `docs/` is updated where the change affects the design, a decision, or the fidelity matrix.
- [ ] Code, comments, documentation, and commit messages are in English.
- [ ] Nothing logs, stores or sends clipboard contents or window titles.
- [ ] No credentials, real home paths, real names or e-mail addresses.
