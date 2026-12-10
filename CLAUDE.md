# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Overview

A Windows-only Rust console program that sets a random wallpaper per monitor, each monitor drawing from its own folder, at a fixed interval. Dependencies are deliberately limited to `windows` and `fastrand`.

User-facing messages and comments are in German, written without umlauts (`ue`, `ae`).

## Commands

```powershell
cargo build --release
```

```powershell
cargo test
```

Run a single test by (part of) its name:

```powershell
cargo test ticks_keep_the_rate
```

```powershell
cargo clippy --all-targets -- -D warnings
```

Run (arguments: folder for monitor 1, folder for monitor 2, interval in minutes):

```powershell
cargo run --release -- "C:\Wallpaper\Monitor1" "C:\Wallpaper\Monitor2" 5
```

Running it changes the real desktop wallpaper immediately and then blocks until Ctrl+C. The tests do not touch the wallpaper.

## Architecture

- `src/main.rs`: arguments, folder validation, random choice and the timing loop. Folders are re-listed on every tick (not recursive). Errors during a tick are logged and the loop continues; only startup errors exit (code 1).
- `src/wallpaper.rs`: all COM code, using the `IDesktopWallpaper` interface, the only way to set per-monitor wallpapers. The COM object is created anew on each change so that an Explorer restart does not leave a dead one behind.

"Monitor 1" and "Monitor 2" mean COM monitor indices 0 and 1, which need not match the numbering in Windows display settings. With more than two monitors the two images repeat alternately.
