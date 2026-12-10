#!/usr/bin/env python3
"""
generate-third-party-licenses.py
--------------------------------
Generates a comprehensive, standardized THIRD_PARTY_LICENSES.md file documenting
all third-party Rust crates, bundled fonts, icon sets, graphics subsystems,
vendored libraries, and AI model terms for J2V.

Can be run standalone:
    python scripts/generate-third-party-licenses.py
    python scripts/generate-third-party-licenses.py --output dist/THIRD_PARTY_LICENSES.md
    python scripts/generate-third-party-licenses.py --check
"""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path


def get_repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def get_cargo_metadata(repo_root: Path) -> dict:
    env = os.environ.copy()
    if sys.platform == "win32":
        if os.path.exists(r"C:\rust\target"):
            env["CARGO_TARGET_DIR"] = r"C:\rust\target"
        if os.path.exists(r"C:\rust\cargo_home"):
            env["CARGO_HOME"] = r"C:\rust\cargo_home"

    # Try offline first for speed
    cmd = ["cargo", "metadata", "--format-version", "1", "--offline"]
    try:
        res = subprocess.run(
            cmd,
            cwd=str(repo_root),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8-sig",
            env=env,
        )
        if res.returncode == 0:
            return json.loads(res.stdout)
    except Exception:
        pass

    # Fallback to online metadata
    cmd = ["cargo", "metadata", "--format-version", "1"]
    res = subprocess.run(
        cmd,
        cwd=str(repo_root),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8-sig",
        env=env,
    )
    if res.returncode != 0:
        raise RuntimeError(f"cargo metadata failed: {res.stderr}")
    return json.loads(res.stdout)


def generate_markdown(metadata: dict) -> str:
    workspace_members = set(metadata.get("workspace_members", []))
    all_packages = metadata.get("packages", [])

    third_party_pkgs = []
    for pkg in all_packages:
        if pkg["id"] in workspace_members:
            continue
        lic = pkg.get("license") or pkg.get("license_file") or "Unknown"
        name = pkg["name"]
        ver = pkg["version"]
        repo = pkg.get("repository") or ""
        desc = (pkg.get("description") or "").replace("\n", " ").strip()
        third_party_pkgs.append({
            "name": name,
            "version": ver,
            "license": lic,
            "repository": repo,
            "description": desc,
        })

    # Sort uniquely by name
    third_party_pkgs.sort(key=lambda x: (x["name"].lower(), x["version"]))

    # Group by license family
    mpl_pkgs = [p for p in third_party_pkgs if "MPL" in p["license"]]
    bsd_pkgs = [p for p in third_party_pkgs if "BSD" in p["license"]]
    apache_pkgs = [p for p in third_party_pkgs if "Apache" in p["license"] and "MIT" not in p["license"]]

    lines = []
    lines.append("# Third-Party Software Notices and Licenses")
    lines.append("")
    lines.append("> **J2V** is proprietary / source-available software owned by **ThinTake (OPC) Private Limited**.")
    lines.append("> For licensing terms governing the J2V engine itself, see [`LICENSE`](LICENSE).")
    lines.append("")
    lines.append("This document provides notice, attribution, and license details for third-party open-source")
    lines.append("software, fonts, icons, AI models, and graphics libraries incorporated into or used by J2V.")
    lines.append("")
    lines.append("---")
    lines.append("")
    lines.append("## Table of Contents")
    lines.append("")
    lines.append("1. [Mozilla Public License 2.0 (MPL-2.0) Notice & Source Availability](#1-mozilla-public-license-20-mpl-20-notice--source-availability)")
    lines.append("2. [Graphics & Rendering Subsystems (Google Skia, FreeType, HarfBuzz)](#2-graphics--rendering-subsystems)")
    lines.append("3. [Vendored 3D Subsystem (Kiss3d)](#3-vendored-3d-subsystem-kiss3d)")
    lines.append("4. [Bundled Fonts & Trademark Notices](#4-bundled-fonts--trademark-notices)")
    lines.append("5. [Bundled Icon Packs](#5-bundled-icon-packs)")
    lines.append("6. [AI Models & Speech Processing Terms](#6-ai-models--speech-processing-terms)")
    lines.append("7. [External Tool Invocation (FFmpeg)](#7-external-tool-invocation-ffmpeg)")
    lines.append("8. [Complete Rust Crates Inventory](#8-complete-rust-crates-inventory)")
    lines.append("9. [Common License Texts](#9-common-license-texts)")
    lines.append("")
    lines.append("---")
    lines.append("")

    # Section 1: MPL-2.0
    lines.append("## 1. Mozilla Public License 2.0 (MPL-2.0) Notice & Source Availability")
    lines.append("")
    lines.append("Certain components of J2V are licensed under the **Mozilla Public License, Version 2.0 (MPL-2.0)**.")
    lines.append("Under Section 3.3 of the MPL-2.0, J2V combines these components into a **Larger Work** without")
    lines.append("altering the licensing of the surrounding J2V engine.")
    lines.append("")
    lines.append("Under Section 3.2 of the MPL-2.0, recipients of executable distributions are informed that the source")
    lines.append("code for all MPL-covered files is freely available upstream without modification:")
    lines.append("")
    lines.append("| Component | Upstream Repository | License | Purpose in J2V |")
    lines.append("| :--- | :--- | :--- | :--- |")
    lines.append("| **Symphonia** (and codecs) | [github.com/pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) | MPL-2.0 | Pure Rust audio demuxing and decoding (MP3, AAC, FLAC, WAV, OGG) |")
    lines.append("| **LightningCSS** | [github.com/parcel-bundler/lightningcss](https://github.com/parcel-bundler/lightningcss) | MPL-2.0 | High-performance CSS tokenization, AST parser, and selector matching |")
    lines.append("| **cssparser** | [github.com/servo/rust-cssparser](https://github.com/servo/rust-cssparser) | MPL-2.0 | CSS token stream parser |")
    lines.append("| **Smartstring** | [github.com/bodil/smartstring](https://github.com/bodil/smartstring) | MPL-2.0+ | Compact string allocation optimization |")
    lines.append("")
    lines.append("J2V uses these libraries as unmodified dependencies obtained via standard package managers (`crates.io`).")
    lines.append("Full text of the MPL-2.0 is provided in [Section 9.5](#95-mozilla-public-license-20-mpl-20).")
    lines.append("")
    lines.append("---")
    lines.append("")

    # Section 2: Skia & Subsystems
    lines.append("## 2. Graphics & Rendering Subsystems")
    lines.append("")
    lines.append("### Google Skia")
    lines.append("- **License**: BSD-3-Clause (`Copyright (c) 2011 Google LLC`)")
    lines.append("- **Bindings**: `skia-safe` (MIT License, `Copyright (c) 2019-2026 Long Huynh Huu and rust-skia contributors`)")
    lines.append("- **Description**: J2V utilizes Google Skia for 2D hardware-accelerated rasterization, path operations, canvas shaders, and color management.")
    lines.append("")
    lines.append("### The FreeType Project")
    lines.append("- **License**: FreeType Project License (FTL) / GPLv2 dual-license.")
    lines.append("- **Attribution Statement**: *Portions of this software are copyright © 1996-2026 The FreeType Project (www.freetype.org). All rights reserved.*")
    lines.append("")
    lines.append("### HarfBuzz")
    lines.append("- **License**: MIT-style permissive license (`Copyright © 2010,2011,2012 Google, Inc.; Copyright © 2012 Mozilla Foundation; Copyright © 2011 Codethink Limited`).")
    lines.append("- **Description**: Used for high-quality Unicode text shaping and OpenType font layout.")
    lines.append("")
    lines.append("### ICU (International Components for Unicode)")
    lines.append("- **License**: Unicode License (Unicode-DFS-2016 / Unicode-3.0, `Copyright © 1991-2026 Unicode, Inc.`).")
    lines.append("- **Description**: Used for Unicode normalization, segmentation, and bidirectional text algorithms.")
    lines.append("")
    lines.append("---")
    lines.append("")

    # Section 3: Kiss3d
    lines.append("## 3. Vendored 3D Subsystem (Kiss3d)")
    lines.append("")
    lines.append("J2V includes a customized vendored build of `kiss3d` under [`vendor/kiss3d/`](vendor/kiss3d/)")
    lines.append("with thread-safety and DirectX 12 fallback patches (documented in [`vendor/PATCHES.md`](vendor/PATCHES.md)).")
    lines.append("")
    lines.append("```")
    lines.append("Copyright (c) 2013, Sébastien Crozet")
    lines.append("All rights reserved.")
    lines.append("")
    lines.append("Redistribution and use in source and binary forms, with or without")
    lines.append("modification, are permitted provided that the following conditions are met:")
    lines.append("")
    lines.append("1. Redistributions of source code must retain the above copyright notice, this")
    lines.append("   list of conditions and the following disclaimer.")
    lines.append("")
    lines.append("2. Redistributions in binary form must reproduce the above copyright notice,")
    lines.append("   this list of conditions and the following disclaimer in the documentation")
    lines.append("   and/or other materials provided with the distribution.")
    lines.append("")
    lines.append("3. Neither the name of the author nor the names of its contributors may be used")
    lines.append("   to endorse or promote products derived from this software without specific")
    lines.append("   prior written permission.")
    lines.append("")
    lines.append("THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS \"AS IS\" AND")
    lines.append("ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED")
    lines.append("WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE")
    lines.append("DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE")
    lines.append("FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL")
    lines.append("DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR")
    lines.append("SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER")
    lines.append("CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,")
    lines.append("OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE")
    lines.append("OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.")
    lines.append("```")
    lines.append("")
    lines.append("---")
    lines.append("")

    # Section 4: Fonts
    lines.append("## 4. Bundled Fonts & Trademark Notices")
    lines.append("")
    lines.append("J2V bundles select open-source variable fonts in [`assets/fonts/`](assets/fonts/) to provide")
    lines.append("deterministic, platform-independent text rendering across Linux, macOS, and Windows.")
    lines.append("All bundled fonts are licensed under the **SIL Open Font License, Version 1.1 (OFL-1.1)**:")
    lines.append("")
    lines.append("- **Google Sans** (`assets/fonts/Google_Sans/`):")
    lines.append("  - Copyright: *Copyright 2025 The Google Sans Project Authors (github.com/googlefonts/googlesans)*")
    lines.append("  - License: SIL Open Font License 1.1 ([`OFL.txt`](assets/fonts/Google_Sans/OFL.txt)).")
    lines.append("  - **Trademark Notice**: *“Google” and “Google Sans” are registered trademarks of Google LLC.* Under the OFL, modified versions may not use Reserved Font Names without explicit written permission.")
    lines.append("- **Noto Sans Family** (`assets/fonts/Noto_*`):")
    lines.append("  - Includes `Noto Sans Mono`, `Noto Sans JP`, `Noto Sans KR`, `Noto Sans SC`, `Noto Sans TC`, `Noto Sans Symbols`, and `Noto Color Emoji`.")
    lines.append("  - Copyright: *Copyright 2022 The Noto Project Authors (github.com/notofonts)*")
    lines.append("  - License: SIL Open Font License 1.1.")
    lines.append("- **KaTeX Math Fonts** (embedded in dynamic math plugin `j2v-math` via `ratex-katex-fonts`):")
    lines.append("  - Upstream: [github.com/KaTeX/KaTeX](https://github.com/KaTeX/KaTeX)")
    lines.append("  - Copyright: *Copyright (c) 2009-2010, Design Science, Inc.; Khan Academy and contributors*")
    lines.append("  - License: SIL Open Font License 1.1 ([`licenses/ratex/SIL-OFL-1.1.txt`](licenses/ratex/SIL-OFL-1.1.txt)).")
    lines.append("  - Attribution: [`licenses/ratex/KaTeX-fonts-NOTICE.txt`](licenses/ratex/KaTeX-fonts-NOTICE.txt).")
    lines.append("- **RaTeX** (math parser/layout in dynamic plugin `j2v-math`):")
    lines.append("  - Upstream: [github.com/erweixin/RaTeX](https://github.com/erweixin/RaTeX)")
    lines.append("  - Copyright: *Copyright (c) erweixin*")
    lines.append("  - License: MIT ([`licenses/ratex/RaTeX-LICENSE.txt`](licenses/ratex/RaTeX-LICENSE.txt)).")
    lines.append("")
    lines.append("---")
    lines.append("")

    # Section 5: Icons
    lines.append("## 5. Bundled Icon Packs")
    lines.append("")
    lines.append("J2V includes an offline, vendored binary icon archive ([`crates/j2v-icons/data/icons.pack`](crates/j2v-icons/data/icons.pack))")
    lines.append("compiled from upstream open-source icon sets. Specific terms are documented in [`crates/j2v-icons/data/LICENSES.md`](crates/j2v-icons/data/LICENSES.md):")
    lines.append("")
    lines.append("| Icon Set | Upstream | License | Attribution & Terms |")
    lines.append("| :--- | :--- | :--- | :--- |")
    lines.append("| **Lucide** | [github.com/lucide-icons/lucide](https://github.com/lucide-icons/lucide) | ISC | Copyright (c) Lucide Contributors |")
    lines.append("| **Tabler Icons** | [github.com/tabler/tabler-icons](https://github.com/tabler/tabler-icons) | MIT | Copyright (c) 2020-2026 Paweł Kuna |")
    lines.append("| **Simple Icons** | [github.com/simple-icons/simple-icons](https://github.com/simple-icons/simple-icons) | CC0-1.0 | Vector artwork is CC0 (Public Domain). **Brand logos remain the trademarks of their respective owners.** Inclusion does not imply endorsement. |")
    lines.append("| **Material Symbols** | [github.com/google/material-design-icons](https://github.com/google/material-design-icons) | Apache-2.0 | Copyright (c) Google LLC |")
    lines.append("")
    lines.append("---")
    lines.append("")

    # Section 6: AI Models
    lines.append("## 6. AI Models & Speech Processing Terms")
    lines.append("")
    lines.append("### Meta MMS Forced Aligner (`services/aligner/`)")
    lines.append("- **Model**: `onnx-community/mms-300m-1130-forced-aligner-ONNX` (Meta AI).")
    lines.append("- **License**: **Creative Commons Attribution-NonCommercial 4.0 (CC-BY-NC 4.0)**.")
    lines.append("- **Usage Notice**: J2V **never bundles** these model weights in repository checkouts or release binaries. When users run the optional Docker alignment service, the weights are fetched at runtime. **Due to the CC-BY-NC 4.0 license, using this optional alignment container for commercial client work or commercial SaaS pipelines is prohibited by Meta without an explicit commercial license.** J2V's core renderer operates independently using fallback word-count reading pace estimation when this service is not present.")
    lines.append("")
    lines.append("### WhisperX Forced Aligner (`services/whisperx-aligner/`)")
    lines.append("- **Software**: [WhisperX](https://github.com/m-bain/whisperX) alignment component (`whisperx.align` / `load_align_model`) — **BSD 2-Clause License**. Only forced alignment of the known transcript is used; Whisper ASR and diarization models are not included in the service image.")
    lines.append("- **English Model (baked into the aligner image)**: `facebook/wav2vec2-base-960h` (Meta AI) — **Apache License 2.0**.")
    lines.append("- **Per-Language Models**: Downloaded on first use from Hugging Face / torchaudio bundles, under each model's own license as stated on its model page. The default fr/de/es/it VoxPopuli wav2vec2 models (`VOXPOPULI_ASR_BASE_10K_*`) are **CC-BY-NC 4.0**; other Hugging Face-hosted defaults vary (Apache-2.0 to no license declared). Deployments are responsible for verifying the license of the specific language model they run, in particular before commercial use.")
    lines.append("- **Usage Notice**: No aligner weights are committed to this repository or bundled into J2V release binaries. The English Apache-2.0 weights are downloaded from Hugging Face at WhisperX image build time; all other language weights are downloaded at runtime into the container's model cache.")
    lines.append("")
    lines.append("### Supertonic TTS (`services/supertonic/`)")
    lines.append("- **Model**: `supertonic-3` (Supertone).")
    lines.append("- **License**: Python code is MIT; model weights are licensed under the **BigScience Open Responsible AI License (Open RAIL-M)**.")
    lines.append("- **Usage Notice**: Open RAIL-M allows commercial generation but imposes strict behavioral restrictions against deceptive impersonation, deepfakes without consent, or unlawful audio generation.")
    lines.append("")
    lines.append("---")
    lines.append("")

    # Section 7: FFmpeg
    lines.append("## 7. External Tool Invocation (FFmpeg)")
    lines.append("")
    lines.append("J2V interacts with FFmpeg exclusively by spawning external CLI subprocesses (`ffmpeg` / `ffmpeg.exe`)")
    lines.append("and streaming uncompressed YUV video and PCM audio frames over standard OS pipes (`stdin`/`stdout`).")
    lines.append("")
    lines.append("- **No Static or Dynamic Linking**: J2V does not link against `libavcodec`, `libavformat`, or `libavutil` at compile time.")
    lines.append("- **System Prerequisite**: Users provide their own installed FFmpeg binary on `PATH`.")
    lines.append("- When distributing pre-packaged container images (e.g., Docker) containing FFmpeg, the container image retains FFmpeg's respective LGPLv2.1 / GPLv2/v3 license terms depending on build configuration.")
    lines.append("")
    lines.append("---")
    lines.append("")

    # Section 8: Inventory Table
    lines.append("## 8. Complete Rust Crates Inventory")
    lines.append("")
    lines.append(f"The following {len(third_party_pkgs)} third-party crates are included in J2V's dependency graph:")
    lines.append("")
    lines.append("| Crate | Version | License | Repository |")
    lines.append("| :--- | :--- | :--- | :--- |")
    for p in third_party_pkgs:
        name = p["name"]
        ver = p["version"]
        lic = p["license"]
        repo = p["repository"]
        repo_link = f"[{repo}]({repo})" if repo.startswith("http") else repo
        lines.append(f"| `{name}` | `{ver}` | {lic} | {repo_link} |")

    lines.append("")
    lines.append("---")
    lines.append("")

    # Section 9: Common License Texts
    lines.append("## 9. Common License Texts")
    lines.append("")
    lines.append("### 9.1 MIT License")
    lines.append("```")
    lines.append("Permission is hereby granted, free of charge, to any person obtaining a copy")
    lines.append("of this software and associated documentation files (the \"Software\"), to deal")
    lines.append("in the Software without restriction, including without limitation the rights")
    lines.append("to use, copy, modify, merge, publish, distribute, sublicense, and/or sell")
    lines.append("copies of the Software, and to permit persons to whom the Software is")
    lines.append("furnished to do so, subject to the following conditions:")
    lines.append("")
    lines.append("The above copyright notice and this permission notice shall be included in all")
    lines.append("copies or substantial portions of the Software.")
    lines.append("")
    lines.append("THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR")
    lines.append("IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,")
    lines.append("FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE")
    lines.append("AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER")
    lines.append("LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,")
    lines.append("OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE")
    lines.append("SOFTWARE.")
    lines.append("```")
    lines.append("")

    lines.append("### 9.2 Apache License 2.0")
    lines.append("```")
    lines.append("Licensed under the Apache License, Version 2.0 (the \"License\");")
    lines.append("you may not use this file except in compliance with the License.")
    lines.append("You may obtain a copy of the License at")
    lines.append("")
    lines.append("    http://www.apache.org/licenses/LICENSE-2.0")
    lines.append("")
    lines.append("Unless required by applicable law or agreed to in writing, software")
    lines.append("distributed under the License is distributed on an \"AS IS\" BASIS,")
    lines.append("WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.")
    lines.append("See the License for the specific language governing permissions and")
    lines.append("limitations under the License.")
    lines.append("```")
    lines.append("")

    lines.append("### 9.3 ISC License")
    lines.append("```")
    lines.append("Permission to use, copy, modify, and/or distribute this software for any")
    lines.append("purpose with or without fee is hereby granted, provided that the above")
    lines.append("copyright notice and this permission notice appear in all copies.")
    lines.append("")
    lines.append("THE SOFTWARE IS PROVIDED \"AS IS\" AND THE AUTHOR DISCLAIMS ALL WARRANTIES")
    lines.append("WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF")
    lines.append("MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR")
    lines.append("ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES")
    lines.append("WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN")
    lines.append("ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF")
    lines.append("OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.")
    lines.append("```")
    lines.append("")

    lines.append("### 9.4 SIL Open Font License 1.1")
    lines.append("Full terms available at: https://openfontlicense.org")
    lines.append("```")
    lines.append("This Font Software is licensed under the SIL Open Font License, Version 1.1.")
    lines.append("The fonts, including any derivative works, can be bundled, embedded,")
    lines.append("redistributed and/or sold with any software provided that any reserved")
    lines.append("names are not used by derivative works.")
    lines.append("```")
    lines.append("")

    lines.append("### 9.5 Mozilla Public License 2.0 (MPL-2.0)")
    lines.append("Full terms available at: https://www.mozilla.org/en-US/MPL/2.0/")
    lines.append("```")
    lines.append("This Source Code Form is subject to the terms of the Mozilla Public")
    lines.append("License, v. 2.0. If a copy of the MPL was not distributed with this")
    lines.append("file, You can obtain one at https://mozilla.org/MPL/2.0/.")
    lines.append("```")
    lines.append("")

    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description="Generate THIRD_PARTY_LICENSES.md for J2V.")
    parser.add_argument("--output", "-o", help="Output file path (default: <repo_root>/THIRD_PARTY_LICENSES.md)")
    parser.add_argument("--check", action="store_true", help="Check whether the existing output matches generated output without writing.")
    args = parser.parse_args()

    repo_root = get_repo_root()
    output_path = Path(args.output) if args.output else repo_root / "THIRD_PARTY_LICENSES.md"

    print("--> Resolving workspace Cargo metadata...")
    metadata = get_cargo_metadata(repo_root)

    print("--> Generating Markdown documentation...")
    content = generate_markdown(metadata)

    if args.check:
        if not output_path.exists():
            print(f"Error: {output_path} does not exist. Run without --check to generate it.", file=sys.stderr)
            sys.exit(1)
        existing = output_path.read_text(encoding="utf-8")
        if existing.strip() != content.strip():
            print(f"Error: {output_path} is out of date. Re-run generator.", file=sys.stderr)
            sys.exit(1)
        print(f"Success: {output_path} is up to date.")
        sys.exit(0)

    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_text(content, encoding="utf-8")
    print(f"Successfully wrote third-party notices to: {output_path}")


if __name__ == "__main__":
    main()
