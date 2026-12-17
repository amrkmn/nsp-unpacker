# NSP Unpacker

A cross-platform native desktop GUI (built with Rust + [GPUI Kit](https://gpui-kit.com)) to extract RomFS and ExeFS from Nintendo Switch NSPs using NSTool.
Select multiple base-game, update, and DLC packages and an output folder. Updates are matched automatically, and DLC files stay separate.

> **Disclaimer:** This project is an independent cross-platform Rust/GPUI rewrite following the design and extraction workflow of the original Windows/Python [adombs/nsp-unpacker](https://github.com/adombs/nsp-unpacker) project. It is not affiliated with or endorsed by the original author.

Download builds from [Releases](https://github.com/amrkmn/nsp-unpacker/releases).
Download the external [NSTool executable](https://github.com/jakcron/nstool/releases) separately.

## License

NSP Unpacker is licensed under the [MIT License](LICENSE) (original Python version copyright (c) 2026 adombs).
Third-party software retains its own licenses and notices.

## Credits and third-party licensing

Extraction is powered by **Nintendo Switch Tool (NSTool)**, originally authored by
**Jack (jakcron)**: https://github.com/jakcron/nstool.
NSTool is copyright (c) 2019 Jack and is licensed under the MIT License. Its full, unmodified
v1.9.2 license is preserved in [licenses/NSTool-MIT.txt](licenses/NSTool-MIT.txt).
This project supplies the GUI and automation; NSTool remains a separate external dependency.
This is an independent project and does not imply endorsement by its author.
The GUI's **Credits & licenses** dialog includes the embedded license notices.

Publish only the application source and intended release artifacts. Keep keys, tickets, game NSPs,
and extracted game files out of the repository. The open-source license does not grant rights to
distribute game content or keys or resolve local anti-circumvention rules.

## Running

NSTool remains external: put `nstool` (`nstool.exe` on Windows) next to the binary, put it on `PATH`, or select it with **Browse…**.

1. Select `nstool` (`nstool.exe` on Windows) and your `prod.keys`. Common local paths on Linux, macOS, and Windows are detected automatically, and your selections + theme preference (`System` / `Light` / `Dark`) are saved to `config.json` (`~/.config/nsp-unpacker/config.json` on Linux, `~/Library/Application Support/nsp-unpacker/config.json` on macOS, `%APPDATA%\nsp-unpacker\config.json` on Windows, or next to the executable in portable mode).
2. Add multiple NSPs with **Add NSP files…**, **Paste paths…** (quoted paths work), or drag-and-drop onto the file list.
3. Choose a new or empty output directory and click **Extract**.

The progress bar shows the percentage of files completed in the **current stage**, such as
unpacking an NSP or extracting RomFS. It also shows the current filename and MiB written.
Large files can keep the percentage steady while their MiB counter increases: this is file-count
progress, not a byte percentage or a time estimate. Counting files and reading metadata use an
indeterminate indicator until a file total is available. The stage reaches 100% after NSTool succeeds
and all expected output files are present.

Supply the base NSP together with any update NSPs. NSP Unpacker reads CNMT metadata to identify
base games, updates, and DLC, and chooses the highest version supplied for each title.
All input tickets are passed to NSTool, including the base ticket when extracting an update.
DLC can also be extracted without a base NSP. Inputs must be standard NSPs, not NSZs.

For one base game the output is:

```text
output/
  exefs/                  # updated executable files, including main
  romfs/                  # updated game filesystem
  DLC/<title-id>/romfs/    # separate filesystem for each supplied DLC
  extraction.json         # title IDs, selected versions, and locations
```

Multiple base games get their own title-ID folders. Additional program indices go under
`programs/<index>/`. DLC with multiple Data NCAs has `content-<index>/romfs/` subfolders.
DLC typically contains only RomFS, so it does not get an ExeFS folder.
Entitlement-only DLC has no filesystem; it is noted in the log and manifest without stopping the batch.

Keep enough free space for the unpacked NCAs plus the extracted files. Temporary NCAs are
deleted after success. On failure or cancellation the working directory is retained inside
the output folder for inspection; choose a fresh output folder for the next run.
Your NSPs are read and remain untouched. Updates require their matching base game.

## Building from source

Requires Rust (via `rustup`). On Linux, install the Vulkan, Wayland/X11, `xkbcommon`, and Fontconfig development packages for your distro.

```bash
cargo test --lib
cargo build --release
```

The release binary is output to `target/release/nsp-unpacker` (`target/release/nsp-unpacker.exe` on Windows).
Cross-platform builds for Linux, macOS, and Windows are also automated in [.github/workflows/build.yml](.github/workflows/build.yml).
