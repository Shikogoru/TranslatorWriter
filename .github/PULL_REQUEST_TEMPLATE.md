## Summary
- What changed and why?

## Related decision / issue
- e.g. `D-xxx` or `#issue`

## Verification checklist
- [ ] `cargo fmt --check`
- [ ] `cargo clippy --all-targets --offline -- -D warnings`
- [ ] `cargo test --offline`
- [ ] `cargo build --release --offline`
- [ ] `powershell -ExecutionPolicy Bypass -File scripts/check-arch.ps1`
- [ ] `powershell -ExecutionPolicy Bypass -File scripts/check-version.ps1`
- [ ] No external crates added; `unsafe` only inside `*/ffi*.rs`; no user text logged.
