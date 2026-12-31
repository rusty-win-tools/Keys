<p align="center"><img src="docs/images/banner.svg" width="100%" alt="Rusty Keys: Customize typing sounds and visual feedback"></p>
<h1 align="center"><img src="docs/images/icon.svg" width="40" height="40" align="middle" alt=""> Rusty Keys</h1>
<p align="center"><a href="#windows-downloads">Install</a> &middot; <a href="#try-a-design">Try a design</a> &middot; <a href="#sound-and-privacy">Privacy</a> &middot; <a href="#build">Build</a> &middot; <a href="https://github.com/rusty-win-tools/Keys/blob/main/docs/images/icon.ico?raw=true">Windows icon</a></p>

Keys is a local sound designer and writing pad, not a keyboard driver. Nothing plays on startup or when you load a preset.

## Windows downloads

Choose the download that matches **Settings > System > About > System type**. No GitHub account is required.

| Your PC | Installer | Portable |
| --- | --- | --- |
| Intel or AMD (x64) | [Install x64](https://github.com/rusty-win-tools/Keys/releases/latest/download/Keys-windows-x64.msi) | [x64 ZIP](https://github.com/rusty-win-tools/Keys/releases/latest/download/Keys-windows-x64.zip) |
| Windows on Arm (ARM64) | [Install ARM64](https://github.com/rusty-win-tools/Keys/releases/latest/download/Keys-windows-arm64.msi) | [ARM64 ZIP](https://github.com/rusty-win-tools/Keys/releases/latest/download/Keys-windows-arm64.zip) |

- **Installer:** Close the app before updating. Run the MSI, then open **Rusty Keys** from Start. It installs for your account only. Uninstall in **Settings > Apps** without removing your data or portable copies.
- **Portable:** Extract the ZIP to a folder and run `Keys.exe`. No setup is required.

The [latest release](https://github.com/rusty-win-tools/Keys/releases/latest) includes standalone executables and checksums.
To verify an MSI, ZIP or EXE, open PowerShell in your download folder and run
`Get-FileHash .\Keys-windows-x64.msi -Algorithm SHA256`, replacing the filename with yours.
Compare the hash with the entry for that filename in `SHA256SUMS.txt` from the same release.

## Try a design

1. In **Studio**, choose **Felt**, **Switch**, **Timber** or **Glass**. Start at a low master volume. Try **Tap**, **Space**, **Enter** and **Erase**, or type in the test pad.
2. Adjust the level of special keys relative to ordinary taps, change pitch in semitones, and shorten or lengthen the release. The changes apply to new strikes. **Mute** also cuts off active sounds.
3. Under **Visuals**, choose rings, bars, a ribbon or no effect. Adjust color, intensity and trail length. **Reduce motion** replaces motion with a stationary indicator. Keys also respects the Windows animation preference at launch.
4. **Save preset** gives this mix and effect a name. In **Presets**, apply it, replace it with the current design, or delete it. Mute and reduced motion are separate preferences.
5. Open **Writing pad** for a larger version of the same text area. It holds up to 32,768 characters **in memory only**. Copy anything you want to keep before quitting. **Clear** asks before removing text and undo history.

| Shortcut | Action |
| --- | --- |
| Ctrl+1 / 2 / 3 | Studio / Writing pad / Presets |
| Ctrl+L | Focus the writing pad |
| Ctrl+M | Toggle mute |
| Ctrl+S | Save a design, **not** the writing |
| Ctrl+B | Toggle the sidebar; use its theme button for light/dark |

## Sound and privacy

Effects respond only to edits inside the focused pad and the explicit preview buttons. Paste, navigation and typing elsewhere do not trigger sounds. No global hooks, recording, keystroke logs, network requests or sound packs. The audio worker receives only a generic tap category and synthesis settings, never letters or pad text.

Keys saves the current controls, named presets and appearance under `%LOCALAPPDATA%\Keys`. Copying text yourself puts it on the Windows clipboard. This is not a secure editor.

Audio is generated in memory and mixed through Windows shared-mode WASAPI on the default multimedia output. Latency depends on the device; Bluetooth can be slower. If output fails, check Windows Sound, select a working default device, click **Retry on next tap**, then try **Tap**. You can keep writing with visuals alone.

## Worksets and offline guide

Open **Worksets** from the sidebar or press **Ctrl+Alt+J**. Search page names,
saved worksets and the built-in guide. Press Enter to open the first matching page.
Choose **Build**, add pages in the order you use them, rearrange the steps and
save a named workset. Reopen it under **Saved** and choose a step to go there.
Press **Ctrl+Alt+J** again to pick up at the next step. A step changes the view;
it never automatically runs a command. Up to 24 worksets are stored locally in
`worksets.txt` alongside appearance settings.

## WinUI 3 preview

The optional WinUI 3 interface uses a local Rust engine. It stores its own settings
and Worksets under `%LOCALAPPDATA%\Rusty\Keys.WinUI`. The release downloads
still use the original interface; some features and shortcuts differ.

From the repository root, with the .NET 10 SDK, Windows App Runtime 2, stable Rust
for MSVC, Visual C++ tools and the Windows SDK:

```powershell
dotnet build .\winui\RustyKeys.csproj -c Release -r win-x64
cargo test --locked --release --manifest-path .\winui\engine\Cargo.toml
```

Open `RustyKeys.exe` in the build output. Keep `rusty-keys-engine.exe` and
the other output files beside it. Press **Ctrl+Alt+J** for Worksets and help.

## Build

Use a recent stable Rust MSVC toolchain, Visual Studio C++ build tools and the Windows SDK. The app uses the included `pulse_ui`/egui shell and Windows APIs. Run from this directory:

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
.\release.ps1
```

Tests exercise the synthesizer in memory, input filtering and preset storage; they do not open audio devices. For an ARM64 release, install the matching Rust target and MSVC libraries and pass `-Architecture arm64` to the release script.

### Build the Windows installer

From the repository root in PowerShell 7.3 or later, with the .NET 8 SDK or newer:

```powershell
.\release.ps1 -Architecture x64
.\installer\build.ps1 -Architecture x64
```

Use `arm64` in both commands for Windows on Arm. The installer script restores WiX 5.0.2
in a temporary folder and checks the packaged executable against the ZIP before writing
the MSI to `dist`.
