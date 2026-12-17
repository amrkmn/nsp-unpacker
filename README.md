# NSP Unpacker

A cross-platform desktop GUI for unpacking Nintendo Switch NSP files into RomFS and ExeFS using [NSTool](https://github.com/jakcron/nstool). Written in Rust with [GPUI Kit](https://gpui-kit.com) for Linux, macOS, and Windows.

> This is an independent Rust rewrite following the design and workflow of [adombs/nsp-unpacker](https://github.com/adombs/nsp-unpacker). It isn't affiliated with or endorsed by the original author.

## Setup

Grab a build from [Releases](https://github.com/amrkmn/nsp-unpacker/releases), and download [NSTool](https://github.com/jakcron/nstool/releases) separately.

Put `nstool` (`nstool.exe` on Windows) next to the app, on your `PATH`, or pick it in the UI. You'll also need your own `prod.keys`.

## Usage

1. Point the app at `nstool` and `prod.keys` (common paths on Linux, macOS, and Windows are detected automatically).
2. Add your `.nsp` files using **Add NSP files…**, **Paste paths…**, or drag-and-drop. You can drop base games, updates, and DLCs in together—the newest update is picked automatically, and DLCs are extracted separately.
3. Pick an empty output folder and click **Extract**.

Your `nstool` path, `prod.keys` path, and theme (`System`, `Light`, or `Dark`) are saved to `config.json`:
- **Linux:** `~/.config/nsp-unpacker/config.json`
- **macOS:** `~/Library/Application Support/nsp-unpacker/config.json`
- **Windows:** `%APPDATA%\nsp-unpacker\config.json`
- **Portable:** place a `config.json` next to the binary to keep settings local.

### Output layout

For a single base game:

```text
output/
  exefs/                  # updated executable files (including main)
  romfs/                  # updated game files
  DLC/<title-id>/romfs/   # separate RomFS for each DLC
  extraction.json         # title IDs, versions, and output paths
```

Multiple base games get separate `<title-id>/` folders. Extra program NCAs go under `programs/<index>/`, and multi-NCA DLCs go under `content-<index>/romfs/`. Entitlement-only DLCs are noted in the log without stopping the batch.

A few notes:
- Only standard `.nsp` files are supported (not `.nsz`).
- Updates need their matching base game; DLCs can be extracted on their own.
- Make sure you have enough free space for both temporary NCAs and the extracted files. Temporary files are cleaned up on success, or left in the output folder if a run fails or gets cancelled.

## Building from source

Install Rust via `rustup`. On Linux, you'll also need the Vulkan, Wayland/X11, `xkbcommon`, and Fontconfig dev packages.

```bash
cargo test --lib
cargo build --release
```

The binary is written to `target/release/nsp-unpacker` (`target/release/nsp-unpacker.exe` on Windows).

## Credits & License

Licensed under the [MIT License](LICENSE).

- Follows the original Windows/Python [adombs/nsp-unpacker](https://github.com/adombs/nsp-unpacker) by adombs.
- Uses [NSTool](https://github.com/jakcron/nstool) by Jack (jakcron), MIT License (preserved in [licenses/NSTool-MIT.txt](licenses/NSTool-MIT.txt)).

This repo only contains the app source—no keys, tickets, or game files.
