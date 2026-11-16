# Third-Party Software Notices and Licenses

> **J2V** is proprietary / source-available software owned by **ThinTake (OPC) Private Limited**.
> For licensing terms governing the J2V engine itself, see [`LICENSE`](LICENSE).

This document provides notice, attribution, and license details for third-party open-source
software, fonts, icons, AI models, and graphics libraries incorporated into or used by J2V.

---

## Table of Contents

1. [Mozilla Public License 2.0 (MPL-2.0) Notice & Source Availability](#1-mozilla-public-license-20-mpl-20-notice--source-availability)
2. [Graphics & Rendering Subsystems (Google Skia, FreeType, HarfBuzz)](#2-graphics--rendering-subsystems)
3. [Vendored 3D Subsystem (Kiss3d)](#3-vendored-3d-subsystem-kiss3d)
4. [Bundled Fonts & Trademark Notices](#4-bundled-fonts--trademark-notices)
5. [Bundled Icon Packs](#5-bundled-icon-packs)
6. [AI Models & Speech Processing Terms](#6-ai-models--speech-processing-terms)
7. [External Tool Invocation (FFmpeg)](#7-external-tool-invocation-ffmpeg)
8. [Complete Rust Crates Inventory](#8-complete-rust-crates-inventory)
9. [Common License Texts](#9-common-license-texts)

---

## 1. Mozilla Public License 2.0 (MPL-2.0) Notice & Source Availability

Certain components of J2V are licensed under the **Mozilla Public License, Version 2.0 (MPL-2.0)**.
Under Section 3.3 of the MPL-2.0, J2V combines these components into a **Larger Work** without
altering the licensing of the surrounding J2V engine.

Under Section 3.2 of the MPL-2.0, recipients of executable distributions are informed that the source
code for all MPL-covered files is freely available upstream without modification:

| Component | Upstream Repository | License | Purpose in J2V |
| :--- | :--- | :--- | :--- |
| **Symphonia** (and codecs) | [github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) | MPL-2.0 | Pure Rust audio demuxing and decoding (MP3, AAC, FLAC, WAV, OGG) |
| **LightningCSS** | [github.com/parcel-bundler/lightningcss](https://github.com/parcel-bundler/lightningcss) | MPL-2.0 | High-performance CSS tokenization, AST parser, and selector matching |
| **cssparser** | [github.com/servo/rust-cssparser](https://github.com/servo/rust-cssparser) | MPL-2.0 | CSS token stream parser |
| **Smartstring** | [github.com/bodil/smartstring](https://github.com/bodil/smartstring) | MPL-2.0+ | Compact string allocation optimization |

J2V uses these libraries as unmodified dependencies obtained via standard package managers (`crates.io`).
Full text of the MPL-2.0 is provided in [Section 9.5](#95-mozilla-public-license-20-mpl-20).

---

## 2. Graphics & Rendering Subsystems

### Google Skia
- **License**: BSD-3-Clause (`Copyright (c) 2011 Google LLC`)
- **Bindings**: `skia-safe` (MIT License, `Copyright (c) 2019-2026 Long Huynh Huu and rust-skia contributors`)
- **Description**: J2V utilizes Google Skia for 2D hardware-accelerated rasterization, path operations, canvas shaders, and color management.

### The FreeType Project
- **License**: FreeType Project License (FTL) / GPLv2 dual-license.
- **Attribution Statement**: *Portions of this software are copyright © 1996-2026 The FreeType Project (www.freetype.org). All rights reserved.*

### HarfBuzz
- **License**: MIT-style permissive license (`Copyright © 2010,2011,2012 Google, Inc.; Copyright © 2012 Mozilla Foundation; Copyright © 2011 Codethink Limited`).
- **Description**: Used for high-quality Unicode text shaping and OpenType font layout.

### ICU (International Components for Unicode)
- **License**: Unicode License (Unicode-DFS-2016 / Unicode-3.0, `Copyright © 1991-2026 Unicode, Inc.`).
- **Description**: Used for Unicode normalization, segmentation, and bidirectional text algorithms.

---

## 3. Vendored 3D Subsystem (Kiss3d)

J2V includes a customized vendored build of `kiss3d` under [`vendor/kiss3d/`](vendor/kiss3d/)
with thread-safety and DirectX 12 fallback patches (documented in [`vendor/PATCHES.md`](vendor/PATCHES.md)).

```
Copyright (c) 2013, Sébastien Crozet
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the author nor the names of its contributors may be used
   to endorse or promote products derived from this software without specific
   prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

---

## 4. Bundled Fonts & Trademark Notices

J2V bundles select open-source variable fonts in [`assets/fonts/`](assets/fonts/) to provide
deterministic, platform-independent text rendering across Linux, macOS, and Windows.
All bundled fonts are licensed under the **SIL Open Font License, Version 1.1 (OFL-1.1)**:

- **Google Sans** (`assets/fonts/Google_Sans/`):
  - Copyright: *Copyright 2025 The Google Sans Project Authors (github.com/googlefonts/googlesans)*
  - License: SIL Open Font License 1.1 ([`OFL.txt`](assets/fonts/Google_Sans/OFL.txt)).
  - **Trademark Notice**: *“Google” and “Google Sans” are registered trademarks of Google LLC.* Under the OFL, modified versions may not use Reserved Font Names without explicit written permission.
- **Noto Sans Family** (`assets/fonts/Noto_*`):
  - Includes `Noto Sans Mono`, `Noto Sans JP`, `Noto Sans KR`, `Noto Sans SC`, `Noto Sans TC`, `Noto Sans Symbols`, and `Noto Color Emoji`.
  - Copyright: *Copyright 2022 The Noto Project Authors (github.com/notofonts)*
  - License: SIL Open Font License 1.1.
- **New Computer Modern** (bundled in dynamic math plugin `j2v-math` via `typst-assets`):
  - Copyright: *Copyright (c) 2019-2023 Antonis Tsolomitis*
  - License: SIL Open Font License 1.1 / GUST Font License.

---

## 5. Bundled Icon Packs

J2V includes an offline, vendored binary icon archive ([`crates/j2v-icons/data/icons.pack`](crates/j2v-icons/data/icons.pack))
compiled from upstream open-source icon sets. Specific terms are documented in [`crates/j2v-icons/data/LICENSES.md`](crates/j2v-icons/data/LICENSES.md):

| Icon Set | Upstream | License | Attribution & Terms |
| :--- | :--- | :--- | :--- |
| **Lucide** | [github.com/lucide-icons/lucide](https://github.com/lucide-icons/lucide) | ISC | Copyright (c) Lucide Contributors |
| **Tabler Icons** | [github.com/tabler/tabler-icons](https://github.com/tabler/tabler-icons) | MIT | Copyright (c) 2020-2026 Paweł Kuna |
| **Simple Icons** | [github.com/simple-icons/simple-icons](https://github.com/simple-icons/simple-icons) | CC0-1.0 | Vector artwork is CC0 (Public Domain). **Brand logos remain the trademarks of their respective owners.** Inclusion does not imply endorsement. |
| **Material Symbols** | [github.com/google/material-design-icons](https://github.com/google/material-design-icons) | Apache-2.0 | Copyright (c) Google LLC |

---

## 6. AI Models & Speech Processing Terms

### Meta MMS Forced Aligner (`services/aligner/`)
- **Model**: `onnx-community/mms-300m-1130-forced-aligner-ONNX` (Meta AI).
- **License**: **Creative Commons Attribution-NonCommercial 4.0 (CC-BY-NC 4.0)**.
- **Usage Notice**: J2V **never bundles** these model weights in repository checkouts or release binaries. When users run the optional Docker alignment service, the weights are fetched at runtime. **Due to the CC-BY-NC 4.0 license, using this optional alignment container for commercial client work or commercial SaaS pipelines is prohibited by Meta without an explicit commercial license.** J2V's core renderer operates independently using fallback word-count reading pace estimation when this service is not present.

### Supertonic TTS (`services/supertonic/`)
- **Model**: `supertonic-3` (Supertone).
- **License**: Python code is MIT; model weights are licensed under the **BigScience Open Responsible AI License (Open RAIL-M)**.
- **Usage Notice**: Open RAIL-M allows commercial generation but imposes strict behavioral restrictions against deceptive impersonation, deepfakes without consent, or unlawful audio generation.

---

## 7. External Tool Invocation (FFmpeg)

J2V interacts with FFmpeg exclusively by spawning external CLI subprocesses (`ffmpeg` / `ffmpeg.exe`)
and streaming uncompressed YUV video and PCM audio frames over standard OS pipes (`stdin`/`stdout`).

- **No Static or Dynamic Linking**: J2V does not link against `libavcodec`, `libavformat`, or `libavutil` at compile time.
- **System Prerequisite**: Users provide their own installed FFmpeg binary on `PATH`.
- When distributing pre-packaged container images (e.g., Docker) containing FFmpeg, the container image retains FFmpeg's respective LGPLv2.1 / GPLv2/v3 license terms depending on build configuration.

---

## 8. Complete Rust Crates Inventory

The following 858 third-party crates are included in J2V's dependency graph:

| Crate | Version | License | Repository |
| :--- | :--- | :--- | :--- |
| `ab_glyph` | `0.2.32` | Apache-2.0 | [https://github.com/alexheretic/ab-glyph](https://github.com/alexheretic/ab-glyph) |
| `ab_glyph_rasterizer` | `0.1.10` | Apache-2.0 | [https://github.com/alexheretic/ab-glyph](https://github.com/alexheretic/ab-glyph) |
| `adler2` | `2.0.1` | 0BSD OR MIT OR Apache-2.0 | [https://github.com/oyvindln/adler2](https://github.com/oyvindln/adler2) |
| `ahash` | `0.8.12` | MIT OR Apache-2.0 | [https://github.com/tkaitchuck/ahash](https://github.com/tkaitchuck/ahash) |
| `aho-corasick` | `1.1.5` | Unlicense OR MIT | [https://github.com/BurntSushi/aho-corasick](https://github.com/BurntSushi/aho-corasick) |
| `aligned` | `0.4.3` | MIT OR Apache-2.0 | [https://github.com/rust-embedded-community/aligned](https://github.com/rust-embedded-community/aligned) |
| `aligned-vec` | `0.6.4` | MIT | [https://github.com/sarah-ek/aligned-vec/](https://github.com/sarah-ek/aligned-vec/) |
| `allocator-api2` | `0.2.21` | MIT OR Apache-2.0 | [https://github.com/zakarumych/allocator-api2](https://github.com/zakarumych/allocator-api2) |
| `android-activity` | `0.6.1` | MIT OR Apache-2.0 | [https://github.com/rust-mobile/android-activity](https://github.com/rust-mobile/android-activity) |
| `android-properties` | `0.2.2` | MIT | [https://github.com/miklelappo/android-properties](https://github.com/miklelappo/android-properties) |
| `android_system_properties` | `0.1.6` | MIT OR Apache-2.0 | [https://github.com/nical/android_system_properties](https://github.com/nical/android_system_properties) |
| `annotate-snippets` | `0.12.16` | MIT OR Apache-2.0 | [https://github.com/rust-lang/annotate-snippets-rs](https://github.com/rust-lang/annotate-snippets-rs) |
| `anstream` | `1.0.0` | MIT OR Apache-2.0 | [https://github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `anstyle` | `1.0.14` | MIT OR Apache-2.0 | [https://github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `anstyle-parse` | `1.0.0` | MIT OR Apache-2.0 | [https://github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `anstyle-query` | `1.1.5` | MIT OR Apache-2.0 | [https://github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `anstyle-wincon` | `3.0.11` | MIT OR Apache-2.0 | [https://github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `anyhow` | `1.0.104` | MIT OR Apache-2.0 | [https://github.com/dtolnay/anyhow](https://github.com/dtolnay/anyhow) |
| `approx` | `0.5.1` | Apache-2.0 | [https://github.com/brendanzab/approx](https://github.com/brendanzab/approx) |
| `ar_archive_writer` | `0.5.3` | Apache-2.0 WITH LLVM-exception | [https://github.com/rust-lang/ar_archive_writer](https://github.com/rust-lang/ar_archive_writer) |
| `arbitrary` | `1.5.0` | MIT OR Apache-2.0 | [https://github.com/rust-fuzz/arbitrary/](https://github.com/rust-fuzz/arbitrary/) |
| `arg_enum_proc_macro` | `0.3.4` | MIT | [https://github.com/lu-zero/arg_enum_proc_macro](https://github.com/lu-zero/arg_enum_proc_macro) |
| `arrayref` | `0.3.9` | BSD-2-Clause | [https://github.com/droundy/arrayref](https://github.com/droundy/arrayref) |
| `arrayvec` | `0.7.8` | MIT OR Apache-2.0 | [https://github.com/bluss/arrayvec](https://github.com/bluss/arrayvec) |
| `as-raw-xcb-connection` | `1.0.1` | MIT OR Apache-2.0 | [https://github.com/psychon/as-raw-xcb-connection](https://github.com/psychon/as-raw-xcb-connection) |
| `as-slice` | `0.2.1` | MIT OR Apache-2.0 | [https://github.com/japaric/as-slice](https://github.com/japaric/as-slice) |
| `ascii-canvas` | `4.0.0` | Apache-2.0/MIT | [https://github.com/lalrpop/ascii-canvas](https://github.com/lalrpop/ascii-canvas) |
| `ash` | `0.38.0+1.3.281` | MIT OR Apache-2.0 | [https://github.com/ash-rs/ash](https://github.com/ash-rs/ash) |
| `async-trait` | `0.1.92` | MIT OR Apache-2.0 | [https://github.com/dtolnay/async-trait](https://github.com/dtolnay/async-trait) |
| `atomic-waker` | `1.1.2` | Apache-2.0 OR MIT | [https://github.com/smol-rs/atomic-waker](https://github.com/smol-rs/atomic-waker) |
| `audio-codec-algorithms` | `0.8.1` | 0BSD OR Apache-2.0 | [https://github.com/karip/audio-codec-algorithms](https://github.com/karip/audio-codec-algorithms) |
| `audioadapter` | `5.0.0` | MIT OR Apache-2.0 | [https://github.com/HEnquist/audioadapter-rs](https://github.com/HEnquist/audioadapter-rs) |
| `audioadapter-buffers` | `5.2.0` | MIT OR Apache-2.0 | [https://github.com/HEnquist/audioadapter-buffers-rs](https://github.com/HEnquist/audioadapter-buffers-rs) |
| `audioadapter-sample` | `5.2.0` | MIT OR Apache-2.0 | [https://github.com/HEnquist/audioadapter-sample-rs](https://github.com/HEnquist/audioadapter-sample-rs) |
| `autocfg` | `1.5.1` | Apache-2.0 OR MIT | [https://github.com/cuviper/autocfg](https://github.com/cuviper/autocfg) |
| `av-scenechange` | `0.14.1` | MIT | [https://github.com/rust-av/av-scenechange](https://github.com/rust-av/av-scenechange) |
| `av1-grain` | `0.2.5` | BSD-2-Clause | [https://github.com/rust-av/av1-grain](https://github.com/rust-av/av1-grain) |
| `avif-serialize` | `0.8.9` | BSD-3-Clause | [https://github.com/kornelski/avif-serialize](https://github.com/kornelski/avif-serialize) |
| `axum` | `0.8.9` | MIT | [https://github.com/tokio-rs/axum](https://github.com/tokio-rs/axum) |
| `axum-core` | `0.5.6` | MIT | [https://github.com/tokio-rs/axum](https://github.com/tokio-rs/axum) |
| `az` | `1.3.0` | MIT/Apache-2.0 | [https://gitlab.com/tspiteri/az](https://gitlab.com/tspiteri/az) |
| `base64` | `0.13.1` | MIT/Apache-2.0 | [https://github.com/marshallpierce/rust-base64](https://github.com/marshallpierce/rust-base64) |
| `base64` | `0.22.1` | MIT OR Apache-2.0 | [https://github.com/marshallpierce/rust-base64](https://github.com/marshallpierce/rust-base64) |
| `base64` | `0.23.1` | MIT OR Apache-2.0 | [https://github.com/marshallpierce/rust-base64](https://github.com/marshallpierce/rust-base64) |
| `biblatex` | `0.12.0` | MIT OR Apache-2.0 | [https://github.com/typst/biblatex](https://github.com/typst/biblatex) |
| `bincode` | `1.3.3` | MIT | [https://github.com/servo/bincode](https://github.com/servo/bincode) |
| `bindgen` | `0.72.1` | BSD-3-Clause | [https://github.com/rust-lang/rust-bindgen](https://github.com/rust-lang/rust-bindgen) |
| `bit-set` | `0.10.0` | Apache-2.0 OR MIT | [https://github.com/contain-rs/bit-set](https://github.com/contain-rs/bit-set) |
| `bit-set` | `0.8.0` | Apache-2.0 OR MIT | [https://github.com/contain-rs/bit-set](https://github.com/contain-rs/bit-set) |
| `bit-set` | `0.9.1` | Apache-2.0 OR MIT | [https://github.com/contain-rs/bit-set](https://github.com/contain-rs/bit-set) |
| `bit-vec` | `0.8.0` | Apache-2.0 OR MIT | [https://github.com/contain-rs/bit-vec](https://github.com/contain-rs/bit-vec) |
| `bit-vec` | `0.9.1` | Apache-2.0 OR MIT | [https://github.com/contain-rs/bit-vec](https://github.com/contain-rs/bit-vec) |
| `bit_field` | `0.10.3` | Apache-2.0/MIT | [https://github.com/phil-opp/rust-bit-field](https://github.com/phil-opp/rust-bit-field) |
| `bitflags` | `1.3.2` | MIT/Apache-2.0 | [https://github.com/bitflags/bitflags](https://github.com/bitflags/bitflags) |
| `bitflags` | `2.13.2` | MIT OR Apache-2.0 | [https://github.com/bitflags/bitflags](https://github.com/bitflags/bitflags) |
| `bitstream-io` | `4.10.0` | MIT/Apache-2.0 | [https://github.com/tuffy/bitstream-io](https://github.com/tuffy/bitstream-io) |
| `block-buffer` | `0.10.4` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/utils](https://github.com/RustCrypto/utils) |
| `block-buffer` | `0.12.1` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/utils](https://github.com/RustCrypto/utils) |
| `block2` | `0.5.1` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `block2` | `0.6.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `borsh` | `1.8.1` | MIT OR Apache-2.0 | [https://github.com/near/borsh-rs](https://github.com/near/borsh-rs) |
| `built` | `0.8.1` | MIT | [https://github.com/lukaslueg/built](https://github.com/lukaslueg/built) |
| `bumpalo` | `3.20.3` | MIT OR Apache-2.0 | [https://github.com/fitzgen/bumpalo](https://github.com/fitzgen/bumpalo) |
| `by_address` | `1.2.1` | MIT OR Apache-2.0 | [https://github.com/mbrubeck/by_address](https://github.com/mbrubeck/by_address) |
| `bytemuck` | `1.25.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/Lokathor/bytemuck](https://github.com/Lokathor/bytemuck) |
| `bytemuck_derive` | `1.12.1` | Zlib OR Apache-2.0 OR MIT | [https://github.com/Lokathor/bytemuck](https://github.com/Lokathor/bytemuck) |
| `byteorder` | `1.5.0` | Unlicense OR MIT | [https://github.com/BurntSushi/byteorder](https://github.com/BurntSushi/byteorder) |
| `byteorder-lite` | `0.1.0` | Unlicense OR MIT | [https://github.com/image-rs/byteorder-lite](https://github.com/image-rs/byteorder-lite) |
| `bytes` | `1.12.1` | MIT | [https://github.com/tokio-rs/bytes](https://github.com/tokio-rs/bytes) |
| `calloop` | `0.13.0` | MIT | [https://github.com/Smithay/calloop](https://github.com/Smithay/calloop) |
| `calloop-wayland-source` | `0.3.0` | MIT | [https://github.com/smithay/calloop-wayland-source](https://github.com/smithay/calloop-wayland-source) |
| `castaway` | `0.2.4` | MIT | [https://github.com/sagebind/castaway](https://github.com/sagebind/castaway) |
| `cc` | `1.2.67` | MIT OR Apache-2.0 | [https://github.com/rust-lang/cc-rs](https://github.com/rust-lang/cc-rs) |
| `cexpr` | `0.6.0` | Apache-2.0/MIT | [https://github.com/jethrogb/rust-cexpr](https://github.com/jethrogb/rust-cexpr) |
| `cfg-if` | `1.0.5` | MIT OR Apache-2.0 | [https://github.com/rust-lang/cfg-if](https://github.com/rust-lang/cfg-if) |
| `cfg_aliases` | `0.2.2` | MIT | [https://github.com/katharostech/cfg_aliases](https://github.com/katharostech/cfg_aliases) |
| `chacha20` | `0.10.2` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/stream-ciphers](https://github.com/RustCrypto/stream-ciphers) |
| `chinese-number` | `0.7.8` | MIT | [https://github.com/magiclen/chinese-number](https://github.com/magiclen/chinese-number) |
| `chinese-variant` | `1.1.6` | MIT | [https://github.com/magiclen/chinese-variant](https://github.com/magiclen/chinese-variant) |
| `chrono` | `0.4.45` | MIT OR Apache-2.0 | [https://github.com/chronotope/chrono](https://github.com/chronotope/chrono) |
| `ciborium` | `0.2.2` | Apache-2.0 | [https://github.com/enarx/ciborium](https://github.com/enarx/ciborium) |
| `ciborium-io` | `0.2.2` | Apache-2.0 | [https://github.com/enarx/ciborium](https://github.com/enarx/ciborium) |
| `ciborium-ll` | `0.2.2` | Apache-2.0 | [https://github.com/enarx/ciborium](https://github.com/enarx/ciborium) |
| `citationberg` | `0.7.0` | MIT OR Apache-2.0 | [https://github.com/typst/citationberg](https://github.com/typst/citationberg) |
| `clang-sys` | `1.9.1` | Apache-2.0 | [https://github.com/KyleMayes/clang-sys](https://github.com/KyleMayes/clang-sys) |
| `clap` | `4.6.7` | MIT OR Apache-2.0 | [https://github.com/clap-rs/clap](https://github.com/clap-rs/clap) |
| `clap_builder` | `4.6.7` | MIT OR Apache-2.0 | [https://github.com/clap-rs/clap](https://github.com/clap-rs/clap) |
| `clap_derive` | `4.6.7` | MIT OR Apache-2.0 | [https://github.com/clap-rs/clap](https://github.com/clap-rs/clap) |
| `clap_lex` | `1.1.1` | MIT OR Apache-2.0 | [https://github.com/clap-rs/clap](https://github.com/clap-rs/clap) |
| `cobs` | `0.3.0` | MIT OR Apache-2.0 | [https://github.com/jamesmunns/cobs.rs](https://github.com/jamesmunns/cobs.rs) |
| `codespan-reporting` | `0.13.1` | Apache-2.0 | [https://github.com/brendanzab/codespan](https://github.com/brendanzab/codespan) |
| `codex` | `0.3.0` | Apache-2.0 | [https://github.com/typst/codex](https://github.com/typst/codex) |
| `color` | `0.3.3` | Apache-2.0 OR MIT | [https://github.com/linebender/color](https://github.com/linebender/color) |
| `color_quant` | `1.1.0` | MIT | [https://github.com/image-rs/color_quant.git](https://github.com/image-rs/color_quant.git) |
| `colorchoice` | `1.0.5` | MIT OR Apache-2.0 | [https://github.com/rust-cli/anstyle.git](https://github.com/rust-cli/anstyle.git) |
| `combine` | `4.6.9` | MIT | [https://github.com/Marwes/combine](https://github.com/Marwes/combine) |
| `comemo` | `0.5.1` | MIT OR Apache-2.0 | [https://github.com/typst/comemo](https://github.com/typst/comemo) |
| `comemo-macros` | `0.5.1` | MIT OR Apache-2.0 | [https://github.com/typst/comemo](https://github.com/typst/comemo) |
| `compact_str` | `0.10.0` | MIT | [https://github.com/ParkMyCar/compact_str](https://github.com/ParkMyCar/compact_str) |
| `concurrent-queue` | `2.5.0` | Apache-2.0 OR MIT | [https://github.com/smol-rs/concurrent-queue](https://github.com/smol-rs/concurrent-queue) |
| `console` | `0.15.11` | MIT | [https://github.com/console-rs/console](https://github.com/console-rs/console) |
| `const-oid` | `0.10.2` | Apache-2.0 OR MIT | [https://github.com/RustCrypto/formats](https://github.com/RustCrypto/formats) |
| `const-random` | `0.1.18` | MIT OR Apache-2.0 | [https://github.com/tkaitchuck/constrandom](https://github.com/tkaitchuck/constrandom) |
| `const-random-macro` | `0.1.16` | MIT OR Apache-2.0 | [https://github.com/tkaitchuck/constrandom](https://github.com/tkaitchuck/constrandom) |
| `const-str` | `1.1.0` | MIT | [https://github.com/Nugine/const-str](https://github.com/Nugine/const-str) |
| `convert_case` | `0.10.0` | MIT | [https://github.com/rutrum/convert-case](https://github.com/rutrum/convert-case) |
| `convert_case` | `0.6.0` | MIT | [https://github.com/rutrum/convert-case](https://github.com/rutrum/convert-case) |
| `core-foundation` | `0.9.4` | MIT OR Apache-2.0 | [https://github.com/servo/core-foundation-rs](https://github.com/servo/core-foundation-rs) |
| `core-foundation-sys` | `0.8.7` | MIT OR Apache-2.0 | [https://github.com/servo/core-foundation-rs](https://github.com/servo/core-foundation-rs) |
| `core-graphics` | `0.23.2` | MIT OR Apache-2.0 | [https://github.com/servo/core-foundation-rs](https://github.com/servo/core-foundation-rs) |
| `core-graphics-types` | `0.1.3` | MIT OR Apache-2.0 | [https://github.com/servo/core-foundation-rs](https://github.com/servo/core-foundation-rs) |
| `core_detect` | `1.0.0` | MIT/Apache-2.0 | [https://github.com/thomcc/core_detect](https://github.com/thomcc/core_detect) |
| `core_maths` | `0.1.1` | MIT | [https://github.com/robertbastian/core_maths](https://github.com/robertbastian/core_maths) |
| `cpufeatures` | `0.2.17` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/utils](https://github.com/RustCrypto/utils) |
| `cpufeatures` | `0.3.1` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/utils](https://github.com/RustCrypto/utils) |
| `crc32fast` | `1.5.2` | MIT OR Apache-2.0 | [https://github.com/srijs/rust-crc32fast](https://github.com/srijs/rust-crc32fast) |
| `crossbeam-deque` | `0.8.8` | MIT OR Apache-2.0 | [https://github.com/crossbeam-rs/crossbeam](https://github.com/crossbeam-rs/crossbeam) |
| `crossbeam-epoch` | `0.9.21` | MIT OR Apache-2.0 | [https://github.com/crossbeam-rs/crossbeam](https://github.com/crossbeam-rs/crossbeam) |
| `crossbeam-utils` | `0.8.23` | MIT OR Apache-2.0 | [https://github.com/crossbeam-rs/crossbeam](https://github.com/crossbeam-rs/crossbeam) |
| `crunchy` | `0.2.4` | MIT | [https://github.com/eira-fransham/crunchy](https://github.com/eira-fransham/crunchy) |
| `crypto-common` | `0.1.7` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/traits](https://github.com/RustCrypto/traits) |
| `crypto-common` | `0.2.2` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/traits](https://github.com/RustCrypto/traits) |
| `cssparser` | `0.37.0` | MPL-2.0 | [https://github.com/servo/rust-cssparser](https://github.com/servo/rust-cssparser) |
| `cssparser-color` | `0.5.0` | MPL-2.0 | [https://github.com/servo/rust-cssparser](https://github.com/servo/rust-cssparser) |
| `cssparser-macros` | `0.7.1` | MPL-2.0 | [https://github.com/servo/rust-cssparser](https://github.com/servo/rust-cssparser) |
| `csv` | `1.4.0` | Unlicense/MIT | [https://github.com/BurntSushi/rust-csv](https://github.com/BurntSushi/rust-csv) |
| `csv-core` | `0.1.13` | Unlicense/MIT | [https://github.com/BurntSushi/rust-csv](https://github.com/BurntSushi/rust-csv) |
| `cursor-icon` | `1.2.0` | MIT OR Apache-2.0 OR Zlib | [https://github.com/rust-windowing/cursor-icon](https://github.com/rust-windowing/cursor-icon) |
| `darling` | `0.20.11` | MIT | [https://github.com/TedDriggs/darling](https://github.com/TedDriggs/darling) |
| `darling` | `0.24.1` | MIT | [https://github.com/TedDriggs/darling](https://github.com/TedDriggs/darling) |
| `darling_core` | `0.20.11` | MIT | [https://github.com/TedDriggs/darling](https://github.com/TedDriggs/darling) |
| `darling_core` | `0.24.1` | MIT | [https://github.com/TedDriggs/darling](https://github.com/TedDriggs/darling) |
| `darling_macro` | `0.20.11` | MIT | [https://github.com/TedDriggs/darling](https://github.com/TedDriggs/darling) |
| `darling_macro` | `0.24.1` | MIT | [https://github.com/TedDriggs/darling](https://github.com/TedDriggs/darling) |
| `data-encoding` | `2.11.1` | MIT | [https://github.com/ia0/data-encoding](https://github.com/ia0/data-encoding) |
| `data-url` | `0.3.2` | MIT OR Apache-2.0 | [https://github.com/servo/rust-url](https://github.com/servo/rust-url) |
| `deranged` | `0.5.9` | MIT OR Apache-2.0 | [https://github.com/jhpratt/deranged](https://github.com/jhpratt/deranged) |
| `derive_arbitrary` | `1.5.0` | MIT OR Apache-2.0 | [https://github.com/rust-fuzz/arbitrary](https://github.com/rust-fuzz/arbitrary) |
| `derive_builder` | `0.20.2` | MIT OR Apache-2.0 | [https://github.com/colin-kiegel/rust-derive-builder](https://github.com/colin-kiegel/rust-derive-builder) |
| `derive_builder_core` | `0.20.2` | MIT OR Apache-2.0 | [https://github.com/colin-kiegel/rust-derive-builder](https://github.com/colin-kiegel/rust-derive-builder) |
| `derive_builder_macro` | `0.20.2` | MIT OR Apache-2.0 | [https://github.com/colin-kiegel/rust-derive-builder](https://github.com/colin-kiegel/rust-derive-builder) |
| `derive_more` | `2.1.1` | MIT | [https://github.com/JelteF/derive_more](https://github.com/JelteF/derive_more) |
| `derive_more-impl` | `2.1.1` | MIT | [https://github.com/JelteF/derive_more](https://github.com/JelteF/derive_more) |
| `digest` | `0.10.7` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/traits](https://github.com/RustCrypto/traits) |
| `digest` | `0.11.3` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/traits](https://github.com/RustCrypto/traits) |
| `dispatch` | `0.2.0` | MIT | [http://github.com/SSheldon/rust-dispatch](http://github.com/SSheldon/rust-dispatch) |
| `dispatch2` | `0.3.1` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `displaydoc` | `0.2.7` | MIT OR Apache-2.0 | [https://github.com/yaahc/displaydoc](https://github.com/yaahc/displaydoc) |
| `dlib` | `0.5.3` | MIT | [https://github.com/elinorbgr/dlib](https://github.com/elinorbgr/dlib) |
| `document-features` | `0.2.12` | MIT OR Apache-2.0 | [https://github.com/slint-ui/document-features](https://github.com/slint-ui/document-features) |
| `downcast-rs` | `1.2.1` | MIT/Apache-2.0 | [https://github.com/marcianx/downcast-rs](https://github.com/marcianx/downcast-rs) |
| `dpi` | `0.1.2` | Apache-2.0 AND MIT | [https://github.com/rust-windowing/winit](https://github.com/rust-windowing/winit) |
| `dtoa` | `1.0.11` | MIT OR Apache-2.0 | [https://github.com/dtolnay/dtoa](https://github.com/dtolnay/dtoa) |
| `dtoa-short` | `0.3.5` | MPL-2.0 | [https://github.com/upsuper/dtoa-short](https://github.com/upsuper/dtoa-short) |
| `dyn-clone` | `1.0.20` | MIT OR Apache-2.0 | [https://github.com/dtolnay/dyn-clone](https://github.com/dtolnay/dyn-clone) |
| `ecow` | `0.2.6` | MIT OR Apache-2.0 | [https://github.com/typst/ecow](https://github.com/typst/ecow) |
| `either` | `1.19.0` | MIT OR Apache-2.0 | [https://github.com/rayon-rs/either](https://github.com/rayon-rs/either) |
| `ena` | `0.14.4` | MIT OR Apache-2.0 | [https://github.com/rust-lang/ena](https://github.com/rust-lang/ena) |
| `encode_unicode` | `1.0.0` | Apache-2.0 OR MIT | [https://github.com/tormol/encode_unicode](https://github.com/tormol/encode_unicode) |
| `encoding_rs` | `0.8.42` | (Apache-2.0 OR MIT) AND BSD-3-Clause | [https://github.com/hsivonen/encoding_rs](https://github.com/hsivonen/encoding_rs) |
| `enum-ordinalize` | `4.4.2` | MIT | [https://github.com/magiclen/enum-ordinalize](https://github.com/magiclen/enum-ordinalize) |
| `enum-ordinalize-derive` | `4.4.2` | MIT | [https://github.com/magiclen/enum-ordinalize](https://github.com/magiclen/enum-ordinalize) |
| `equator` | `0.4.2` | MIT | [https://github.com/sarah-ek/equator/](https://github.com/sarah-ek/equator/) |
| `equator-macro` | `0.4.2` | MIT | [https://github.com/sarah-ek/equator/](https://github.com/sarah-ek/equator/) |
| `equivalent` | `1.0.2` | Apache-2.0 OR MIT | [https://github.com/indexmap-rs/equivalent](https://github.com/indexmap-rs/equivalent) |
| `errno` | `0.3.14` | MIT OR Apache-2.0 | [https://github.com/lambda-fairy/rust-errno](https://github.com/lambda-fairy/rust-errno) |
| `etcetera` | `0.11.0` | MIT OR Apache-2.0 | [https://github.com/lunacookies/etcetera](https://github.com/lunacookies/etcetera) |
| `euclid` | `0.22.14` | MIT OR Apache-2.0 | [https://github.com/servo/euclid](https://github.com/servo/euclid) |
| `exr` | `1.74.2` | BSD-3-Clause | [https://github.com/johannesvollmer/exrs](https://github.com/johannesvollmer/exrs) |
| `extended` | `0.1.0` | MIT | [https://github.com/depp/extended-rs](https://github.com/depp/extended-rs) |
| `fancy-regex` | `0.16.2` | MIT | [https://github.com/fancy-regex/fancy-regex](https://github.com/fancy-regex/fancy-regex) |
| `fastrand` | `2.5.0` | Apache-2.0 OR MIT | [https://github.com/smol-rs/fastrand](https://github.com/smol-rs/fastrand) |
| `fax` | `0.2.7` | MIT | [https://github.com/pdf-rs/fax](https://github.com/pdf-rs/fax) |
| `fdeflate` | `0.3.7` | MIT OR Apache-2.0 | [https://github.com/image-rs/fdeflate](https://github.com/image-rs/fdeflate) |
| `fearless_simd` | `0.4.1` | Apache-2.0 OR MIT | [https://github.com/linebender/fearless_simd](https://github.com/linebender/fearless_simd) |
| `fearless_simd` | `1.1.0` | Apache-2.0 OR MIT | [https://github.com/linebender/fearless_simd](https://github.com/linebender/fearless_simd) |
| `filetime` | `0.2.29` | MIT/Apache-2.0 | [https://github.com/alexcrichton/filetime](https://github.com/alexcrichton/filetime) |
| `find-msvc-tools` | `0.1.14` | MIT OR Apache-2.0 | [https://github.com/rust-lang/cc-rs](https://github.com/rust-lang/cc-rs) |
| `fixedbitset` | `0.5.7` | MIT OR Apache-2.0 | [https://github.com/petgraph/fixedbitset](https://github.com/petgraph/fixedbitset) |
| `flate2` | `1.1.10` | MIT OR Apache-2.0 | [https://github.com/rust-lang/flate2-rs](https://github.com/rust-lang/flate2-rs) |
| `float-cmp` | `0.9.0` | MIT | [https://github.com/mikedilger/float-cmp](https://github.com/mikedilger/float-cmp) |
| `fnv` | `1.0.7` | Apache-2.0 / MIT | [https://github.com/servo/rust-fnv](https://github.com/servo/rust-fnv) |
| `foldhash` | `0.1.5` | Zlib | [https://github.com/orlp/foldhash](https://github.com/orlp/foldhash) |
| `foldhash` | `0.2.0` | Zlib | [https://github.com/orlp/foldhash](https://github.com/orlp/foldhash) |
| `font-types` | `0.11.3` | MIT OR Apache-2.0 | [https://github.com/googlefonts/fontations](https://github.com/googlefonts/fontations) |
| `font-types` | `0.12.6` | MIT OR Apache-2.0 | [https://github.com/googlefonts/fontations](https://github.com/googlefonts/fontations) |
| `fontconfig-parser` | `0.5.8` | MIT | [https://github.com/Riey/fontconfig-parser](https://github.com/Riey/fontconfig-parser) |
| `fontdb` | `0.23.0` | MIT | [https://github.com/RazrFalcon/fontdb](https://github.com/RazrFalcon/fontdb) |
| `fontdb` | `0.24.0` | MIT | [https://github.com/RazrFalcon/fontdb](https://github.com/RazrFalcon/fontdb) |
| `foreign-types` | `0.5.0` | MIT/Apache-2.0 | [https://github.com/sfackler/foreign-types](https://github.com/sfackler/foreign-types) |
| `foreign-types-macros` | `0.2.4` | MIT/Apache-2.0 | [https://github.com/sfackler/foreign-types](https://github.com/sfackler/foreign-types) |
| `foreign-types-shared` | `0.3.1` | MIT/Apache-2.0 | [https://github.com/sfackler/foreign-types](https://github.com/sfackler/foreign-types) |
| `form_urlencoded` | `1.2.2` | MIT OR Apache-2.0 | [https://github.com/servo/rust-url](https://github.com/servo/rust-url) |
| `futures` | `0.3.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-channel` | `0.3.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-core` | `0.3.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-executor` | `0.3.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-io` | `0.3.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-macro` | `0.3.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-sink` | `0.3.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-task` | `0.3.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `futures-util` | `0.3.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/futures-rs](https://github.com/rust-lang/futures-rs) |
| `generic-array` | `0.14.7` | MIT | [https://github.com/fizyk20/generic-array.git](https://github.com/fizyk20/generic-array.git) |
| `gethostname` | `1.1.0` | Apache-2.0 | [https://codeberg.org/swsnr/gethostname.rs.git](https://codeberg.org/swsnr/gethostname.rs.git) |
| `getrandom` | `0.2.17` | MIT OR Apache-2.0 | [https://github.com/rust-random/getrandom](https://github.com/rust-random/getrandom) |
| `getrandom` | `0.3.4` | MIT OR Apache-2.0 | [https://github.com/rust-random/getrandom](https://github.com/rust-random/getrandom) |
| `getrandom` | `0.4.3` | MIT OR Apache-2.0 | [https://github.com/rust-random/getrandom](https://github.com/rust-random/getrandom) |
| `gif` | `0.14.2` | MIT OR Apache-2.0 | [https://github.com/image-rs/image-gif](https://github.com/image-rs/image-gif) |
| `gl_generator` | `0.14.0` | Apache-2.0 | [https://github.com/brendanzab/gl-rs/](https://github.com/brendanzab/gl-rs/) |
| `glam` | `0.29.3` | MIT OR Apache-2.0 | [https://github.com/bitshifter/glam-rs](https://github.com/bitshifter/glam-rs) |
| `glam` | `0.33.12` | MIT OR Apache-2.0 | [https://github.com/bitshifter/glam-rs](https://github.com/bitshifter/glam-rs) |
| `glamx` | `0.3.1` | MIT OR Apache-2.0 | [https://github.com/dimforge/glamx](https://github.com/dimforge/glamx) |
| `glidesort` | `0.1.2` | MIT OR Apache-2.0 | [https://github.com/orlp/glidesort](https://github.com/orlp/glidesort) |
| `glifo` | `0.1.1` | Apache-2.0 OR MIT | [https://github.com/linebender/vello](https://github.com/linebender/vello) |
| `glob` | `0.3.4` | MIT OR Apache-2.0 | [https://github.com/rust-lang/glob](https://github.com/rust-lang/glob) |
| `glow` | `0.17.0` | MIT OR Apache-2.0 OR Zlib | [https://github.com/grovesNL/glow](https://github.com/grovesNL/glow) |
| `gltf` | `1.4.1` | MIT OR Apache-2.0 | [https://github.com/gltf-rs/gltf](https://github.com/gltf-rs/gltf) |
| `gltf-derive` | `1.4.1` | MIT OR Apache-2.0 | [https://github.com/gltf-rs/gltf](https://github.com/gltf-rs/gltf) |
| `gltf-json` | `1.4.1` | MIT OR Apache-2.0 | [https://github.com/gltf-rs/gltf](https://github.com/gltf-rs/gltf) |
| `glutin_wgl_sys` | `0.6.1` | Apache-2.0 | [https://github.com/rust-windowing/glutin](https://github.com/rust-windowing/glutin) |
| `gpu-allocator` | `0.28.0` | MIT OR Apache-2.0 | [https://github.com/Traverse-Research/gpu-allocator](https://github.com/Traverse-Research/gpu-allocator) |
| `grid` | `0.15.0` | MIT | [https://github.com/becheran/grid](https://github.com/becheran/grid) |
| `guillotiere` | `0.7.0` | MIT/Apache-2.0 | [https://github.com/nical/guillotiere](https://github.com/nical/guillotiere) |
| `half` | `2.7.1` | MIT OR Apache-2.0 | [https://github.com/VoidStarKat/half-rs](https://github.com/VoidStarKat/half-rs) |
| `harfrust` | `0.12.0` | MIT | [https://github.com/harfbuzz/harfrust](https://github.com/harfbuzz/harfrust) |
| `hashbrown` | `0.15.5` | MIT OR Apache-2.0 | [https://github.com/rust-lang/hashbrown](https://github.com/rust-lang/hashbrown) |
| `hashbrown` | `0.16.1` | MIT OR Apache-2.0 | [https://github.com/rust-lang/hashbrown](https://github.com/rust-lang/hashbrown) |
| `hashbrown` | `0.17.1` | MIT OR Apache-2.0 | [https://github.com/rust-lang/hashbrown](https://github.com/rust-lang/hashbrown) |
| `hayagriva` | `0.10.1` | MIT OR Apache-2.0 | [https://github.com/typst/hayagriva](https://github.com/typst/hayagriva) |
| `hayro` | `0.7.1` | Apache-2.0 OR MIT | [https://github.com/LaurenzV/hayro](https://github.com/LaurenzV/hayro) |
| `hayro-ccitt` | `0.3.0` | Apache-2.0 OR MIT | [https://github.com/LaurenzV/hayro](https://github.com/LaurenzV/hayro) |
| `hayro-ccitt` | `0.4.0` | Apache-2.0 OR MIT | [https://github.com/LaurenzV/hayro](https://github.com/LaurenzV/hayro) |
| `hayro-cmap` | `0.1.0` | Apache-2.0 OR MIT | [https://github.com/LaurenzV/hayro](https://github.com/LaurenzV/hayro) |
| `hayro-interpret` | `0.7.0` | Apache-2.0 OR MIT | [https://github.com/LaurenzV/hayro](https://github.com/LaurenzV/hayro) |
| `hayro-jbig2` | `0.3.1` | Apache-2.0 OR MIT | [https://github.com/LaurenzV/hayro](https://github.com/LaurenzV/hayro) |
| `hayro-jpeg2000` | `0.3.5` | Apache-2.0 OR MIT | [https://github.com/LaurenzV/hayro](https://github.com/LaurenzV/hayro) |
| `hayro-postscript` | `0.1.0` | Apache-2.0 OR MIT | [https://github.com/LaurenzV/hayro](https://github.com/LaurenzV/hayro) |
| `hayro-svg` | `0.7.0` | Apache-2.0 OR MIT | [https://github.com/LaurenzV/hayro](https://github.com/LaurenzV/hayro) |
| `hayro-syntax` | `0.7.2` | Apache-2.0 OR MIT | [https://github.com/LaurenzV/hayro](https://github.com/LaurenzV/hayro) |
| `heck` | `0.5.0` | MIT OR Apache-2.0 | [https://github.com/withoutboats/heck](https://github.com/withoutboats/heck) |
| `hermit-abi` | `0.5.3` | MIT OR Apache-2.0 | [https://github.com/hermit-os/hermit-rs](https://github.com/hermit-os/hermit-rs) |
| `hound` | `3.5.1` | Apache-2.0 | [https://github.com/ruuda/hound](https://github.com/ruuda/hound) |
| `http` | `1.5.0` | MIT OR Apache-2.0 | [https://github.com/hyperium/http](https://github.com/hyperium/http) |
| `http-body` | `1.1.0` | MIT | [https://github.com/hyperium/http-body](https://github.com/hyperium/http-body) |
| `http-body-util` | `0.1.5` | MIT | [https://github.com/hyperium/http-body](https://github.com/hyperium/http-body) |
| `http-range-header` | `0.4.2` | MIT | [https://github.com/MarcusGrass/parse-range-headers](https://github.com/MarcusGrass/parse-range-headers) |
| `httparse` | `1.10.1` | MIT OR Apache-2.0 | [https://github.com/seanmonstar/httparse](https://github.com/seanmonstar/httparse) |
| `httpdate` | `1.0.3` | MIT OR Apache-2.0 | [https://github.com/pyfisch/httpdate](https://github.com/pyfisch/httpdate) |
| `hybrid-array` | `0.4.15` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/hybrid-array](https://github.com/RustCrypto/hybrid-array) |
| `hyper` | `1.12.0` | MIT | [https://github.com/hyperium/hyper](https://github.com/hyperium/hyper) |
| `hyper-rustls` | `0.27.10` | Apache-2.0 OR ISC OR MIT | [https://github.com/rustls/hyper-rustls](https://github.com/rustls/hyper-rustls) |
| `hyper-util` | `0.1.21` | MIT | [https://github.com/hyperium/hyper-util](https://github.com/hyperium/hyper-util) |
| `hypher` | `0.1.8` | MIT OR Apache-2.0 | [https://github.com/typst/hypher](https://github.com/typst/hypher) |
| `iana-time-zone` | `0.1.65` | MIT OR Apache-2.0 | [https://github.com/strawlab/iana-time-zone](https://github.com/strawlab/iana-time-zone) |
| `iana-time-zone-haiku` | `0.1.2` | MIT OR Apache-2.0 | [https://github.com/strawlab/iana-time-zone](https://github.com/strawlab/iana-time-zone) |
| `icu_collator` | `2.3.1` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_collator_data` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_collections` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_locale` | `2.3.1` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_locale_core` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_locale_data` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_locale_fallback` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_locale_fallback_data` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_normalizer` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_normalizer_data` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_properties` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_properties_data` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_provider` | `2.3.1` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_provider_blob` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_segmenter` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `icu_segmenter_data` | `2.3.0` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `ident_case` | `1.0.1` | MIT/Apache-2.0 | [https://github.com/TedDriggs/ident_case](https://github.com/TedDriggs/ident_case) |
| `idna` | `1.1.0` | MIT OR Apache-2.0 | [https://github.com/servo/rust-url/](https://github.com/servo/rust-url/) |
| `idna_adapter` | `1.2.2` | Apache-2.0 OR MIT | [https://github.com/hsivonen/idna_adapter](https://github.com/hsivonen/idna_adapter) |
| `image` | `0.25.10` | MIT OR Apache-2.0 | [https://github.com/image-rs/image](https://github.com/image-rs/image) |
| `image-webp` | `0.2.4` | MIT OR Apache-2.0 | [https://github.com/image-rs/image-webp](https://github.com/image-rs/image-webp) |
| `imagesize` | `0.14.0` | MIT | [https://github.com/Roughsketch/imagesize](https://github.com/Roughsketch/imagesize) |
| `imagesize` | `0.15.0` | MIT | [https://github.com/Roughsketch/imagesize](https://github.com/Roughsketch/imagesize) |
| `imgref` | `1.12.3` | CC0-1.0 OR Apache-2.0 | [https://github.com/kornelski/imgref](https://github.com/kornelski/imgref) |
| `indexmap` | `2.14.2` | Apache-2.0 OR MIT | [https://github.com/indexmap-rs/indexmap](https://github.com/indexmap-rs/indexmap) |
| `indicatif` | `0.17.11` | MIT | [https://github.com/console-rs/indicatif](https://github.com/console-rs/indicatif) |
| `inflections` | `1.1.1` | MIT | [https://docs.rs/inflections](https://docs.rs/inflections) |
| `interpolate_name` | `0.2.4` | MIT | [https://github.com/lu-zero/interpolate_name](https://github.com/lu-zero/interpolate_name) |
| `ipnet` | `2.12.2` | MIT OR Apache-2.0 | [https://github.com/krisprice/ipnet](https://github.com/krisprice/ipnet) |
| `is_terminal_polyfill` | `1.70.2` | MIT OR Apache-2.0 | [https://github.com/polyfill-rs/is_terminal_polyfill](https://github.com/polyfill-rs/is_terminal_polyfill) |
| `itertools` | `0.10.5` | MIT/Apache-2.0 | [https://github.com/rust-itertools/itertools](https://github.com/rust-itertools/itertools) |
| `itertools` | `0.13.0` | MIT OR Apache-2.0 | [https://github.com/rust-itertools/itertools](https://github.com/rust-itertools/itertools) |
| `itertools` | `0.14.0` | MIT OR Apache-2.0 | [https://github.com/rust-itertools/itertools](https://github.com/rust-itertools/itertools) |
| `itertools` | `0.15.0` | MIT OR Apache-2.0 | [https://github.com/rust-itertools/itertools](https://github.com/rust-itertools/itertools) |
| `itoa` | `1.0.18` | MIT OR Apache-2.0 | [https://github.com/dtolnay/itoa](https://github.com/dtolnay/itoa) |
| `jni` | `0.22.4` | MIT OR Apache-2.0 | [https://github.com/jni-rs/jni-rs](https://github.com/jni-rs/jni-rs) |
| `jni-macros` | `0.22.4` | MIT OR Apache-2.0 | [https://github.com/jni-rs/jni-rs](https://github.com/jni-rs/jni-rs) |
| `jni-sys` | `0.3.1` | MIT OR Apache-2.0 | [https://github.com/jni-rs/jni-sys](https://github.com/jni-rs/jni-sys) |
| `jni-sys` | `0.4.1` | MIT OR Apache-2.0 | [https://github.com/jni-rs/jni-sys](https://github.com/jni-rs/jni-sys) |
| `jni-sys-macros` | `0.4.1` | MIT OR Apache-2.0 | [https://github.com/jni-rs/jni-sys](https://github.com/jni-rs/jni-sys) |
| `jobserver` | `0.1.35` | MIT OR Apache-2.0 | [https://github.com/rust-lang/jobserver-rs](https://github.com/rust-lang/jobserver-rs) |
| `js-sys` | `0.3.106` | MIT OR Apache-2.0 | [https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys) |
| `json-patch` | `4.2.0` | MIT/Apache-2.0 | [https://github.com/idubrov/json-patch](https://github.com/idubrov/json-patch) |
| `jsonptr` | `0.7.1` | MIT OR Apache-2.0 | [https://github.com/chanced/jsonptr](https://github.com/chanced/jsonptr) |
| `jsonwebtoken` | `9.3.1` | MIT | [https://github.com/Keats/jsonwebtoken](https://github.com/Keats/jsonwebtoken) |
| `kamadak-exif` | `0.6.1` | BSD-2-Clause | [https://github.com/kamadak/exif-rs](https://github.com/kamadak/exif-rs) |
| `keccak` | `0.1.6` | Apache-2.0 OR MIT | [https://github.com/RustCrypto/sponges/tree/master/keccak](https://github.com/RustCrypto/sponges/tree/master/keccak) |
| `khronos-egl` | `6.0.0` | MIT/Apache-2.0 | [https://github.com/timothee-haudebourg/khronos-egl](https://github.com/timothee-haudebourg/khronos-egl) |
| `khronos_api` | `3.1.0` | Apache-2.0 | [https://github.com/brendanzab/gl-rs/](https://github.com/brendanzab/gl-rs/) |
| `kiss3d` | `0.47.0` | BSD-3-Clause | [https://github.com/dimforge/kiss3d](https://github.com/dimforge/kiss3d) |
| `kiss3d-macro` | `0.36.1` | BSD-3-Clause |  |
| `kurbo` | `0.11.3` | Apache-2.0 OR MIT | [https://github.com/linebender/kurbo](https://github.com/linebender/kurbo) |
| `kurbo` | `0.13.1` | Apache-2.0 OR MIT | [https://github.com/linebender/kurbo](https://github.com/linebender/kurbo) |
| `lalrpop` | `0.23.1` | Apache-2.0 OR MIT | [https://github.com/lalrpop/lalrpop](https://github.com/lalrpop/lalrpop) |
| `lalrpop-util` | `0.23.1` | Apache-2.0 OR MIT | [https://github.com/lalrpop/lalrpop](https://github.com/lalrpop/lalrpop) |
| `lazy_static` | `1.5.1` | MIT OR Apache-2.0 | [https://github.com/rust-lang-nursery/lazy-static.rs](https://github.com/rust-lang-nursery/lazy-static.rs) |
| `lebe` | `0.5.3` | BSD-3-Clause | [https://github.com/johannesvollmer/lebe](https://github.com/johannesvollmer/lebe) |
| `lexical` | `7.0.5` | MIT/Apache-2.0 | [https://github.com/Alexhuszagh/rust-lexical](https://github.com/Alexhuszagh/rust-lexical) |
| `lexical-core` | `1.0.6` | MIT/Apache-2.0 | [https://github.com/Alexhuszagh/rust-lexical](https://github.com/Alexhuszagh/rust-lexical) |
| `lexical-parse-float` | `1.0.6` | MIT/Apache-2.0 | [https://github.com/Alexhuszagh/rust-lexical](https://github.com/Alexhuszagh/rust-lexical) |
| `lexical-parse-integer` | `1.0.6` | MIT/Apache-2.0 | [https://github.com/Alexhuszagh/rust-lexical](https://github.com/Alexhuszagh/rust-lexical) |
| `lexical-util` | `1.0.7` | MIT/Apache-2.0 | [https://github.com/Alexhuszagh/rust-lexical](https://github.com/Alexhuszagh/rust-lexical) |
| `lexical-write-float` | `1.0.6` | MIT/Apache-2.0 | [https://github.com/Alexhuszagh/rust-lexical](https://github.com/Alexhuszagh/rust-lexical) |
| `lexical-write-integer` | `1.0.6` | MIT/Apache-2.0 | [https://github.com/Alexhuszagh/rust-lexical](https://github.com/Alexhuszagh/rust-lexical) |
| `libc` | `0.2.190` | MIT OR Apache-2.0 | [https://github.com/rust-lang/libc](https://github.com/rust-lang/libc) |
| `libfuzzer-sys` | `0.4.13` | (MIT OR Apache-2.0) AND NCSA | [https://github.com/rust-fuzz/libfuzzer](https://github.com/rust-fuzz/libfuzzer) |
| `libloading` | `0.8.9` | ISC | [https://github.com/nagisa/rust_libloading/](https://github.com/nagisa/rust_libloading/) |
| `libm` | `0.2.16` | MIT | [https://github.com/rust-lang/compiler-builtins](https://github.com/rust-lang/compiler-builtins) |
| `libredox` | `0.1.25` | MIT | [https://gitlab.redox-os.org/redox-os/libredox.git](https://gitlab.redox-os.org/redox-os/libredox.git) |
| `lightningcss` | `1.0.0-alpha.72` | MPL-2.0 | [https://github.com/parcel-bundler/lightningcss](https://github.com/parcel-bundler/lightningcss) |
| `lightningcss-derive` | `1.0.0-alpha.43` | MPL-2.0 | [https://github.com/parcel-bundler/lightningcss](https://github.com/parcel-bundler/lightningcss) |
| `linebender_resource_handle` | `0.1.1` | Apache-2.0 OR MIT | [https://github.com/linebender/raw_resource_handle](https://github.com/linebender/raw_resource_handle) |
| `linked-hash-map` | `0.5.6` | MIT/Apache-2.0 | [https://github.com/contain-rs/linked-hash-map](https://github.com/contain-rs/linked-hash-map) |
| `linux-raw-sys` | `0.12.1` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [https://github.com/sunfishcode/linux-raw-sys](https://github.com/sunfishcode/linux-raw-sys) |
| `linux-raw-sys` | `0.4.15` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [https://github.com/sunfishcode/linux-raw-sys](https://github.com/sunfishcode/linux-raw-sys) |
| `lipsum` | `0.9.1` | MIT | [https://github.com/mgeisler/lipsum/](https://github.com/mgeisler/lipsum/) |
| `litemap` | `0.8.3` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `litrs` | `1.0.1` | MIT OR Apache-2.0 | [https://github.com/LukasKalbertodt/litrs](https://github.com/LukasKalbertodt/litrs) |
| `lock_api` | `0.4.14` | MIT OR Apache-2.0 | [https://github.com/Amanieu/parking_lot](https://github.com/Amanieu/parking_lot) |
| `log` | `0.4.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/log](https://github.com/rust-lang/log) |
| `logos` | `0.16.1` | MIT OR Apache-2.0 | [https://github.com/maciejhirsz/logos](https://github.com/maciejhirsz/logos) |
| `logos-codegen` | `0.16.1` | MIT OR Apache-2.0 | [https://github.com/maciejhirsz/logos](https://github.com/maciejhirsz/logos) |
| `logos-derive` | `0.16.1` | MIT OR Apache-2.0 | [https://github.com/maciejhirsz/logos](https://github.com/maciejhirsz/logos) |
| `loop9` | `0.1.5` | MIT | [https://gitlab.com/kornelski/loop9.git](https://gitlab.com/kornelski/loop9.git) |
| `lru-slab` | `0.1.3` | MIT OR Apache-2.0 OR Zlib | [https://github.com/Ralith/lru-slab](https://github.com/Ralith/lru-slab) |
| `lumis` | `0.17.1` | MIT | [https://github.com/leandrocp/lumis](https://github.com/leandrocp/lumis) |
| `lumis-build` | `1.1.0` | MIT | [https://github.com/leandrocp/lumis](https://github.com/leandrocp/lumis) |
| `lumis-core` | `4.0.2` | MIT | [https://github.com/leandrocp/lumis](https://github.com/leandrocp/lumis) |
| `lumis-wasm-runtime` | `0.5.1` | MIT | [https://github.com/leandrocp/lumis](https://github.com/leandrocp/lumis) |
| `lzma-sys` | `0.1.20` | MIT/Apache-2.0 | [https://github.com/alexcrichton/xz2-rs](https://github.com/alexcrichton/xz2-rs) |
| `matchers` | `0.2.0` | MIT | [https://github.com/hawkw/matchers](https://github.com/hawkw/matchers) |
| `matchit` | `0.8.4` | MIT AND BSD-3-Clause | [https://github.com/ibraheemdev/matchit](https://github.com/ibraheemdev/matchit) |
| `maybe-rayon` | `0.1.1` | MIT | [https://github.com/shssoichiro/maybe-rayon](https://github.com/shssoichiro/maybe-rayon) |
| `memchr` | `2.8.3` | Unlicense OR MIT | [https://github.com/BurntSushi/memchr](https://github.com/BurntSushi/memchr) |
| `memmap2` | `0.9.11` | MIT OR Apache-2.0 | [https://github.com/RazrFalcon/memmap2-rs](https://github.com/RazrFalcon/memmap2-rs) |
| `mime` | `0.3.17` | MIT OR Apache-2.0 | [https://github.com/hyperium/mime](https://github.com/hyperium/mime) |
| `mime_guess` | `2.0.5` | MIT | [https://github.com/abonander/mime_guess](https://github.com/abonander/mime_guess) |
| `minimal-lexical` | `0.2.1` | MIT/Apache-2.0 | [https://github.com/Alexhuszagh/minimal-lexical](https://github.com/Alexhuszagh/minimal-lexical) |
| `miniz_oxide` | `0.8.9` | MIT OR Zlib OR Apache-2.0 | [https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) |
| `miniz_oxide` | `0.9.1` | MIT OR Zlib OR Apache-2.0 | [https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) |
| `mio` | `1.2.4` | MIT | [https://github.com/tokio-rs/mio](https://github.com/tokio-rs/mio) |
| `moxcms` | `0.8.1` | BSD-3-Clause OR Apache-2.0 | [https://github.com/awxkee/moxcms.git](https://github.com/awxkee/moxcms.git) |
| `multer` | `3.1.0` | MIT | [https://github.com/rwf2/multer](https://github.com/rwf2/multer) |
| `multiversion_no_op` | `1.0.0` | Apache-2.0 OR MIT | [https://github.com/hsivonen/multiversion_no_op](https://github.com/hsivonen/multiversion_no_op) |
| `mutate_once` | `0.1.2` | BSD-2-Clause | [https://github.com/kamadak/mutate_once-rs](https://github.com/kamadak/mutate_once-rs) |
| `naga` | `30.0.1` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) |
| `naga-types` | `30.0.1` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) |
| `ndk` | `0.9.0` | MIT OR Apache-2.0 | [https://github.com/rust-mobile/ndk](https://github.com/rust-mobile/ndk) |
| `ndk-context` | `0.1.1` | MIT OR Apache-2.0 | [https://github.com/rust-windowing/android-ndk-rs](https://github.com/rust-windowing/android-ndk-rs) |
| `ndk-sys` | `0.6.0+11769913` | MIT OR Apache-2.0 | [https://github.com/rust-mobile/ndk](https://github.com/rust-mobile/ndk) |
| `new_debug_unreachable` | `1.0.6` | MIT | [https://github.com/mbrubeck/rust-debug-unreachable](https://github.com/mbrubeck/rust-debug-unreachable) |
| `no-std-compat` | `0.4.1` | MIT | [https://gitlab.com/jD91mZM2/no-std-compat](https://gitlab.com/jD91mZM2/no-std-compat) |
| `no_std_io2` | `0.9.4` | Apache-2.0 OR MIT | [https://github.com/wcampbell0x2a/no-std-io2](https://github.com/wcampbell0x2a/no-std-io2) |
| `nom` | `7.1.3` | MIT | [https://github.com/Geal/nom](https://github.com/Geal/nom) |
| `nom` | `8.0.0` | MIT | [https://github.com/rust-bakery/nom](https://github.com/rust-bakery/nom) |
| `noop_proc_macro` | `0.3.0` | MIT | [https://github.com/lu-zero/noop_proc_macro](https://github.com/lu-zero/noop_proc_macro) |
| `nu-ansi-term` | `0.50.3` | MIT | [https://github.com/nushell/nu-ansi-term](https://github.com/nushell/nu-ansi-term) |
| `num-bigint` | `0.4.8` | MIT OR Apache-2.0 | [https://github.com/rust-num/num-bigint](https://github.com/rust-num/num-bigint) |
| `num-complex` | `0.4.6` | MIT OR Apache-2.0 | [https://github.com/rust-num/num-complex](https://github.com/rust-num/num-complex) |
| `num-conv` | `0.2.2` | MIT OR Apache-2.0 | [https://github.com/jhpratt/num-conv](https://github.com/jhpratt/num-conv) |
| `num-derive` | `0.4.2` | MIT OR Apache-2.0 | [https://github.com/rust-num/num-derive](https://github.com/rust-num/num-derive) |
| `num-integer` | `0.1.47` | MIT OR Apache-2.0 | [https://github.com/rust-num/num-integer](https://github.com/rust-num/num-integer) |
| `num-rational` | `0.4.2` | MIT OR Apache-2.0 | [https://github.com/rust-num/num-rational](https://github.com/rust-num/num-rational) |
| `num-traits` | `0.2.19` | MIT OR Apache-2.0 | [https://github.com/rust-num/num-traits](https://github.com/rust-num/num-traits) |
| `num_cpus` | `1.17.0` | MIT OR Apache-2.0 | [https://github.com/seanmonstar/num_cpus](https://github.com/seanmonstar/num_cpus) |
| `num_enum` | `0.7.6` | BSD-3-Clause OR MIT OR Apache-2.0 | [https://github.com/illicitonion/num_enum](https://github.com/illicitonion/num_enum) |
| `num_enum_derive` | `0.7.6` | BSD-3-Clause OR MIT OR Apache-2.0 | [https://github.com/illicitonion/num_enum](https://github.com/illicitonion/num_enum) |
| `number_prefix` | `0.4.0` | MIT | [https://github.com/ogham/rust-number-prefix](https://github.com/ogham/rust-number-prefix) |
| `objc-sys` | `0.3.5` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2` | `0.5.3` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2` | `0.6.5` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-app-kit` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-cloud-kit` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-cloud-kit` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-contacts` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-core-data` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-core-data` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-core-foundation` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-core-graphics` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-core-image` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-core-image` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-core-location` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-core-location` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-core-text` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-encode` | `4.1.0` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-foundation` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-foundation` | `0.3.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-io-surface` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-link-presentation` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-metal` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-metal` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-quartz-core` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-quartz-core` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-symbols` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-ui-kit` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-ui-kit` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-uniform-type-identifiers` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-user-notifications` | `0.2.2` | MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `objc2-user-notifications` | `0.3.2` | Zlib OR Apache-2.0 OR MIT | [https://github.com/madsmtm/objc2](https://github.com/madsmtm/objc2) |
| `object` | `0.39.1` | Apache-2.0 OR MIT | [https://github.com/gimli-rs/object](https://github.com/gimli-rs/object) |
| `once_cell` | `1.21.4` | MIT OR Apache-2.0 | [https://github.com/matklad/once_cell](https://github.com/matklad/once_cell) |
| `once_cell_polyfill` | `1.70.2` | MIT OR Apache-2.0 | [https://github.com/polyfill-rs/once_cell_polyfill](https://github.com/polyfill-rs/once_cell_polyfill) |
| `oneshot` | `0.2.1` | MIT OR Apache-2.0 | [https://github.com/faern/oneshot](https://github.com/faern/oneshot) |
| `orbclient` | `0.3.55` | MIT | [https://gitlab.redox-os.org/redox-os/orbclient](https://gitlab.redox-os.org/redox-os/orbclient) |
| `ordered-float` | `5.5.0` | MIT | [https://github.com/reem/rust-ordered-float](https://github.com/reem/rust-ordered-float) |
| `owned_ttf_parser` | `0.15.2` | Apache-2.0 | [https://github.com/alexheretic/owned-ttf-parser](https://github.com/alexheretic/owned-ttf-parser) |
| `owned_ttf_parser` | `0.25.1` | Apache-2.0 | [https://github.com/alexheretic/owned-ttf-parser](https://github.com/alexheretic/owned-ttf-parser) |
| `palette` | `0.7.7` | MIT OR Apache-2.0 | [https://github.com/Ogeon/palette](https://github.com/Ogeon/palette) |
| `palette_derive` | `0.7.7` | MIT OR Apache-2.0 | [https://github.com/Ogeon/palette](https://github.com/Ogeon/palette) |
| `palette_math` | `0.7.7` | MIT OR Apache-2.0 | [https://github.com/Ogeon/palette](https://github.com/Ogeon/palette) |
| `parcel_selectors` | `0.28.3` | MPL-2.0 | [https://github.com/parcel-bundler/lightningcss](https://github.com/parcel-bundler/lightningcss) |
| `parking_lot` | `0.12.5` | MIT OR Apache-2.0 | [https://github.com/Amanieu/parking_lot](https://github.com/Amanieu/parking_lot) |
| `parking_lot_core` | `0.9.12` | MIT OR Apache-2.0 | [https://github.com/Amanieu/parking_lot](https://github.com/Amanieu/parking_lot) |
| `paste` | `1.0.15` | MIT OR Apache-2.0 | [https://github.com/dtolnay/paste](https://github.com/dtolnay/paste) |
| `pastey` | `0.1.1` | MIT OR Apache-2.0 | [https://github.com/as1100k/pastey](https://github.com/as1100k/pastey) |
| `pastey` | `0.2.3` | MIT OR Apache-2.0 | [https://github.com/as1100k/pastey](https://github.com/as1100k/pastey) |
| `pathdiff` | `0.2.3` | MIT/Apache-2.0 | [https://github.com/Manishearth/pathdiff](https://github.com/Manishearth/pathdiff) |
| `pem` | `3.0.6` | MIT | [https://github.com/jcreekmore/pem-rs.git](https://github.com/jcreekmore/pem-rs.git) |
| `peniko` | `0.6.1` | Apache-2.0 OR MIT | [https://github.com/linebender/peniko](https://github.com/linebender/peniko) |
| `percent-encoding` | `2.3.2` | MIT OR Apache-2.0 | [https://github.com/servo/rust-url/](https://github.com/servo/rust-url/) |
| `petgraph` | `0.8.3` | MIT OR Apache-2.0 | [https://github.com/petgraph/petgraph](https://github.com/petgraph/petgraph) |
| `phf` | `0.11.3` | MIT | [https://github.com/rust-phf/rust-phf](https://github.com/rust-phf/rust-phf) |
| `phf` | `0.13.1` | MIT | [https://github.com/rust-phf/rust-phf](https://github.com/rust-phf/rust-phf) |
| `phf_codegen` | `0.11.3` | MIT | [https://github.com/rust-phf/rust-phf](https://github.com/rust-phf/rust-phf) |
| `phf_generator` | `0.11.3` | MIT | [https://github.com/rust-phf/rust-phf](https://github.com/rust-phf/rust-phf) |
| `phf_generator` | `0.13.1` | MIT | [https://github.com/rust-phf/rust-phf](https://github.com/rust-phf/rust-phf) |
| `phf_macros` | `0.13.1` | MIT | [https://github.com/rust-phf/rust-phf](https://github.com/rust-phf/rust-phf) |
| `phf_shared` | `0.11.3` | MIT | [https://github.com/rust-phf/rust-phf](https://github.com/rust-phf/rust-phf) |
| `phf_shared` | `0.13.1` | MIT | [https://github.com/rust-phf/rust-phf](https://github.com/rust-phf/rust-phf) |
| `pic-scale` | `0.7.12` | BSD-3-Clause OR Apache-2.0 | [https://github.com/awxkee/pic-scale](https://github.com/awxkee/pic-scale) |
| `pico-args` | `0.5.0` | MIT | [https://github.com/RazrFalcon/pico-args](https://github.com/RazrFalcon/pico-args) |
| `pin-project` | `1.1.13` | Apache-2.0 OR MIT | [https://github.com/taiki-e/pin-project](https://github.com/taiki-e/pin-project) |
| `pin-project-internal` | `1.1.13` | Apache-2.0 OR MIT | [https://github.com/taiki-e/pin-project](https://github.com/taiki-e/pin-project) |
| `pin-project-lite` | `0.2.17` | Apache-2.0 OR MIT | [https://github.com/taiki-e/pin-project-lite](https://github.com/taiki-e/pin-project-lite) |
| `pkg-config` | `0.3.34` | MIT OR Apache-2.0 | [https://github.com/rust-lang/pkg-config-rs](https://github.com/rust-lang/pkg-config-rs) |
| `plain` | `0.2.3` | MIT/Apache-2.0 | [https://github.com/randomites/plain](https://github.com/randomites/plain) |
| `plist` | `1.10.1` | MIT | [https://github.com/ebarnard/rust-plist/](https://github.com/ebarnard/rust-plist/) |
| `png` | `0.18.1` | MIT OR Apache-2.0 | [https://github.com/image-rs/image-png](https://github.com/image-rs/image-png) |
| `polling` | `3.11.0` | Apache-2.0 OR MIT | [https://github.com/smol-rs/polling](https://github.com/smol-rs/polling) |
| `pollster` | `1.0.1` | Apache-2.0/MIT | [https://github.com/zesterer/pollster](https://github.com/zesterer/pollster) |
| `polycool` | `0.4.0` | MIT OR Apache-2.0 | [https://github.com/linebender/kurbo](https://github.com/linebender/kurbo) |
| `portable-atomic` | `1.15.0` | Apache-2.0 OR MIT | [https://github.com/taiki-e/portable-atomic](https://github.com/taiki-e/portable-atomic) |
| `portable-atomic-util` | `0.2.8` | Apache-2.0 OR MIT | [https://github.com/taiki-e/portable-atomic-util](https://github.com/taiki-e/portable-atomic-util) |
| `postcard` | `1.1.3` | MIT OR Apache-2.0 | [https://github.com/jamesmunns/postcard](https://github.com/jamesmunns/postcard) |
| `potential_utf` | `0.1.6` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `powerfmt` | `0.2.1` | MIT OR Apache-2.0 | [https://github.com/jhpratt/powerfmt](https://github.com/jhpratt/powerfmt) |
| `ppv-lite86` | `0.2.21` | MIT OR Apache-2.0 | [https://github.com/cryptocorrosion/cryptocorrosion](https://github.com/cryptocorrosion/cryptocorrosion) |
| `precomputed-hash` | `0.1.1` | MIT | [https://github.com/emilio/precomputed-hash](https://github.com/emilio/precomputed-hash) |
| `presser` | `0.3.1` | MIT OR Apache-2.0 | [https://github.com/EmbarkStudios/presser](https://github.com/EmbarkStudios/presser) |
| `prettyplease` | `0.2.37` | MIT OR Apache-2.0 | [https://github.com/dtolnay/prettyplease](https://github.com/dtolnay/prettyplease) |
| `prettyplease` | `0.3.0` | MIT OR Apache-2.0 | [https://github.com/dtolnay/prettyplease](https://github.com/dtolnay/prettyplease) |
| `primal-check` | `0.3.4` | MIT OR Apache-2.0 | [https://github.com/huonw/primal](https://github.com/huonw/primal) |
| `proc-macro-crate` | `3.5.0` | MIT OR Apache-2.0 | [https://github.com/bkchr/proc-macro-crate](https://github.com/bkchr/proc-macro-crate) |
| `proc-macro-hack` | `0.5.20+deprecated` | MIT OR Apache-2.0 | [https://github.com/dtolnay/proc-macro-hack](https://github.com/dtolnay/proc-macro-hack) |
| `proc-macro2` | `1.0.107` | MIT OR Apache-2.0 | [https://github.com/dtolnay/proc-macro2](https://github.com/dtolnay/proc-macro2) |
| `profiling` | `1.0.18` | MIT OR Apache-2.0 | [https://github.com/aclysma/profiling](https://github.com/aclysma/profiling) |
| `profiling-procmacros` | `1.0.18` | MIT OR Apache-2.0 | [https://github.com/aclysma/profiling](https://github.com/aclysma/profiling) |
| `psm` | `0.1.32` | MIT OR Apache-2.0 | [https://github.com/rust-lang/stacker/](https://github.com/rust-lang/stacker/) |
| `pulp` | `0.22.3` | MIT | [https://github.com/sarah-quinones/pulp/](https://github.com/sarah-quinones/pulp/) |
| `pulp-wasm-simd-flag` | `0.1.1` | MIT | [https://github.com/sarah-quinones/pulp/](https://github.com/sarah-quinones/pulp/) |
| `pxfm` | `0.1.30` | BSD-3-Clause OR Apache-2.0 | [https://github.com/awxkee/pxfm](https://github.com/awxkee/pxfm) |
| `qoi` | `0.4.1` | MIT/Apache-2.0 | [https://github.com/aldanor/qoi-rust](https://github.com/aldanor/qoi-rust) |
| `qrcode-generator` | `6.1.2` | MIT | [https://github.com/magiclen/qrcode-generator](https://github.com/magiclen/qrcode-generator) |
| `quick-error` | `2.0.1` | MIT/Apache-2.0 | [http://github.com/tailhook/quick-error](http://github.com/tailhook/quick-error) |
| `quick-xml` | `0.38.4` | MIT | [https://github.com/tafia/quick-xml](https://github.com/tafia/quick-xml) |
| `quick-xml` | `0.41.0` | MIT | [https://github.com/tafia/quick-xml](https://github.com/tafia/quick-xml) |
| `quick-xml` | `0.42.0` | MIT | [https://github.com/tafia/quick-xml](https://github.com/tafia/quick-xml) |
| `quinn` | `0.11.12` | MIT OR Apache-2.0 | [https://github.com/quinn-rs/quinn](https://github.com/quinn-rs/quinn) |
| `quinn-proto` | `0.11.19` | MIT OR Apache-2.0 | [https://github.com/quinn-rs/quinn](https://github.com/quinn-rs/quinn) |
| `quinn-udp` | `0.5.16` | MIT OR Apache-2.0 | [https://github.com/quinn-rs/quinn](https://github.com/quinn-rs/quinn) |
| `quote` | `1.0.47` | MIT OR Apache-2.0 | [https://github.com/dtolnay/quote](https://github.com/dtolnay/quote) |
| `r-efi` | `5.3.0` | MIT OR Apache-2.0 OR LGPL-2.1-or-later | [https://github.com/r-efi/r-efi](https://github.com/r-efi/r-efi) |
| `r-efi` | `6.0.0` | MIT OR Apache-2.0 OR LGPL-2.1-or-later | [https://github.com/r-efi/r-efi](https://github.com/r-efi/r-efi) |
| `rand` | `0.10.3` | MIT OR Apache-2.0 | [https://github.com/rust-random/rand](https://github.com/rust-random/rand) |
| `rand` | `0.8.8` | MIT OR Apache-2.0 | [https://github.com/rust-random/rand](https://github.com/rust-random/rand) |
| `rand` | `0.9.5` | MIT OR Apache-2.0 | [https://github.com/rust-random/rand](https://github.com/rust-random/rand) |
| `rand_chacha` | `0.3.1` | MIT OR Apache-2.0 | [https://github.com/rust-random/rand](https://github.com/rust-random/rand) |
| `rand_chacha` | `0.9.0` | MIT OR Apache-2.0 | [https://github.com/rust-random/rand](https://github.com/rust-random/rand) |
| `rand_core` | `0.10.1` | MIT OR Apache-2.0 | [https://github.com/rust-random/rand_core](https://github.com/rust-random/rand_core) |
| `rand_core` | `0.6.4` | MIT OR Apache-2.0 | [https://github.com/rust-random/rand](https://github.com/rust-random/rand) |
| `rand_core` | `0.9.5` | MIT OR Apache-2.0 | [https://github.com/rust-random/rand](https://github.com/rust-random/rand) |
| `rand_pcg` | `0.10.2` | MIT OR Apache-2.0 | [https://github.com/rust-random/rngs](https://github.com/rust-random/rngs) |
| `range-alloc` | `0.1.5` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/range-alloc](https://github.com/gfx-rs/range-alloc) |
| `rav1e` | `0.8.1` | BSD-2-Clause | [https://github.com/xiph/rav1e/](https://github.com/xiph/rav1e/) |
| `ravif` | `0.13.0` | BSD-3-Clause | [https://github.com/kornelski/cavif-rs](https://github.com/kornelski/cavif-rs) |
| `raw-cpuid` | `11.6.0` | MIT | [https://github.com/gz/rust-cpuid](https://github.com/gz/rust-cpuid) |
| `raw-window-handle` | `0.6.2` | MIT OR Apache-2.0 OR Zlib | [https://github.com/rust-windowing/raw-window-handle](https://github.com/rust-windowing/raw-window-handle) |
| `raw-window-metal` | `1.1.0` | MIT OR Apache-2.0 | [https://github.com/rust-windowing/raw-window-metal](https://github.com/rust-windowing/raw-window-metal) |
| `rayon` | `1.12.0` | MIT OR Apache-2.0 | [https://github.com/rayon-rs/rayon](https://github.com/rayon-rs/rayon) |
| `rayon-core` | `1.13.0` | MIT OR Apache-2.0 | [https://github.com/rayon-rs/rayon](https://github.com/rayon-rs/rayon) |
| `read-fonts` | `0.39.2` | MIT OR Apache-2.0 | [https://github.com/googlefonts/fontations](https://github.com/googlefonts/fontations) |
| `read-fonts` | `0.41.0` | MIT OR Apache-2.0 | [https://github.com/googlefonts/fontations](https://github.com/googlefonts/fontations) |
| `realfft` | `3.5.0` | MIT | [https://github.com/HEnquist/realfft](https://github.com/HEnquist/realfft) |
| `reborrow` | `0.5.5` | MIT | [https://github.com/sarah-ek/reborrow/](https://github.com/sarah-ek/reborrow/) |
| `redox_syscall` | `0.4.1` | MIT | [https://gitlab.redox-os.org/redox-os/syscall](https://gitlab.redox-os.org/redox-os/syscall) |
| `redox_syscall` | `0.5.18` | MIT | [https://gitlab.redox-os.org/redox-os/syscall](https://gitlab.redox-os.org/redox-os/syscall) |
| `redox_syscall` | `0.9.4` | MIT | [https://gitlab.redox-os.org/redox-os/kernel](https://gitlab.redox-os.org/redox-os/kernel) |
| `ref-cast` | `1.0.27` | MIT OR Apache-2.0 | [https://github.com/dtolnay/ref-cast](https://github.com/dtolnay/ref-cast) |
| `ref-cast-impl` | `1.0.27` | MIT OR Apache-2.0 | [https://github.com/dtolnay/ref-cast](https://github.com/dtolnay/ref-cast) |
| `regex` | `1.13.1` | MIT OR Apache-2.0 | [https://github.com/rust-lang/regex](https://github.com/rust-lang/regex) |
| `regex-automata` | `0.4.18` | MIT OR Apache-2.0 | [https://github.com/rust-lang/regex](https://github.com/rust-lang/regex) |
| `regex-lite` | `0.1.9` | MIT OR Apache-2.0 | [https://github.com/rust-lang/regex](https://github.com/rust-lang/regex) |
| `regex-syntax` | `0.8.11` | MIT OR Apache-2.0 | [https://github.com/rust-lang/regex](https://github.com/rust-lang/regex) |
| `renderdoc-sys` | `1.1.0` | MIT OR Apache-2.0 | [https://github.com/ebkalderon/renderdoc-rs](https://github.com/ebkalderon/renderdoc-rs) |
| `reqwest` | `0.12.28` | MIT OR Apache-2.0 | [https://github.com/seanmonstar/reqwest](https://github.com/seanmonstar/reqwest) |
| `rgb` | `0.8.53` | MIT | [https://github.com/kornelski/rust-rgb](https://github.com/kornelski/rust-rgb) |
| `rhai` | `1.27.0` | MIT OR Apache-2.0 | [https://github.com/rhaiscript/rhai](https://github.com/rhaiscript/rhai) |
| `rhai_codegen` | `3.3.0` | MIT OR Apache-2.0 | [https://github.com/rhaiscript/rhai](https://github.com/rhaiscript/rhai) |
| `ring` | `0.17.14` | Apache-2.0 AND ISC | [https://github.com/briansmith/ring](https://github.com/briansmith/ring) |
| `rmcp` | `3.5.1` | Apache-2.0 | [https://github.com/modelcontextprotocol/rust-sdk/](https://github.com/modelcontextprotocol/rust-sdk/) |
| `rmcp-macros` | `3.5.1` | Apache-2.0 | [https://github.com/modelcontextprotocol/rust-sdk/](https://github.com/modelcontextprotocol/rust-sdk/) |
| `roman-numerals-rs` | `3.1.0` | 0BSD OR CC0-1.0 | [https://github.com/AA-Turner/roman-numerals/](https://github.com/AA-Turner/roman-numerals/) |
| `roxmltree` | `0.20.0` | MIT OR Apache-2.0 | [https://github.com/RazrFalcon/roxmltree](https://github.com/RazrFalcon/roxmltree) |
| `roxmltree` | `0.21.1` | MIT OR Apache-2.0 | [https://github.com/RazrFalcon/roxmltree](https://github.com/RazrFalcon/roxmltree) |
| `rubato` | `5.0.1` | MIT OR Apache-2.0 | [https://github.com/HEnquist/rubato](https://github.com/HEnquist/rubato) |
| `rust_decimal` | `1.43.0` | MIT | [https://github.com/paupino/rust-decimal](https://github.com/paupino/rust-decimal) |
| `rustc-hash` | `1.1.0` | Apache-2.0/MIT | [https://github.com/rust-lang-nursery/rustc-hash](https://github.com/rust-lang-nursery/rustc-hash) |
| `rustc-hash` | `2.1.3` | Apache-2.0 OR MIT | [https://github.com/rust-lang/rustc-hash](https://github.com/rust-lang/rustc-hash) |
| `rustc_version` | `0.4.1` | MIT OR Apache-2.0 | [https://github.com/djc/rustc-version-rs](https://github.com/djc/rustc-version-rs) |
| `rustfft` | `6.4.1` | MIT OR Apache-2.0 | [https://github.com/ejmahler/RustFFT](https://github.com/ejmahler/RustFFT) |
| `rustix` | `0.38.44` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [https://github.com/bytecodealliance/rustix](https://github.com/bytecodealliance/rustix) |
| `rustix` | `1.1.5` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [https://github.com/bytecodealliance/rustix](https://github.com/bytecodealliance/rustix) |
| `rustls` | `0.23.45` | Apache-2.0 OR ISC OR MIT | [https://github.com/rustls/rustls](https://github.com/rustls/rustls) |
| `rustls-pki-types` | `1.15.1` | MIT OR Apache-2.0 | [https://github.com/rustls/pki-types](https://github.com/rustls/pki-types) |
| `rustls-webpki` | `0.103.15` | ISC | [https://github.com/rustls/webpki](https://github.com/rustls/webpki) |
| `rusttype` | `0.9.3` | MIT / Apache-2.0 | [https://gitlab.redox-os.org/redox-os/rusttype](https://gitlab.redox-os.org/redox-os/rusttype) |
| `rustversion` | `1.0.23` | MIT OR Apache-2.0 | [https://github.com/dtolnay/rustversion](https://github.com/dtolnay/rustversion) |
| `rustybuzz` | `0.20.1` | MIT | [https://github.com/harfbuzz/rustybuzz](https://github.com/harfbuzz/rustybuzz) |
| `ryu` | `1.0.23` | Apache-2.0 OR BSL-1.0 | [https://github.com/dtolnay/ryu](https://github.com/dtolnay/ryu) |
| `safe_arch` | `1.2.0` | Zlib OR Apache-2.0 OR MIT | [https://github.com/Lokathor/safe_arch](https://github.com/Lokathor/safe_arch) |
| `same-file` | `1.0.6` | Unlicense/MIT | [https://github.com/BurntSushi/same-file](https://github.com/BurntSushi/same-file) |
| `schemars` | `1.2.3` | MIT | [https://github.com/GREsau/schemars](https://github.com/GREsau/schemars) |
| `schemars_derive` | `1.2.3` | MIT | [https://github.com/GREsau/schemars](https://github.com/GREsau/schemars) |
| `scoped-tls` | `1.0.1` | MIT/Apache-2.0 | [https://github.com/alexcrichton/scoped-tls](https://github.com/alexcrichton/scoped-tls) |
| `scopeguard` | `1.2.0` | MIT OR Apache-2.0 | [https://github.com/bluss/scopeguard](https://github.com/bluss/scopeguard) |
| `sctk-adwaita` | `0.10.1` | MIT | [https://github.com/PolyMeilex/sctk-adwaita](https://github.com/PolyMeilex/sctk-adwaita) |
| `semver` | `1.0.28` | MIT OR Apache-2.0 | [https://github.com/dtolnay/semver](https://github.com/dtolnay/semver) |
| `serde` | `1.0.229` | MIT OR Apache-2.0 | [https://github.com/serde-rs/serde](https://github.com/serde-rs/serde) |
| `serde_core` | `1.0.229` | MIT OR Apache-2.0 | [https://github.com/serde-rs/serde](https://github.com/serde-rs/serde) |
| `serde_derive` | `1.0.229` | MIT OR Apache-2.0 | [https://github.com/serde-rs/serde](https://github.com/serde-rs/serde) |
| `serde_derive_internals` | `0.30.0` | MIT OR Apache-2.0 | [https://github.com/serde-rs/serde](https://github.com/serde-rs/serde) |
| `serde_json` | `1.0.154` | MIT OR Apache-2.0 | [https://github.com/serde-rs/json](https://github.com/serde-rs/json) |
| `serde_path_to_error` | `0.1.20` | MIT OR Apache-2.0 | [https://github.com/dtolnay/path-to-error](https://github.com/dtolnay/path-to-error) |
| `serde_spanned` | `0.6.9` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `serde_spanned` | `1.1.2` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `serde_urlencoded` | `0.7.1` | MIT/Apache-2.0 | [https://github.com/nox/serde_urlencoded](https://github.com/nox/serde_urlencoded) |
| `serde_yaml` | `0.9.34+deprecated` | MIT OR Apache-2.0 | [https://github.com/dtolnay/serde-yaml](https://github.com/dtolnay/serde-yaml) |
| `sha2` | `0.10.9` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/hashes](https://github.com/RustCrypto/hashes) |
| `sha2` | `0.11.1` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/hashes](https://github.com/RustCrypto/hashes) |
| `sha3` | `0.10.9` | MIT OR Apache-2.0 | [https://github.com/RustCrypto/hashes](https://github.com/RustCrypto/hashes) |
| `sharded-slab` | `0.1.7` | MIT | [https://github.com/hawkw/sharded-slab](https://github.com/hawkw/sharded-slab) |
| `shlex` | `1.3.0` | MIT OR Apache-2.0 | [https://github.com/comex/rust-shlex](https://github.com/comex/rust-shlex) |
| `shlex` | `2.0.1` | MIT OR Apache-2.0 | [https://github.com/comex/rust-shlex](https://github.com/comex/rust-shlex) |
| `signal-hook-registry` | `1.4.8` | MIT OR Apache-2.0 | [https://github.com/vorner/signal-hook](https://github.com/vorner/signal-hook) |
| `simba` | `0.10.2` | Apache-2.0 | [https://github.com/dimforge/simba](https://github.com/dimforge/simba) |
| `simd-adler32` | `0.3.10` | MIT | [https://github.com/mcountryman/simd-adler32](https://github.com/mcountryman/simd-adler32) |
| `simd_cesu8` | `1.2.0` | Apache-2.0 OR MIT | [https://github.com/seancroach/simd_cesu8](https://github.com/seancroach/simd_cesu8) |
| `simd_helpers` | `0.1.0` | MIT | [https://github.com/lu-zero/simd_helpers](https://github.com/lu-zero/simd_helpers) |
| `simdutf8` | `0.1.5` | MIT OR Apache-2.0 | [https://github.com/rusticstuff/simdutf8](https://github.com/rusticstuff/simdutf8) |
| `simple_asn1` | `0.6.4` | ISC | [https://github.com/acw/simple_asn1](https://github.com/acw/simple_asn1) |
| `simplecss` | `0.2.2` | Apache-2.0 OR MIT | [https://github.com/linebender/simplecss](https://github.com/linebender/simplecss) |
| `siphasher` | `1.0.4` | MIT OR Apache-2.0 | [https://github.com/jedisct1/rust-siphash](https://github.com/jedisct1/rust-siphash) |
| `skia-bindings` | `0.153.3` | MIT | [https://github.com/rust-skia/rust-skia](https://github.com/rust-skia/rust-skia) |
| `skia-safe` | `0.153.3` | MIT | [https://github.com/rust-skia/rust-skia](https://github.com/rust-skia/rust-skia) |
| `skia-svg-macros` | `0.2.0` | MIT | [https://github.com/rust-skia/rust-skia](https://github.com/rust-skia/rust-skia) |
| `skrifa` | `0.42.1` | MIT OR Apache-2.0 | [https://github.com/googlefonts/fontations](https://github.com/googlefonts/fontations) |
| `skrifa` | `0.44.0` | MIT OR Apache-2.0 | [https://github.com/googlefonts/fontations](https://github.com/googlefonts/fontations) |
| `slab` | `0.4.12` | MIT | [https://github.com/tokio-rs/slab](https://github.com/tokio-rs/slab) |
| `slotmap` | `1.1.1` | Zlib | [https://github.com/orlp/slotmap](https://github.com/orlp/slotmap) |
| `smallvec` | `1.16.3` | MIT OR Apache-2.0 | [https://github.com/servo/rust-smallvec](https://github.com/servo/rust-smallvec) |
| `smartstring` | `1.0.1` | MPL-2.0+ | [https://github.com/bodil/smartstring](https://github.com/bodil/smartstring) |
| `smithay-client-toolkit` | `0.19.2` | MIT | [https://github.com/smithay/client-toolkit](https://github.com/smithay/client-toolkit) |
| `smol_str` | `0.2.2` | MIT OR Apache-2.0 | [https://github.com/rust-analyzer/smol_str](https://github.com/rust-analyzer/smol_str) |
| `smol_str` | `0.3.6` | MIT OR Apache-2.0 | [https://github.com/rust-lang/rust-analyzer/tree/master/lib/smol_str](https://github.com/rust-lang/rust-analyzer/tree/master/lib/smol_str) |
| `socket2` | `0.6.5` | MIT OR Apache-2.0 | [https://github.com/rust-lang/socket2](https://github.com/rust-lang/socket2) |
| `spin` | `0.5.2` | MIT | [https://github.com/mvdnes/spin-rs.git](https://github.com/mvdnes/spin-rs.git) |
| `spin` | `0.9.9` | MIT | [https://github.com/mvdnes/spin-rs.git](https://github.com/mvdnes/spin-rs.git) |
| `spirv` | `0.4.0+sdk-1.4.341.0` | Apache-2.0 | [https://github.com/gfx-rs/rspirv](https://github.com/gfx-rs/rspirv) |
| `sse-stream` | `0.2.6` | MIT OR Apache-2.0 | [https://github.com/4t145/sse-stream/](https://github.com/4t145/sse-stream/) |
| `stable_deref_trait` | `1.2.1` | MIT OR Apache-2.0 | [https://github.com/storyyeller/stable_deref_trait](https://github.com/storyyeller/stable_deref_trait) |
| `stacker` | `0.1.25` | MIT OR Apache-2.0 | [https://github.com/rust-lang/stacker](https://github.com/rust-lang/stacker) |
| `static_assertions` | `1.1.0` | MIT OR Apache-2.0 | [https://github.com/nvzqz/static-assertions-rs](https://github.com/nvzqz/static-assertions-rs) |
| `streaming-iterator` | `0.1.9` | MIT OR Apache-2.0 | [https://github.com/sfackler/streaming-iterator](https://github.com/sfackler/streaming-iterator) |
| `strength_reduce` | `0.2.4` | MIT OR Apache-2.0 | [http://github.com/ejmahler/strength_reduce](http://github.com/ejmahler/strength_reduce) |
| `strict-num` | `0.1.1` | MIT | [https://github.com/RazrFalcon/strict-num](https://github.com/RazrFalcon/strict-num) |
| `string_cache` | `0.9.0` | MIT OR Apache-2.0 | [https://github.com/servo/string-cache](https://github.com/servo/string-cache) |
| `strsim` | `0.11.1` | MIT | [https://github.com/rapidfuzz/strsim-rs](https://github.com/rapidfuzz/strsim-rs) |
| `strum` | `0.27.2` | MIT | [https://github.com/Peternator7/strum](https://github.com/Peternator7/strum) |
| `strum_macros` | `0.27.2` | MIT | [https://github.com/Peternator7/strum](https://github.com/Peternator7/strum) |
| `subtle` | `2.6.1` | BSD-3-Clause | [https://github.com/dalek-cryptography/subtle](https://github.com/dalek-cryptography/subtle) |
| `svgtypes` | `0.16.1` | Apache-2.0 OR MIT | [https://github.com/linebender/svgtypes](https://github.com/linebender/svgtypes) |
| `symphonia` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-bundle-flac` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-bundle-mp3` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-codec-aac` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-codec-adpcm` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-codec-alac` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-codec-pcm` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-codec-vorbis` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-common` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-core` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-format-caf` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-format-isomp4` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-format-mkv` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-format-ogg` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-format-riff` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `symphonia-metadata` | `0.6.1` | MPL-2.0 | [https://github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| `syn` | `1.0.109` | MIT OR Apache-2.0 | [https://github.com/dtolnay/syn](https://github.com/dtolnay/syn) |
| `syn` | `2.0.119` | MIT OR Apache-2.0 | [https://github.com/dtolnay/syn](https://github.com/dtolnay/syn) |
| `syn` | `3.0.8` | MIT OR Apache-2.0 | [https://github.com/dtolnay/syn](https://github.com/dtolnay/syn) |
| `sync_wrapper` | `1.0.2` | Apache-2.0 | [https://github.com/Actyx/sync_wrapper](https://github.com/Actyx/sync_wrapper) |
| `synstructure` | `0.14.0` | MIT | [https://github.com/mystor/synstructure](https://github.com/mystor/synstructure) |
| `syntect` | `5.3.0` | MIT | [https://github.com/trishume/syntect](https://github.com/trishume/syntect) |
| `taffy` | `0.7.7` | MIT | [https://github.com/DioxusLabs/taffy](https://github.com/DioxusLabs/taffy) |
| `tar` | `0.4.46` | MIT OR Apache-2.0 | [https://github.com/composefs/tar-rs](https://github.com/composefs/tar-rs) |
| `tempfile` | `3.27.0` | MIT OR Apache-2.0 | [https://github.com/Stebalien/tempfile](https://github.com/Stebalien/tempfile) |
| `term` | `1.2.1` | MIT OR Apache-2.0 | [https://github.com/Stebalien/term](https://github.com/Stebalien/term) |
| `termcolor` | `1.4.1` | Unlicense OR MIT | [https://github.com/BurntSushi/termcolor](https://github.com/BurntSushi/termcolor) |
| `thin-vec` | `0.2.21` | MIT OR Apache-2.0 | [https://github.com/mozilla/thin-vec](https://github.com/mozilla/thin-vec) |
| `thiserror` | `1.0.69` | MIT OR Apache-2.0 | [https://github.com/dtolnay/thiserror](https://github.com/dtolnay/thiserror) |
| `thiserror` | `2.0.21` | MIT OR Apache-2.0 | [https://github.com/dtolnay/thiserror](https://github.com/dtolnay/thiserror) |
| `thiserror-impl` | `1.0.69` | MIT OR Apache-2.0 | [https://github.com/dtolnay/thiserror](https://github.com/dtolnay/thiserror) |
| `thiserror-impl` | `2.0.21` | MIT OR Apache-2.0 | [https://github.com/dtolnay/thiserror](https://github.com/dtolnay/thiserror) |
| `thread_local` | `1.1.10` | MIT OR Apache-2.0 | [https://github.com/Amanieu/thread_local-rs](https://github.com/Amanieu/thread_local-rs) |
| `tiff` | `0.11.3` | MIT | [https://github.com/image-rs/image-tiff](https://github.com/image-rs/image-tiff) |
| `time` | `0.3.55` | MIT OR Apache-2.0 | [https://github.com/time-rs/time](https://github.com/time-rs/time) |
| `time-core` | `0.1.9` | MIT OR Apache-2.0 | [https://github.com/time-rs/time](https://github.com/time-rs/time) |
| `time-macros` | `0.2.32` | MIT OR Apache-2.0 | [https://github.com/time-rs/time](https://github.com/time-rs/time) |
| `tiny-keccak` | `2.0.2` | CC0-1.0 |  |
| `tiny-skia` | `0.11.4` | BSD-3-Clause | [https://github.com/RazrFalcon/tiny-skia](https://github.com/RazrFalcon/tiny-skia) |
| `tiny-skia-path` | `0.11.4` | BSD-3-Clause | [https://github.com/RazrFalcon/tiny-skia/tree/master/path](https://github.com/RazrFalcon/tiny-skia/tree/master/path) |
| `tiny-skia-path` | `0.12.0` | BSD-3-Clause | [https://github.com/linebender/tiny-skia/tree/master/path](https://github.com/linebender/tiny-skia/tree/master/path) |
| `tinystr` | `0.8.4` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `tinyvec` | `1.13.3` | Zlib OR Apache-2.0 OR MIT | [https://github.com/Lokathor/tinyvec](https://github.com/Lokathor/tinyvec) |
| `tokio` | `1.53.2` | MIT | [https://github.com/tokio-rs/tokio](https://github.com/tokio-rs/tokio) |
| `tokio-macros` | `2.7.2` | MIT | [https://github.com/tokio-rs/tokio](https://github.com/tokio-rs/tokio) |
| `tokio-rustls` | `0.26.6` | MIT OR Apache-2.0 | [https://github.com/rustls/tokio-rustls](https://github.com/rustls/tokio-rustls) |
| `tokio-stream` | `0.1.19` | MIT | [https://github.com/tokio-rs/tokio](https://github.com/tokio-rs/tokio) |
| `tokio-util` | `0.7.20` | MIT | [https://github.com/tokio-rs/tokio](https://github.com/tokio-rs/tokio) |
| `toml` | `0.8.23` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `toml` | `1.1.8+spec-1.1.0` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `toml_datetime` | `0.6.11` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `toml_datetime` | `1.1.2+spec-1.1.0` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `toml_edit` | `0.22.27` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `toml_edit` | `0.25.17+spec-1.1.0` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `toml_parser` | `1.1.5+spec-1.1.0` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `toml_write` | `0.1.2` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `toml_writer` | `1.1.3+spec-1.1.0` | MIT OR Apache-2.0 | [https://github.com/toml-rs/toml](https://github.com/toml-rs/toml) |
| `tower` | `0.5.3` | MIT | [https://github.com/tower-rs/tower](https://github.com/tower-rs/tower) |
| `tower-http` | `0.6.11` | MIT | [https://github.com/tower-rs/tower-http](https://github.com/tower-rs/tower-http) |
| `tower-layer` | `0.3.3` | MIT | [https://github.com/tower-rs/tower](https://github.com/tower-rs/tower) |
| `tower-service` | `0.3.3` | MIT | [https://github.com/tower-rs/tower](https://github.com/tower-rs/tower) |
| `tracing` | `0.1.44` | MIT | [https://github.com/tokio-rs/tracing](https://github.com/tokio-rs/tracing) |
| `tracing-attributes` | `0.1.31` | MIT | [https://github.com/tokio-rs/tracing](https://github.com/tokio-rs/tracing) |
| `tracing-core` | `0.1.36` | MIT | [https://github.com/tokio-rs/tracing](https://github.com/tokio-rs/tracing) |
| `tracing-log` | `0.2.0` | MIT | [https://github.com/tokio-rs/tracing](https://github.com/tokio-rs/tracing) |
| `tracing-subscriber` | `0.3.23` | MIT | [https://github.com/tokio-rs/tracing](https://github.com/tokio-rs/tracing) |
| `transpose` | `0.2.3` | MIT OR Apache-2.0 | [https://github.com/ejmahler/transpose](https://github.com/ejmahler/transpose) |
| `tree-sitter` | `0.27.1` | MIT | [https://github.com/tree-sitter/tree-sitter](https://github.com/tree-sitter/tree-sitter) |
| `tree-sitter-asm` | `0.24.0` | MIT | [https://github.com/RubixDev/tree-sitter-asm](https://github.com/RubixDev/tree-sitter-asm) |
| `tree-sitter-c` | `0.24.2` | MIT | [https://github.com/tree-sitter/tree-sitter-c](https://github.com/tree-sitter/tree-sitter-c) |
| `tree-sitter-c-sharp` | `0.23.5` | MIT | [https://github.com/tree-sitter/tree-sitter-c-sharp](https://github.com/tree-sitter/tree-sitter-c-sharp) |
| `tree-sitter-cmake` | `0.7.5` | MIT | [https://github.com/uyha/tree-sitter-cmake](https://github.com/uyha/tree-sitter-cmake) |
| `tree-sitter-cpp` | `0.23.4` | MIT | [https://github.com/tree-sitter/tree-sitter-cpp](https://github.com/tree-sitter/tree-sitter-cpp) |
| `tree-sitter-css` | `0.25.0` | MIT | [https://github.com/tree-sitter/tree-sitter-css](https://github.com/tree-sitter/tree-sitter-css) |
| `tree-sitter-elixir` | `0.3.5` | Apache-2.0 | [https://github.com/elixir-lang/tree-sitter-elixir](https://github.com/elixir-lang/tree-sitter-elixir) |
| `tree-sitter-erlang` | `0.20.0` | MIT | [https://github.com/WhatsApp/tree-sitter-erlang](https://github.com/WhatsApp/tree-sitter-erlang) |
| `tree-sitter-go` | `0.25.0` | MIT | [https://github.com/tree-sitter/tree-sitter-go](https://github.com/tree-sitter/tree-sitter-go) |
| `tree-sitter-java` | `0.23.5` | MIT | [https://github.com/tree-sitter/tree-sitter-java](https://github.com/tree-sitter/tree-sitter-java) |
| `tree-sitter-javadoc` | `0.3.1` | MIT | [https://github.com/rmuir/tree-sitter-javadoc](https://github.com/rmuir/tree-sitter-javadoc) |
| `tree-sitter-javascript` | `0.25.0` | MIT | [https://github.com/tree-sitter/tree-sitter-javascript](https://github.com/tree-sitter/tree-sitter-javascript) |
| `tree-sitter-json` | `0.24.8` | MIT | [https://github.com/tree-sitter/tree-sitter-json](https://github.com/tree-sitter/tree-sitter-json) |
| `tree-sitter-language` | `0.1.9` | MIT | [https://github.com/tree-sitter/tree-sitter](https://github.com/tree-sitter/tree-sitter) |
| `tree-sitter-llvm` | `1.1.0` | MIT | [https://github.com/tree-sitter/tree-sitter-LLVM](https://github.com/tree-sitter/tree-sitter-LLVM) |
| `tree-sitter-lua` | `0.5.0` | MIT | [https://github.com/tree-sitter-grammars/tree-sitter-lua](https://github.com/tree-sitter-grammars/tree-sitter-lua) |
| `tree-sitter-make` | `1.1.1` | MIT | [https://github.com/tree-sitter-grammars/tree-sitter-make](https://github.com/tree-sitter-grammars/tree-sitter-make) |
| `tree-sitter-md` | `0.5.3` | MIT | [https://github.com/tree-sitter-grammars/tree-sitter-markdown](https://github.com/tree-sitter-grammars/tree-sitter-markdown) |
| `tree-sitter-php` | `0.24.2` | MIT | [https://github.com/tree-sitter/tree-sitter-php](https://github.com/tree-sitter/tree-sitter-php) |
| `tree-sitter-rust` | `0.24.2` | MIT | [https://github.com/tree-sitter/tree-sitter-rust](https://github.com/tree-sitter/tree-sitter-rust) |
| `tree-sitter-scala` | `0.26.2` | MIT | [https://github.com/tree-sitter/tree-sitter-scala](https://github.com/tree-sitter/tree-sitter-scala) |
| `tree-sitter-sequel` | `0.3.11` | MIT | [https://github.com/derekstride/tree-sitter-sql.git](https://github.com/derekstride/tree-sitter-sql.git) |
| `tree-sitter-swift` | `0.7.4` | MIT | [https://github.com/alex-pinkus/tree-sitter-swift](https://github.com/alex-pinkus/tree-sitter-swift) |
| `tree-sitter-toml-ng` | `0.7.0` | MIT | [https://github.com/tree-sitter-grammars/tree-sitter-toml](https://github.com/tree-sitter-grammars/tree-sitter-toml) |
| `tree-sitter-typescript` | `0.23.2` | MIT | [https://github.com/tree-sitter/tree-sitter-typescript](https://github.com/tree-sitter/tree-sitter-typescript) |
| `tree-sitter-zig` | `1.1.2` | MIT | [https://github.com/tree-sitter-grammars/tree-sitter-zig](https://github.com/tree-sitter-grammars/tree-sitter-zig) |
| `tree-sitter-zsh` | `0.63.4` | MIT | [https://github.com/georgeharker/tree-sitter-zsh](https://github.com/georgeharker/tree-sitter-zsh) |
| `try-lock` | `0.2.5` | MIT | [https://github.com/seanmonstar/try-lock](https://github.com/seanmonstar/try-lock) |
| `ttf-parser` | `0.15.2` | MIT OR Apache-2.0 | [https://github.com/RazrFalcon/ttf-parser](https://github.com/RazrFalcon/ttf-parser) |
| `ttf-parser` | `0.25.1` | MIT OR Apache-2.0 | [https://github.com/harfbuzz/ttf-parser](https://github.com/harfbuzz/ttf-parser) |
| `two-face` | `0.4.5` | MIT OR Apache-2.0 | [https://github.com/CosmicHorrorDev/two-face](https://github.com/CosmicHorrorDev/two-face) |
| `typed-arena` | `2.0.2` | MIT | [https://github.com/SimonSapin/rust-typed-arena](https://github.com/SimonSapin/rust-typed-arena) |
| `typed-path` | `0.12.3` | MIT OR Apache-2.0 | [https://github.com/chipsenkbeil/typed-path](https://github.com/chipsenkbeil/typed-path) |
| `typenum` | `1.20.1` | MIT OR Apache-2.0 | [https://github.com/paholg/typenum](https://github.com/paholg/typenum) |
| `typst` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `typst-assets` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst-assets](https://github.com/typst/typst-assets) |
| `typst-eval` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `typst-html` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `typst-layout` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `typst-library` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `typst-macros` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `typst-realize` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `typst-svg` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `typst-syntax` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `typst-timing` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `typst-utils` | `0.15.1` | Apache-2.0 | [https://github.com/typst/typst](https://github.com/typst/typst) |
| `unic-langid` | `0.9.6` | MIT OR Apache-2.0 | [https://github.com/zbraniecki/unic-locale](https://github.com/zbraniecki/unic-locale) |
| `unic-langid-impl` | `0.9.6` | MIT OR Apache-2.0 | [https://github.com/zbraniecki/unic-locale](https://github.com/zbraniecki/unic-locale) |
| `unic-langid-macros` | `0.9.6` | MIT OR Apache-2.0 | [https://github.com/zbraniecki/unic-locale](https://github.com/zbraniecki/unic-locale) |
| `unic-langid-macros-impl` | `0.9.6` | MIT OR Apache-2.0 | [https://github.com/zbraniecki/unic-locale](https://github.com/zbraniecki/unic-locale) |
| `unicase` | `2.10.0` | MIT OR Apache-2.0 | [https://github.com/seanmonstar/unicase](https://github.com/seanmonstar/unicase) |
| `unicode-bidi` | `0.3.18` | MIT OR Apache-2.0 | [https://github.com/servo/unicode-bidi](https://github.com/servo/unicode-bidi) |
| `unicode-bidi-mirroring` | `0.4.0` | MIT/Apache-2.0 | [https://github.com/RazrFalcon/unicode-bidi-mirroring](https://github.com/RazrFalcon/unicode-bidi-mirroring) |
| `unicode-ccc` | `0.4.0` | MIT/Apache-2.0 | [https://github.com/RazrFalcon/unicode-ccc](https://github.com/RazrFalcon/unicode-ccc) |
| `unicode-ident` | `1.0.27` | (MIT OR Apache-2.0) AND Unicode-3.0 | [https://github.com/dtolnay/unicode-ident](https://github.com/dtolnay/unicode-ident) |
| `unicode-math-class` | `0.1.0` | MIT OR Apache-2.0 | [https://github.com/typst/unicode-math-class](https://github.com/typst/unicode-math-class) |
| `unicode-normalization` | `0.1.26` | (MIT OR Apache-2.0) AND Unicode-3.0 | [https://github.com/unicode-rs/unicode-normalization](https://github.com/unicode-rs/unicode-normalization) |
| `unicode-properties` | `0.1.4` | MIT/Apache-2.0 | [https://github.com/unicode-rs/unicode-properties](https://github.com/unicode-rs/unicode-properties) |
| `unicode-script` | `0.5.8` | MIT OR Apache-2.0 | [https://github.com/unicode-rs/unicode-script](https://github.com/unicode-rs/unicode-script) |
| `unicode-segmentation` | `1.13.3` | MIT OR Apache-2.0 | [https://github.com/unicode-rs/unicode-segmentation](https://github.com/unicode-rs/unicode-segmentation) |
| `unicode-vo` | `0.1.0` | MIT/Apache-2.0 | [https://github.com/RazrFalcon/unicode-vo](https://github.com/RazrFalcon/unicode-vo) |
| `unicode-width` | `0.2.2` | MIT OR Apache-2.0 | [https://github.com/unicode-rs/unicode-width](https://github.com/unicode-rs/unicode-width) |
| `unicode-xid` | `0.2.6` | MIT OR Apache-2.0 | [https://github.com/unicode-rs/unicode-xid](https://github.com/unicode-rs/unicode-xid) |
| `unsafe-libyaml` | `0.2.11` | MIT | [https://github.com/dtolnay/unsafe-libyaml](https://github.com/dtolnay/unsafe-libyaml) |
| `unscanny` | `0.1.0` | MIT OR Apache-2.0 | [https://github.com/typst/unscanny](https://github.com/typst/unscanny) |
| `untrusted` | `0.9.0` | ISC | [https://github.com/briansmith/untrusted](https://github.com/briansmith/untrusted) |
| `url` | `2.5.8` | MIT OR Apache-2.0 | [https://github.com/servo/rust-url](https://github.com/servo/rust-url) |
| `urlencoding` | `2.1.3` | MIT | [https://github.com/kornelski/rust_urlencoding](https://github.com/kornelski/rust_urlencoding) |
| `usvg` | `0.47.0` | Apache-2.0 OR MIT | [https://github.com/linebender/resvg](https://github.com/linebender/resvg) |
| `usvg` | `0.48.1` | Apache-2.0 OR MIT | [https://github.com/linebender/resvg](https://github.com/linebender/resvg) |
| `utf16_iter` | `1.0.5` | Apache-2.0 OR MIT | [https://github.com/hsivonen/utf16_iter](https://github.com/hsivonen/utf16_iter) |
| `utf8_iter` | `1.0.4` | Apache-2.0 OR MIT | [https://github.com/hsivonen/utf8_iter](https://github.com/hsivonen/utf8_iter) |
| `utf8parse` | `0.2.2` | Apache-2.0 OR MIT | [https://github.com/alacritty/vte](https://github.com/alacritty/vte) |
| `uuid` | `1.28.0` | Apache-2.0 OR MIT | [https://github.com/uuid-rs/uuid](https://github.com/uuid-rs/uuid) |
| `v_escape-base` | `0.1.0` | MIT/Apache-2.0 | [https://github.com/zzau13/v_escape](https://github.com/zzau13/v_escape) |
| `v_frame` | `0.3.9` | BSD-2-Clause | [https://github.com/rust-av/v_frame](https://github.com/rust-av/v_frame) |
| `v_htmlescape` | `0.17.0` | MIT/Apache-2.0 | [https://github.com/zzau13/v_escape](https://github.com/zzau13/v_escape) |
| `valuable` | `0.1.1` | MIT | [https://github.com/tokio-rs/valuable](https://github.com/tokio-rs/valuable) |
| `vello_common` | `0.0.8` | Apache-2.0 OR MIT | [https://github.com/linebender/vello](https://github.com/linebender/vello) |
| `vello_common` | `0.0.9` | Apache-2.0 OR MIT | [https://github.com/linebender/vello](https://github.com/linebender/vello) |
| `vello_cpu` | `0.0.8` | Apache-2.0 OR MIT | [https://github.com/linebender/vello](https://github.com/linebender/vello) |
| `version_check` | `0.9.5` | MIT/Apache-2.0 | [https://github.com/SergioBenitez/version_check](https://github.com/SergioBenitez/version_check) |
| `visibility` | `0.1.1` | Zlib OR MIT OR Apache-2.0 | [https://github.com/danielhenrymantilla/visibility.rs](https://github.com/danielhenrymantilla/visibility.rs) |
| `walkdir` | `2.5.0` | Unlicense/MIT | [https://github.com/BurntSushi/walkdir](https://github.com/BurntSushi/walkdir) |
| `want` | `0.3.2` | MIT | [https://github.com/seanmonstar/want](https://github.com/seanmonstar/want) |
| `wasi` | `0.11.1+wasi-snapshot-preview1` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [https://github.com/bytecodealliance/wasi](https://github.com/bytecodealliance/wasi) |
| `wasip2` | `1.0.4+wasi-0.2.12` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [https://github.com/bytecodealliance/wasi-rs](https://github.com/bytecodealliance/wasi-rs) |
| `wasm-bindgen` | `0.2.129` | MIT OR Apache-2.0 | [https://github.com/wasm-bindgen/wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen) |
| `wasm-bindgen-futures` | `0.4.79` | MIT OR Apache-2.0 | [https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures) |
| `wasm-bindgen-macro` | `0.2.129` | MIT OR Apache-2.0 | [https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro) |
| `wasm-bindgen-macro-support` | `0.2.129` | MIT OR Apache-2.0 | [https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support](https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support) |
| `wasm-bindgen-shared` | `0.2.129` | MIT OR Apache-2.0 | [https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared) |
| `wasmi` | `1.1.0` | MIT/Apache-2.0 | [https://github.com/wasmi-labs/wasmi](https://github.com/wasmi-labs/wasmi) |
| `wasmi_collections` | `1.1.0` | MIT/Apache-2.0 | [https://github.com/wasmi-labs/wasmi](https://github.com/wasmi-labs/wasmi) |
| `wasmi_core` | `1.1.0` | MIT/Apache-2.0 | [https://github.com/wasmi-labs/wasmi](https://github.com/wasmi-labs/wasmi) |
| `wasmi_ir` | `1.1.0` | MIT/Apache-2.0 | [https://github.com/wasmi-labs/wasmi](https://github.com/wasmi-labs/wasmi) |
| `wasmparser` | `0.239.0` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wasmparser](https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wasmparser) |
| `wasmparser` | `0.260.0` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wasmparser](https://github.com/bytecodealliance/wasm-tools/tree/main/crates/wasmparser) |
| `wayland-backend` | `0.3.17` | MIT | [https://github.com/smithay/wayland-rs](https://github.com/smithay/wayland-rs) |
| `wayland-client` | `0.31.15` | MIT | [https://github.com/smithay/wayland-rs](https://github.com/smithay/wayland-rs) |
| `wayland-csd-frame` | `0.3.0` | MIT | [https://github.com/rust-windowing/wayland-csd-frame](https://github.com/rust-windowing/wayland-csd-frame) |
| `wayland-cursor` | `0.31.14` | MIT | [https://github.com/smithay/wayland-rs](https://github.com/smithay/wayland-rs) |
| `wayland-protocols` | `0.32.13` | MIT | [https://github.com/smithay/wayland-rs](https://github.com/smithay/wayland-rs) |
| `wayland-protocols-plasma` | `0.3.12` | MIT | [https://github.com/smithay/wayland-rs](https://github.com/smithay/wayland-rs) |
| `wayland-protocols-wlr` | `0.3.12` | MIT | [https://github.com/smithay/wayland-rs](https://github.com/smithay/wayland-rs) |
| `wayland-scanner` | `0.31.11` | MIT | [https://github.com/smithay/wayland-rs](https://github.com/smithay/wayland-rs) |
| `wayland-sys` | `0.31.11` | MIT | [https://github.com/smithay/wayland-rs](https://github.com/smithay/wayland-rs) |
| `web-sys` | `0.3.106` | MIT OR Apache-2.0 | [https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys) |
| `web-time` | `1.1.0` | MIT OR Apache-2.0 | [https://github.com/daxpedda/web-time](https://github.com/daxpedda/web-time) |
| `webpki-roots` | `1.0.9` | CDLA-Permissive-2.0 | [https://github.com/rustls/webpki-roots](https://github.com/rustls/webpki-roots) |
| `weezl` | `0.1.12` | MIT OR Apache-2.0 | [https://github.com/image-rs/weezl](https://github.com/image-rs/weezl) |
| `wesl` | `0.4.4` | MIT OR Apache-2.0 | [https://github.com/wgsl-tooling-wg/wesl-rs](https://github.com/wgsl-tooling-wg/wesl-rs) |
| `wesl-macros` | `0.4.4` | MIT OR Apache-2.0 | [https://github.com/wgsl-tooling-wg/wesl-rs](https://github.com/wgsl-tooling-wg/wesl-rs) |
| `wgpu` | `30.0.1` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) |
| `wgpu-core` | `30.0.1` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) |
| `wgpu-core-deps-apple` | `30.0.1` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) |
| `wgpu-core-deps-emscripten` | `30.0.1` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) |
| `wgpu-core-deps-windows-linux-android` | `30.0.1` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) |
| `wgpu-hal` | `30.0.1` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) |
| `wgpu-naga-bridge` | `30.0.1` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) |
| `wgpu-types` | `30.0.1` | MIT OR Apache-2.0 | [https://github.com/gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) |
| `wgsl-parse` | `0.4.4` | MIT OR Apache-2.0 | [https://github.com/wgsl-tooling-wg/wesl-rs](https://github.com/wgsl-tooling-wg/wesl-rs) |
| `wgsl-types` | `0.4.4` | MIT OR Apache-2.0 | [https://github.com/wgsl-tooling-wg/wesl-rs](https://github.com/wgsl-tooling-wg/wesl-rs) |
| `wide` | `1.7.1` | Zlib OR Apache-2.0 OR MIT | [https://github.com/Lokathor/wide](https://github.com/Lokathor/wide) |
| `winapi-util` | `0.1.11` | Unlicense OR MIT | [https://github.com/BurntSushi/winapi-util](https://github.com/BurntSushi/winapi-util) |
| `windowfunctions` | `0.1.1` | MIT | [https://github.com/HEnquist/windowfunctions-rs](https://github.com/HEnquist/windowfunctions-rs) |
| `windows` | `0.62.2` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-collections` | `0.3.2` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-core` | `0.62.2` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-future` | `0.3.2` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-implement` | `0.60.2` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-interface` | `0.59.3` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-link` | `0.2.1` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-numerics` | `0.3.1` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-result` | `0.4.1` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-strings` | `0.5.1` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-sys` | `0.52.0` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-sys` | `0.59.0` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-sys` | `0.61.2` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-targets` | `0.52.6` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows-threading` | `0.2.1` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_aarch64_gnullvm` | `0.52.6` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_aarch64_msvc` | `0.52.6` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_i686_gnu` | `0.52.6` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_i686_gnullvm` | `0.52.6` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_i686_msvc` | `0.52.6` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_x86_64_gnu` | `0.52.6` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_x86_64_gnullvm` | `0.52.6` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `windows_x86_64_msvc` | `0.52.6` | MIT OR Apache-2.0 | [https://github.com/microsoft/windows-rs](https://github.com/microsoft/windows-rs) |
| `winit` | `0.30.13` | Apache-2.0 | [https://github.com/rust-windowing/winit](https://github.com/rust-windowing/winit) |
| `winnow` | `0.7.15` | MIT | [https://github.com/winnow-rs/winnow](https://github.com/winnow-rs/winnow) |
| `winnow` | `1.0.4` | MIT | [https://github.com/winnow-rs/winnow](https://github.com/winnow-rs/winnow) |
| `wit-bindgen` | `0.57.1` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [https://github.com/bytecodealliance/wit-bindgen](https://github.com/bytecodealliance/wit-bindgen) |
| `write16` | `1.0.0` | Apache-2.0 OR MIT | [https://github.com/hsivonen/write16](https://github.com/hsivonen/write16) |
| `writeable` | `0.6.4` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `x11-dl` | `2.21.0` | MIT | [https://github.com/AltF02/x11-rs.git](https://github.com/AltF02/x11-rs.git) |
| `x11rb` | `0.13.2` | MIT OR Apache-2.0 | [https://github.com/psychon/x11rb](https://github.com/psychon/x11rb) |
| `x11rb-protocol` | `0.13.2` | MIT OR Apache-2.0 | [https://github.com/psychon/x11rb](https://github.com/psychon/x11rb) |
| `xattr` | `1.6.1` | MIT OR Apache-2.0 | [https://github.com/Stebalien/xattr](https://github.com/Stebalien/xattr) |
| `xcursor` | `0.3.11` | MIT | [https://github.com/esposm03/xcursor-rs](https://github.com/esposm03/xcursor-rs) |
| `xkbcommon-dl` | `0.4.2` | MIT | [https://github.com/rust-windowing/xkbcommon-dl](https://github.com/rust-windowing/xkbcommon-dl) |
| `xkeysym` | `0.2.1` | MIT OR Apache-2.0 OR Zlib | [https://github.com/notgull/xkeysym](https://github.com/notgull/xkeysym) |
| `xml-rs` | `0.8.29` | MIT | [https://github.com/kornelski/xml-rs](https://github.com/kornelski/xml-rs) |
| `xmlwriter` | `0.1.0` | MIT | [https://github.com/RazrFalcon/xmlwriter](https://github.com/RazrFalcon/xmlwriter) |
| `xz2` | `0.1.7` | MIT/Apache-2.0 | [https://github.com/alexcrichton/xz2-rs](https://github.com/alexcrichton/xz2-rs) |
| `y4m` | `0.8.0` | MIT | [https://github.com/image-rs/y4m.git](https://github.com/image-rs/y4m.git) |
| `yaml-rust` | `0.4.5` | MIT/Apache-2.0 | [https://github.com/chyh1990/yaml-rust](https://github.com/chyh1990/yaml-rust) |
| `yoke` | `0.8.3` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `yoke-derive` | `0.8.4` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zerocopy` | `0.8.63` | BSD-2-Clause OR Apache-2.0 OR MIT | [https://github.com/google/zerocopy](https://github.com/google/zerocopy) |
| `zerocopy-derive` | `0.8.63` | BSD-2-Clause OR Apache-2.0 OR MIT | [https://github.com/google/zerocopy](https://github.com/google/zerocopy) |
| `zerofrom` | `0.1.8` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zerofrom-derive` | `0.1.8` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zeroize` | `1.9.1` | Apache-2.0 OR MIT | [https://github.com/RustCrypto/utils](https://github.com/RustCrypto/utils) |
| `zerotrie` | `0.2.5` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zerovec` | `0.11.8` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zerovec-derive` | `0.11.6` | Unicode-3.0 | [https://github.com/unicode-org/icu4x](https://github.com/unicode-org/icu4x) |
| `zip` | `2.6.1` | MIT | [https://github.com/zip-rs/zip2.git](https://github.com/zip-rs/zip2.git) |
| `zlib-rs` | `0.6.8` | Zlib | [https://github.com/trifectatechfoundation/zlib-rs](https://github.com/trifectatechfoundation/zlib-rs) |
| `zmij` | `1.0.23` | MIT | [https://github.com/dtolnay/zmij](https://github.com/dtolnay/zmij) |
| `zopfli` | `0.8.4` | Apache-2.0 | [https://github.com/zopfli-rs/zopfli](https://github.com/zopfli-rs/zopfli) |
| `zune-core` | `0.5.3` | MIT OR Apache-2.0 OR Zlib | [https://github.com/etemesi254/zune-image](https://github.com/etemesi254/zune-image) |
| `zune-inflate` | `0.2.54` | MIT OR Apache-2.0 OR Zlib |  |
| `zune-jpeg` | `0.5.15` | MIT OR Apache-2.0 OR Zlib | [https://github.com/etemesi254/zune-image/tree/dev/crates/zune-jpeg](https://github.com/etemesi254/zune-image/tree/dev/crates/zune-jpeg) |

---

## 9. Common License Texts

### 9.1 MIT License
```
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### 9.2 Apache License 2.0
```
Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

    http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```

### 9.3 ISC License
```
Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

### 9.4 SIL Open Font License 1.1
Full terms available at: https://openfontlicense.org
```
This Font Software is licensed under the SIL Open Font License, Version 1.1.
The fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works.
```

### 9.5 Mozilla Public License 2.0 (MPL-2.0)
Full terms available at: https://www.mozilla.org/en-US/MPL/2.0/
```
This Source Code Form is subject to the terms of the Mozilla Public
License, v. 2.0. If a copy of the MPL was not distributed with this
file, You can obtain one at https://mozilla.org/MPL/2.0/.
```
