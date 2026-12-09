# Changelog

All notable changes to this project will be documented in this file.

## [0.1.0] - 2026-12-09

First public snapshot of **TranslatorWriter** (global tray translator) and **TranslatorInput** (companion editor), built with Rust `std` and direct Win32/GDI/WinHTTP FFI (zero external crates).

### Added
- **Global translation (`TranslatorWriter.exe`):** system tray icon, `Ctrl+Alt+Space` global hotkey, thresholded mouse-drag auto-capture, Read/Reply auto-direction detection (including unaccented Vietnamese), clipboard save/restore, Copy/Replace actions, and live-apply Settings dialog.
- **Companion editor (`TranslatorInput.exe`):** double-buffered GDI text editor with mixed-script font chains, IME-style inline translation on debounce, `Tab` commit, undo/redo, and atomic autosave recovery.
- **Adaptive UI & Networking:** per-monitor DPI candidate bar with multi-line word/CJK wrapping (`bar_font_pt`), browser headers + `350ms` throttle + backoff, LRU-512 cache, and opt-in Bing Edge fallback with a `3`-failure/`300s` circuit breaker (`fallback_enabled=false` by default).
- **Packaging & Installer:** per-user PowerShell installer/uninstaller (`install.cmd` / `uninstall.cmd`) with Start Menu shortcuts and opt-out HKCU Run autostart, plus portable ZIP bundle and architecture/version checks.
