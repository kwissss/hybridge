# Domain Docs

How the engineering skills should consume this repo's domain documentation when exploring the codebase. The repo has one context.

## Before exploring, read these

- **`GLOSSARY.md`** at the repo root says what each term means and which words to avoid. It holds no rules on how a feature behaves: those are in `docs/standards/`, the README, and the comments and tests of the feature's module.
- **`docs/adr/`** at the repo root holds the ADRs. Read the ones that touch the area you're about to work in.

## Use the glossary's vocabulary

When your output names a domain concept (in an issue title, a refactor proposal, a hypothesis, a test name), use the term as defined in `GLOSSARY.md`. Don't drift to synonyms the glossary explicitly avoids.

If the concept you need isn't in the glossary yet, that's a signal: either you're inventing language the project doesn't use (reconsider) or there's a real gap (note it for `/domain-modeling`).

## Flag ADR conflicts

If your output contradicts an existing ADR, surface it explicitly rather than silently overriding:

> _Contradicts ADR-0004 (Rust with azalea), but worth reopening because…_
