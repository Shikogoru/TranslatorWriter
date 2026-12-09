# Contributing to TranslatorWriter

Thanks for your interest in **TranslatorWriter** and **TranslatorInput**! This is a compact Windows tool built with **Rust + direct Win32/GDI/WinHTTP FFI and zero external crates**. Core state and text segmentation live in pure `std` modules (`tw-core`), so most behavior is verified with `cargo test --offline`.


## Ground rules  
1. **Zero external dependencies.** No crates from crates.io, no vendored dependencies, no `Cargo.lock` external sources. `cargo build --offline` must pass without network access.
2. **No JavaScript/Node/npm.** No `.js/.ts/.html/.css`, no webview, and no frontend tooling.
3. **Keep `tw-core` pure.** No UI, no network, no filesystem, no threads, and no system clocks inside `tw-core`.
4. **UI never mutates text directly.** Editor input produces `Command`s; `Session` returns `Vec<Effect>`; UI only executes effects and paints.
5. **`unsafe` only inside `*/ffi*.rs`**, each block documented with a `// SAFETY:` comment.
6. **Tests first for behavior.** Every state transition, parser rule, wrapper, or breaker branch needs unit tests.
7. **Privacy first.** Never log user text or clipboard contents anywhere.

## Build and test

```powershell
cargo fmt --check
cargo clippy --all-targets --offline -- -D warnings
cargo test --offline
cargo build --release --offline
powershell -ExecutionPolicy Bypass -File scripts/check-arch.ps1
powershell -ExecutionPolicy Bypass -File scripts/check-version.ps1
```

- Run **TranslatorWriter** (tray / global): `cargo run -p tw-app --bin tw-global`
- Run **TranslatorInput** (companion editor): `cargo run -p tw-app --bin tw-app`
- Optional live network tests: `cargo test -p tw-provider --features live --test live`

## Good first issues

- Add JSON parser / Bing response edge-case tests with fixtures in [`crates/tw-provider/fixtures/`](crates/tw-provider/fixtures/).
- Add pure candidate-bar layout / wrapping unit tests in [`crates/tw-ui-win/tests/`](crates/tw-ui-win/tests/).
- Add pure script/language detection cases in [`crates/tw-core/tests/`](crates/tw-core/tests/).
- Improve English translations or documentation alongside the existing Vietnamese design docs.

## Pull request checklist

- [ ] `cargo fmt --check`, `cargo clippy --all-targets --offline -- -D warnings`, `cargo test --offline`, `scripts/check-arch.ps1`, and `scripts/check-version.ps1` all pass.
- [ ] Zero new external dependencies and zero `unsafe` outside `*/ffi*.rs`.
- [ ] New behavior includes unit tests; no user text is logged.

## License

By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
