## Summary

<!-- Describe what this PR changes and why. -->

## Type of Change

- [ ] Bug fix
- [ ] New feature
- [ ] Documentation / agent skill update
- [ ] Refactor / performance improvement

## Checklist

- [ ] `python3 scripts/check-docs.py` passes
- [ ] `cargo test -p j2v-types -p j2v-timeline -p j2v-css -p j2v-layout -p j2v-animation -p j2v-template -p j2v-docs --locked` passes
- [ ] No new `unwrap()`, `expect()`, `panic!()`, or `unsafe` added outside `#[cfg(test)]`
- [ ] No secrets, `.env` files, or scratch artifacts included
- [ ] I agree to the inbound contribution terms in Section 4 of `LICENSE`
