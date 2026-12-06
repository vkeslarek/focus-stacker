# Focus Stacker

**Turn a folder of focus brackets into sharp, 16-bit TIFFs, in a batch, without sorting a single file by hand.**

Macro and product shots often need a dozen frames, each focused a little deeper, to get the
whole subject sharp. Those brackets end up mixed with every other photo on the card. Focus
Stacker finds the brackets for you, lines the frames up, leaves out the ones where something
moved, and fuses each bracket into one image that is sharp from front to back.

It is a native desktop app for Windows and Linux, written in Rust.

![Grouped focus brackets in the main window](docs/screenshots/main.png)

## What it does

### 1. Finds your brackets

Open a folder and press **Group Automatically**. The app looks at the photos, which can be RAW
files and ordinary images mixed together, and puts each focus bracket in its own group. Photos
that belong to no bracket stay in **Ungrouped**.

Nothing has to be perfect: select frames to make a **new group from the selection**, drag
frames between groups, remove a frame from its group or delete a whole group. A thumbnail slider
sets how big the frames show.

### 2. Stacks a whole batch at once

Tick the groups you want and press **Focus stacking**. A three-step wizard runs the whole batch.

- **Frames:** turn off any frame you already know you don't want.
- **Method:** pick how the frames are aligned and how they are fused. The settings apply to
  every group in the batch, and **Reset to defaults** is always one click away.
- **Processing:** watch each group go through *Align → Check frames → Fuse*.

![The Method step: alignment and fusion settings for the whole batch](docs/screenshots/method.png)

**Alignment.** Refocusing makes each frame slightly larger or smaller (focus breathing), so the
frames must be lined up before they are fused.

| Mode | When to use it |
|---|---|
| **Auto** (default) | Tries the simple models first and moves up only when the frames don't line up |
| **Reposition** | Shift only: a rail or stage that moves without focus breathing |
| **Scale + translation** | Shift and zoom: a still subject with focus breathing, the usual macro case |
| **Similarity** | Adds rotation: handheld sequences, or a stage that twists slightly |
| **Perspective** | Full perspective correction for tilted setups |

**Fusion.**

| Method | What it does | Settings |
|---|---|---|
| **Depth map** (default) | Picks the sharpest frame for each spot and blends the seams | Smoothing radius, transition width |
| **Pyramid** | Merges detail band by band. It keeps fine, overlapping detail such as hair and bristles | Pyramid levels, activity window |

### 3. Leaves out frames that would ruin the result

A frame where the subject moved, the camera shifted, or a stray shot from another scene slipped
in would leave ghosts and detached fragments in the result. After aligning each group at full
resolution, the app checks every frame against the rest:

- **Excluded:** the frame does not match the scene, so it is left out automatically.
- **Suspect:** part of the frame moved. It is still used, and the app points you to the area to
  check in the result.

You keep the last word. Flip any frame between *used* and *left out*, then press **Re-fuse
group**. That reuses the alignment it already has and only redoes the fusion, so it is quick.

![The batch summary, with excluded and suspect frames and a failed group](docs/screenshots/done.png)

### 4. Writes 16-bit TIFFs you can keep editing

Each group becomes one **16-bit TIFF** (deflate-compressed) in a `stacked/` folder beside your
photos, named after the group's first frame, for example `stacked/IMG_0001_stack.tif`.
Existing files are never overwritten: a second run writes `_stack-2.tif`, then `_stack-3.tif`.
When a group fails, for example because its frames could not be aligned, the rest of the batch
still finishes and the summary says what went wrong.

## Inputs

- **RAW:** CR2, CR3, NEF, ARW, RAF, ORF, RW2, DNG, PEF and SRW, decoded with LibRaw at 16 bits
  with the camera's white balance and no auto-brightening.
- **Images:** JPEG, TIFF and PNG.
- A group may mix RAW and non-RAW frames. Extensions are case-insensitive.

## Built to run on an ordinary desktop

- **Bounded memory:** fusion works in horizontal strips, so the peak memory use stays bounded
  however many megapixels your camera has. It was built and tested on a machine with 8 GB of RAM.
- **Fast decoding:** frames are decoded once and cached on disk for the run. The cache is
  removed when the batch ends or is cancelled.
- **Your choice of theme:** dark and light themes.

## Under the hood

| Part | Used for |
|---|---|
| [LibRaw](https://www.libraw.org/) | RAW decoding |
| [libvips](https://www.libvips.org/) | Image loading, thumbnails and TIFF writing |
| [OpenCV](https://opencv.org/) | Feature matching, RANSAC and ECC alignment |
| Rust | Grouping, the frame check and fusion, in `stacker-core` |
| gpui | The user interface, in `stacker-ui` |

## Run a package

Packages are built on Linux with `packaging/package-windows.sh` and `packaging/package-linux.sh`
and land in `dist/`.

- **Windows:** unzip `focus-stacker-<version>-windows-x86_64.zip` anywhere and run
  `focus-stacker.exe`. The DLLs beside it are part of the program; keep them in the same folder.
  `focus-stacker.exe --version` prints the program and library versions, and
  `focus-stacker.exe --licenses` prints the third-party notices.
- **Linux:** unpack `focus-stacker-<version>-linux-x86_64.tar.gz` anywhere and run
  `./focus-stacker`. The `lib/` folder beside it holds the bundled libraries; keep it there.

## Build from source

You need Rust (stable), a C/C++ toolchain, and the development packages of LibRaw, libvips and
OpenCV 4.

```sh
cargo run --release -p stacker-ui
```

## Contributing

**Focus Stacker is a summer project, and contributions are very welcome.** Found a bug, have a
camera whose RAW files misbehave, or want a feature? Open an issue. Want to fix it yourself?
Fork the repository, make your change on a branch, and open a pull request. Anyone can
contribute, whatever their experience.

- Read [AGENTS.md](AGENTS.md) for the layout of the code, [ARCHITECTURE.md](ARCHITECTURE.md) for the
  path of the data and the type that owns each stage, and
  [docs/rust-practices.md](docs/rust-practices.md) for the code rules.
- Before you open a PR, run `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test -p stacker-core`, `cargo test -p stacker-ui --features fixtures` and
  `cargo test -p code-rules` (the guards of the code rules). The CI runs the
  same checks on every pull request.
- **AI-assisted development is welcome.** This project is built with AI coding agents, and
  your PR can be too. Use Claude, Copilot, Cursor or whatever helps you. Read what you send,
  make sure the checks pass, and say in the PR what you tested.
- Keep a PR to one change. Small PRs are reviewed faster.
- Every PR is reviewed by the maintainer, and it is merged once it is approved.
- By contributing you agree that your code is licensed LGPL-3.0-or-later, like the rest of the
  source.

Each merge into `main` builds the Windows and Linux packages. When the version in `Cargo.toml` is
new, the merge also publishes them as a GitHub release.

## System requirements

- **Linux:** x86_64 with glibc 2.39 or newer (the floor the package script prints; the build host
  runs Debian 13), and a Vulkan driver for the window.
- **Windows:** Windows 10 22H2 or Windows 11, x64, with a GPU that supports Direct3D 11. The
  Universal CRT ships with both, so nothing needs installing.
- Image processing runs on the CPU. The GPU is used only to draw the window.

## Licence

The project's own source code is licensed LGPL-3.0-or-later (`COPYING.LESSER`, with the GPL-3.0
text in `COPYING`). Each package bundles libraries (libvips with its codecs, fftw, libtiff,
LibRaw, GLib, OpenCV and more), some of them GPL. Each package as a whole is therefore
distributed under the terms of the GPL-3.0. `LICENSES/THIRD-PARTY-NOTICES.txt` lists every library and
Rust crate with its version and licence, and `LICENSES/` holds the licence texts, including the
GPL-3.0.

## Replace a bundled library

The libraries are ordinary shared libraries beside the program (DLLs next to
`focus-stacker.exe`; `.so` files in `lib/` on Linux). To use your own build of an LGPL library,
such as libvips or LibRaw, build a compatible version (same major version and soname) and
overwrite the file named in `LICENSES/THIRD-PARTY-NOTICES.txt`. The program loads the file in its own
folder first.
