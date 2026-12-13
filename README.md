## Download the Android tablet test APK

[Download SolidCraft PenTouch Test APK — sketch corners and tablet controls (arm64, Android 9+)](https://github.com/thesuperced/solidcraftAndroid/raw/refs/heads/feat/android-pen-touch-keypad/artifacts/android/solidcraft-sketch-corners-arm64.apk)

[Windows tablet updater](tools/android/update-tablet.ps1) · [New controls and tablet test steps](docs/android-sketch-corners-testing.md)

Installs beside your original SolidCraft. [Build report, checksum and tablet testing details](artifacts/android/README.md).

> **This is an Android fork.** Upstream is
> [tangency-labs/solidcraft](https://github.com/tangency-labs/solidcraft); this fork adds a native
> Android build for tablets (arm64, no browser/WebView) and the touch and pen input a tablet needs.
> The `android-latest` branch tracks upstream `main`.
>
> Added here:
> - `apps/solidcraft-android` — a `cargo-apk2` cdylib host: `NativeActivity` subclass for SAF and the
>   on-screen keyboard, wgpu render state wired into the viewport, wgpu/Vulkan on the device.
> - **Touch navigation** — one finger orbits, two fingers pan, a pinch zooms around the fingers.
> - **Pen** — a stylus hovering above the glass moves the pointer (preview before touching), and a
>   palm resting on the screen is ignored while the pen is down.
> - **Files** — open and save `.solidcraft` designs through the Android document picker.
> - Optional loopback control server (`ui.inspect`, `engine.execute`, `ui.screenshot`, …) for
>   scripted testing on the device.
>
> Build (macOS or Linux with the NDK, JDK 21 and `cargo-apk2`):
> `cd apps/solidcraft-android && cargo apk2 build --release --target aarch64-linux-android`
>
> **Signing keys are not in this repository** — create your own `keys/*.jks` and add
> `[package.metadata.android.signing.release]` to the app's `Cargo.toml`.

### Keeping up with upstream

Upstream ships often. This fork merges upstream into the Android branch instead of rebasing, so the
public branch only ever moves forward:

```sh
tools/android/sync-upstream.sh check     # what is new upstream (read-only)
tools/android/sync-upstream.sh update    # fetch + merge upstream main
tools/android/sync-upstream.sh build     # release APK
tools/android/sync-upstream.sh all       # update and build
```

`Cargo.lock` conflicts resolve themselves (upstream's copy wins, cargo regenerates it). A conflict in
`crates/ui-egui/src/navigation.rs` or `viewport.rs` means upstream touched the same code as the touch
navigation: keep this fork's touch blocks, take upstream's surrounding changes.

The SAF, IME and system-font bridges come from
[MostafaXS1/artcraft-android](https://github.com/MostafaXS1/artcraft-android) (MIT), which keeps fixing
them. They are pinned in `apps/solidcraft-android/.artcraft-templates-commit`:

```sh
tools/android/sync-artcraft-templates.sh check   # diff against the pinned commit
tools/android/sync-artcraft-templates.sh apply   # take the new templates (regenerates the activity)
```

`apply` rewrites `SafActivity.java` with this app's package, class and log tag, then the APK needs a
rebuild.


<p align="center">
  <img src="assets/icons/app/linux/exports/hicolor/256x256/apps/io.tangencylabs.solidcraft.png" width="96" height="96" alt="SolidCraft" />
</p>

<h1 align="center">SolidCraft</h1>

<p align="center">
  <strong>Open-source parametric 3D CAD for Windows, macOS, Linux and the web.</strong>
</p>

<p align="center">
  <a href="https://solidcraft.io">Website</a> ·
  <a href="https://solidcraft.io/download">Download</a> ·
  <a href="https://solidcraft.io/app">Try it in the browser</a> ·
  <a href="https://docs.solidcraft.io/">Documentation</a> ·
  <a href="https://discord.gg/FtU4NQNVDH">Discord</a>
</p>

<p align="center">
  <a href="https://github.com/tangency-labs/solidcraft/actions/workflows/ci.yml?query=branch%3Amain"><img src="https://github.com/tangency-labs/solidcraft/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI" /></a>
  <a href="https://solidcraft.io/download"><img src="https://img.shields.io/endpoint?url=https://solidcraft.io/badges/downloads.json" alt="Downloads" /></a>
  <a href="#licence"><img src="https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-67ac09" alt="Licence: MIT OR Apache-2.0" /></a>
  <a href="https://discord.gg/FtU4NQNVDH"><img src="https://img.shields.io/badge/Discord-join-5865F2?logo=discord&logoColor=white" alt="Discord" /></a>
</p>

![SolidCraft modelling a Raspberry Pi 4 case from an empty design, then one height change in Parameters that rebuilds everything](docs/screenshots/demo.gif)

## Download

- **Windows:** the [installer](https://github.com/tangency-labs/solidcraft/releases/latest/download/solidcraft-windows-x64.msi).
- **macOS:** [Apple silicon](https://github.com/tangency-labs/solidcraft/releases/latest/download/solidcraft-macos-aarch64.dmg) or [Intel](https://github.com/tangency-labs/solidcraft/releases/latest/download/solidcraft-macos-x86_64.dmg).
- **Linux:** the [AppImage](https://github.com/tangency-labs/solidcraft/releases/latest/download/solidcraft-linux-x86_64.AppImage), or the [apt repository](https://docs.solidcraft.io/guide/getting-started.html#linux-apt-repository) on Debian and Ubuntu.
- **Web:** [try it in your browser](https://solidcraft.io/app), no install.

Every other package (ARM64, Snap, Flatpak, .deb, .rpm, portable) is on the [downloads page](docs/downloads.md).

## Features

- **Part modelling:** constrained sketches, extrude, revolve, sweep, loft, fillet, shell, holes, threads and patterns on an editable timeline, driven by parameters.
- **Surfaces:** lofts, boundaries, patches, blends, trim, stitch and thicken, plus freeform Forms.
- **Sheet metal:** flanges, hems, tabs, unfold and refold, flat patterns to DXF.
- **Plastic parts:** bosses, lips and snap fits.
- **Weldments:** frame members from a profile library, gussets, end caps, copes and welds.
- **Assemblies:** joints, gears and cams, motion studies, interference checks, exploded views and a bill of materials.
- **Drawings:** views, sections, dimensions, balloons and title blocks, out to PDF, SVG, PNG or DXF.
- **Files:** STEP, IGES, 3MF, STL, OBJ, glTF and OpenUSD in and out; FreeCAD and Rhino files in; URDF out for robotics.
- **3D printing:** Send to Slicer in one click.
- **Rendering:** product images with materials, studio lights and HDR environments.
- **AI agents:** a built-in MCP server and an Agent chat panel for the agent or model you choose.
- **Plugins:** add commands, importers and themes, sandboxed in WebAssembly.
- **Scripting:** every action is a command you can script from the CLI or Python.

## For developers

- **Build:** install Rust and run `cargo run --release -p solidcraft`. More in [docs/building.md](docs/building.md).
- **Docs:** the user and developer guide is at [docs.solidcraft.io](https://docs.solidcraft.io/); every command is listed in [docs/features.md](docs/features.md).
- **Agents and MCP:** [docs/mcp.md](docs/mcp.md). Plugins: [docs/plugin-runtime.md](docs/plugin-runtime.md).
- **Contributing:** see [CONTRIBUTING.md](CONTRIBUTING.md); open work is in [GitHub issues](https://github.com/tangency-labs/solidcraft/issues).

## Sponsors

[![CI powered by Blacksmith](docs/sponsors/blacksmith-ci-powered.png)](https://www.blacksmith.sh)

SolidCraft's CI runs on [Blacksmith](https://www.blacksmith.sh), which sponsors its CI minutes.

## Disclaimer

Provided as is, without warranty, liability or indemnity: read [DISCLAIMER.md](DISCLAIMER.md).

## Licence

MIT OR Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
The SolidCraft name, logo and icon artwork are licensed separately under [LICENSE-BRAND](LICENSE-BRAND);
[ATTRIBUTION.md](ATTRIBUTION.md) lists the licence of every asset file.

SolidCraft is independent and not affiliated with, sponsored by or endorsed by any other CAD vendor.
Other product names are trademarks of their respective owners, named only to describe compatibility
(see [NOTICE](NOTICE)).
