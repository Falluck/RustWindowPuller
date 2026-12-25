<p align="center">
  <img src="assets/logo.svg" width="160" alt="WindowPuller logo: a smiling window dashing to the right">
</p>

<h1 align="center">WindowPuller</h1>

<p align="center">A small Rust program to reproduce the Linux 'window pull' feature on Windows.</p>

## Requirements
- Windows 11 24H2 (build 26100.2605) or later, 64-bit

## Installation
Download `WindowPuller.exe` from the [latest release](https://github.com/Falluck/RustWindowPuller/releases/latest) and run it. There is nothing else to install.

The program is not signed, so Windows SmartScreen may show a warning the first time.

## Usage
* <kbd>Win</kbd> + <kbd>Ctrl</kbd> + <kbd>←</kbd> / <kbd>→</kbd> : Switch between virtual desktops (native Windows behavior).
* <kbd>Win</kbd> + <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>←</kbd> / <kbd>→</kbd> : Drag the latest active window to the adjacent virtual desktop and follow it.

The settings window opens when you run the program. Closing it leaves WindowPuller running: click the smiling window in the notification area to open it again, or right-click it to quit.

## Settings
* **Start with Windows**: starts WindowPuller in the background when you sign in. It can also be managed from the Task Manager.
* **Language**: English, French or Russian. By default, the display language of Windows is used, or English if it is not available.

The light or dark theme follows the one chosen in Windows.

## Build
With [Rust](https://rustup.rs/) and the Visual Studio C++ build tools installed:

```
cargo build --release
```

The program is then `target/release/WindowPuller.exe`.

## AutoHotkey version
This is a rewrite of [the original AutoHotkey script](https://github.com/Falluck/WindowPuller), also kept here as `WindowPuller.ahk`. It requires [AutoHotkey v2](https://www.autohotkey.com/v2/) and the [VirtualDesktopAccessor binary](https://github.com/Ciantic/VirtualDesktopAccessor/releases/) placed next to it. Do not run both versions at the same time.
