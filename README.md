# Novelist

A distraction-free writing app for Windows: a full-screen page with the
chapter title and its text, and nothing else. See `docs/design.md` for the
decisions behind it.

## Build

Needs Rust (stable, `x86_64-pc-windows-msvc`).

```
cargo build --release
```

The exe is `target\release\novelist.exe`.

## Install

After a release build, add Novelist to the Start menu (no admin needed):

```
powershell -ExecutionPolicy Bypass -File install.ps1
```

It copies the exe to `%LOCALAPPDATA%\Programs\Novelist`; rerun it after a
new build to update. `-Uninstall` removes the exe and the shortcut, and
leaves the library in `%APPDATA%\Novelist` alone.

## Test

```
cargo test --workspace
```

Tests live in `tests/` only, never in `src/`.
