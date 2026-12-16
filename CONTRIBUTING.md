# Contributing to J2V

Thank you for your interest in contributing to **J2V**!

## Development Setup

1. **Prerequisites:** Rust 1.80+, Python 3, and native build tools (`clang`, `pkg-config`, `libfontconfig1-dev` on Linux; Xcode CLT on macOS; Visual Studio 2022 C++ + LLVM + Ninja on Windows). See [`README.md`](README.md#building-from-source) and [`AGENTS.md`](AGENTS.md) for platform notes.
2. **Clone & link agent skills (optional):**
   ```bash
   git clone https://github.com/ThinTake/j2v.git
   cd j2v
   bash scripts/link-skills.sh
   ```

## Engine Invariants

Before writing code, read [`AGENTS.md`](AGENTS.md). Key rules enforced on every PR:

- **Strict crate layering:** `j2v-types` must not depend on `j2v-css`, `j2v-timeline`, `j2v-template`, or `j2v-render`.
- **Zero panics / `unsafe` in library code:** Do not introduce `unwrap()`, `expect()`, `panic!()`, `todo!()`, `unimplemented!()`, or `unsafe` outside `#[cfg(test)]`.
- **No accidental lockfile churn:** Avoid adding new external crates unless discussed in an issue first.
- **Documentation & skill parity:** Single-source agent docs live in `docs/agent/` and sync to `skills/`. Never edit generated `skills/*/SKILL.md` copies without updating their source in `docs/agent/`.

## Verification Before Opening a PR

Run these checks locally before pushing:

```bash
python3 scripts/check-docs.py
cargo test -p j2v-types -p j2v-timeline -p j2v-css -p j2v-layout -p j2v-animation -p j2v-template -p j2v-docs --locked
```

If your host has Skia and ALSA/audio libraries installed, also run:

```bash
cargo check -p j2v-render -p j2v-cli -p j2v-server --tests --locked
```

## Pull Request Process

1. Fork the repository and create a descriptive feature or fix branch from `main`.
2. Keep commits focused using conventional commit prefixes (`feat(...)`, `fix(...)`, `docs(...)`, `refactor(...)`, `test(...)`).
3. Fill out the PR template and ensure CI (`docs-and-core-tests` and `secret-scan`) passes.

## License & Inbound Contributions

J2V is licensed under the **J2V Source-Available License & Community Trust Covenant** ([`LICENSE`](LICENSE)). By submitting a Pull Request, patch, or issue contribution, you agree to the inbound contribution terms in Section 4 of [`LICENSE`](LICENSE).

## Security

Do **not** open public issues for security vulnerabilities. Report them privately to **support@thintake.in** as described in [`SECURITY.md`](SECURITY.md).
