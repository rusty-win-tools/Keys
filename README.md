![Rusty Keys](docs/images/banner.svg)

# Keys

[Download the latest Windows build](https://github.com/rusty-win-tools/Keys/releases/latest). Extract the ZIP and open `Keys.exe`.

Keys is a local sound designer and writing pad, not a keyboard driver. Nothing plays on startup or when you load a preset.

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

## Build

Use a recent stable Rust MSVC toolchain, Visual Studio C++ build tools and the Windows SDK. The app uses the included `pulse_ui`/egui shell and Windows APIs. Run from this directory:

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
.\release.ps1
```

Tests exercise the synthesizer in memory, input filtering and preset storage; they do not open audio devices. For an ARM64 release, install the matching Rust target and MSVC libraries and pass `-Architecture arm64` to the release script.
