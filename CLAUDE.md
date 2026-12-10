# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Overview

A Windows-only Java console program that sets a random wallpaper per monitor, each monitor drawing from its own folder, at a fixed interval. It is a single source file (`WallpaperChanger.java`, JDK 22, no dependencies). There is no build tool, test suite or linter; the project is an IntelliJ module.

User-facing messages and comments are in German.

## Commands

Compile to a throwaway directory (checks that the code builds):

```powershell
javac -d "$env:TEMP\wpc-build" WallpaperChanger.java
```

Rebuild the local `WallpaperChanger.class` next to the source (ignored by git):

```powershell
javac WallpaperChanger.java
```

Run (arguments: folder for monitor 1, folder for monitor 2, interval in minutes):

```powershell
java WallpaperChanger.java "C:\Wallpaper\Monitor1" "C:\Wallpaper\Monitor2" 5
```

Running it changes the real desktop wallpaper immediately and then blocks until Ctrl+C.

## Architecture

Java cannot call COM directly, and per-monitor wallpapers are only available through the Windows `IDesktopWallpaper` COM interface. The program therefore has three layers, all in the one file:

1. **Java**: validates arguments and folders, then a single-threaded scheduler picks one random image per folder on each tick. Folders are re-listed every tick (not recursive; jpg, jpeg, png, bmp).
2. **PowerShell**: the `POWERSHELL_SCRIPT` text block is written to a temp `.ps1` at startup, run with `powershell.exe` (Windows PowerShell 5.1) on every tick, and deleted by a shutdown hook.
3. **C#**: inside that script, `Add-Type` compiles the COM declarations and `WallpaperHelper`.

The Java and PowerShell layers communicate only through the `-Image1`/`-Image2` parameters, the process output (echoed with a `[PowerShell]` prefix) and the exit code.

## Constraints when editing the embedded script

- It is a Java text block, so Java processes backslash escapes before PowerShell sees them.
- Keep it ASCII (hence `ue`/`ae` instead of umlauts): it is written as UTF-8 without a BOM, which Windows PowerShell 5.1 reads as ANSI.
- The C# must compile with the older compiler behind 5.1's `Add-Type` (C# 5).
- The methods of `IDesktopWallpaper` must stay in native vtable order. Only the first four are declared; add further ones after them in the order of the Windows interface, without gaps.

"Monitor 1" and "Monitor 2" mean COM monitor indices 0 and 1, which need not match the numbering in Windows display settings. With more than two monitors the two images repeat alternately.
