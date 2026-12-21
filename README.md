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

## Test

```
cargo test
```

Tests live in `tests/` only, never in `src/`.
