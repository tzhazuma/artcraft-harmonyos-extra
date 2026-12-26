# ArtCraft Extra — native OpenHarmony `.hap` ports (PDFCraft, FigCraft, DeckCraft, MailCraft + Craft Anything, StencilCraft, LoopCraft, BoxCraft)

Native OpenHarmony / HarmonyOS (arm64-v8a) packages for the batch-3b ArtCraft suite apps (below), plus a second batch of four more apps — Craft Anything, StencilCraft, LoopCraft and BoxCraft — documented in the **Extra batch** section.
Each app cross-compiles pure-Rust upstream core crates to `aarch64-unknown-linux-ohos`, links them
into an ArkUI (ArkTS) workbench through a small C ABI -> NAPI bridge (`lib<app>.so`), and is built,
signed and published by GitHub Actions.

## Releases (all verified by downloading back)

| App | Release tag | Asset | Size (bytes) | SHA-256 | `verify-app` | Bridge symbols |
|---|---|---|---|---|---|---|
| [PDFCraft Core 0.23.2](https://github.com/tzhazuma/artcraft-harmonyos-extra/releases/tag/pdfcraft-v0.23.2-ohos) | `pdfcraft-v0.23.2-ohos` | `pdfcraft-0.23.2-openharmony-arm64.hap` | 5,132,126 | `dbed03432bbbff85…` | True | 10 |
| [FigCraft Core 0.21.0](https://github.com/tzhazuma/artcraft-harmonyos-extra/releases/tag/figcraft-v0.21.0-ohos) | `figcraft-v0.21.0-ohos` | `figcraft-0.21.0-openharmony-arm64.hap` | 7,733,951 | `7a19c7d49b8b4ff8…` | True | 15 |
| [DeckCraft Core 0.20.0](https://github.com/tzhazuma/artcraft-harmonyos-extra/releases/tag/deckcraft-v0.20.0-ohos) | `deckcraft-v0.20.0-ohos` | `deckcraft-0.20.0-openharmony-arm64.hap` | 7,865,654 | `3bd37a51bd82f6ce…` | True | 14 |
| [MailCraft Core 0.19.0](https://github.com/tzhazuma/artcraft-harmonyos-extra/releases/tag/mailcraft-v0.19.0-ohos) | `mailcraft-v0.19.0-ohos` | `mailcraft-0.19.0-openharmony-arm64.hap` | 5,754,630 | `12fa1f8bc3d8ba5b…` | True | 8 |

Full SHA-256 values:

- `pdfcraft-0.23.2-openharmony-arm64.hap`: `dbed03432bbbff8553a3d1dc32aeb1a9f2230f3aa46b02aad2ed864c6b1ceaea` (matches `SHA256SUMS.txt` and GitHub API `digest`)
- `figcraft-0.21.0-openharmony-arm64.hap`: `7a19c7d49b8b4ff89b408d3cc9f5fd174e205b8b82337e18043b522b25f6bbf1` (matches `SHA256SUMS.txt` and GitHub API `digest`)
- `deckcraft-0.20.0-openharmony-arm64.hap`: `3bd37a51bd82f6cea2a9bcd07f808babc92cc9afceb20b79709731a469490f64` (matches `SHA256SUMS.txt` and GitHub API `digest`)
- `mailcraft-0.19.0-openharmony-arm64.hap`: `12fa1f8bc3d8ba5bacbf41c6e0ffc780c9d953153f25740a5e50bdee520afd94` (matches `SHA256SUMS.txt` and GitHub API `digest`)

## Upstream crates included

| App | Upstream repo @ tag | Commit | Crates vendored into the bridge |
|---|---|---|---|
| pdfcraft | [`storytold/pdfcraft`](https://github.com/storytold/pdfcraft/tree/v0.23.2) | `v0.23.2` | `1955e5635f37405e001a086eb00f06762d3296a7` | pdfcraft-cos, pdfcraft-model, craft-pdf (craft-libs@9888a585) |
| figcraft | [`storytold/figcraft`](https://github.com/storytold/figcraft/tree/v0.21.0) | `v0.21.0` | `8484515ecdaaeb1da86e4a452cad52b4d9bd5857` | figcraft-doc, figcraft-layout, figcraft-geom, figcraft-color |
| deckcraft | [`storytold/deckcraft`](https://github.com/storytold/deckcraft/tree/v0.20.0) | `v0.20.0` | `99f845c691382f9d6e38d224cd19b617ac49096d` | deckcraft-model, deckcraft-geom, deckcraft-color, craft-drawingml, craft-xml (craft-libs@8fa4db64) |
| mailcraft | [`UCSLabs/mailcraft`](https://github.com/UCSLabs/mailcraft/tree/v0.19.0) | `v0.19.0` | `04be4d35179ec6f015729dfd952b5d5ad43f08c3` | mailcraft-mime (with mailcraft-time, mailcraft-ber, mailcraft-html, mailcraft-charset, mailcraft-tnef) |

`bundleName` is `org.tzhazuma.artcraft.extra.<app>`; `versionName` matches the upstream numeric
version; `modelVersion` is `5.0.0` (API 12, OpenHarmony 5.0.0). Each release tag is
`<app>-v<version>-ohos` with the `.hap` (`<app>-<version>-openharmony-arm64.hap`) and its
`SHA256SUMS.txt`.

## Architecture

```
ArkTS page (apps/<app>/entry/src/main/ets/pages/Index.ets)
   -> NAPI wrapper (apps/<app>/entry/src/main/cpp/napi_init.cpp)
   -> C ABI (rust/<app>/src/lib.rs, staticlib lib<app>_ohos_bridge.a)
   -> vendored upstream Rust crates (rust/<app>/vendor/*, generated in CI)
```

* Cross target `aarch64-unknown-linux-ohos`, `lto = false`, `opt-level = "s"`, OHOS NDK clang/llvm-ar.
* Bridge staticlib is linked with `libace_napi.z.so`, `libhilog_ndk.z.so`, `dl`, `m` and `libc++_shared.so`.
* Every bridge returns a JSON string across the C ABI; strings are freed with `<prefix>free_string`.
* Host `cargo test --release` runs on the runner before cross-compiling: each bridge has unit tests
  that exercise the real upstream crate functions (author/parse/layout/edit/compose/search/save/load).

## ArkUI workbenches

| App | Features driven through the real upstream core |
|---|---|
| **PDFCraft Core** | Two built-in PDFs authored at runtime with `pdfcraft-cos` (`Document::new_empty` + font objects + content streams + `write_full`) and re-parsed with `Document::open`; page strip with boxes/rotation/text-chars; Canvas page preview drawn from content-stream text runs and rect/line ops mapped through `Page::view_matrix`; extracted text per page; `/Outlines` bookmark tree with jump-to-page; `/Resources /Font` listing; object/trailer statistics via `reachable_objects`; cross-page search with page + line hits; create a new PDF from title/author/body; append a page (update `/Pages` Kids & Count + `write_full`); save/load `.pdf` in `filesDir`. |
| **FigCraft Core** | Interactive layer list + Canvas artboard drawn from real `figcraft-doc` nodes (fills, opacity, corners, text, ellipse/frame/line kinds, world transforms); tap-to-select; geometry (x/y/w/h) and style (opacity, corner radius, RGB fill) setters; text-content editing; auto-layout toggle (None/Horizontal/Vertical/Grid) with gap & padding running `figcraft-layout::layout_page`; child sizing Fixed/Hug/Fill reflow; add Rect/Ellipse/Text/Frame/Star layers via `Document::create`; delete; JSON export (serde) and save/load in `filesDir`. |
| **DeckCraft Core** | Slide thumbnail strip + current-slide Canvas rendered from resolved `deckcraft-model` shapes (`resolve::xfrm/fill/run/text_color`); add (title/content/section/two layouts via `defaults::new_slide`), duplicate (fresh SlideId + shape ids), delete, reorder slides; add Rect/RoundRect/Ellipse/Text shapes; tap-to-select + shape list; text replace via `edit::replace_text`; text size/bold/italic/underline/colour via `edit::format_all`; theme palette switch (Default/Aurora/Sunrise/Mono) on `Master.theme.colors` shown as 12 scheme swatches; save/load presentation JSON in `filesDir`. |
| **MailCraft Core** | Mailbox preloaded with 6 RFC 822 messages produced by `mailcraft-mime::write` and round-tripped through `parse`; message list with unread/flag/importance/attachment badges; tap-to-open detail parsed by upstream parser (headers, body text/HTML, hidden preheader, attachment list); decode attachments to `filesDir` and report size; search across all/from/subject/body/attachment/unread scopes (per-message `mailcraft-mime` parse + field match); compose form (To/Cc/Subject/Body/Attachment name) building `Message` -> `write()` `.eml`, shown inline and saved to `filesDir`, added to the list; raw MIME viewer and parsed-header viewer. |

## Extra batch — Craft Anything, StencilCraft, LoopCraft, BoxCraft (pinned commits)

Second batch in the same repository, built by the same `.github/workflows/build-hap.yml` workflow:
`app_filter=all4` selects these four apps, `app_filter=all` still selects the four batch-3b apps
above and `app_filter=<comma-separated ids>` can mix both. Every upstream tree is fetched by **exact
pinned commit SHA** (`codeload.github.com/<owner>/<repo>/tar.gz/<sha>`; `ci_vendor.py` asserts the
pinned sha equals the configured `commit` and that the extracted top directory is
`<repo>-<sha>`), so the four are built from the same commits as the Android builds.

### Releases (all verified by downloading back)

| App | Release tag | Asset | Size (bytes) | SHA-256 | `verify-app` | Bridge symbols |
|---|---|---|---|---|---|---|
| [Craft Anything Core 0.7.0](https://github.com/tzhazuma/artcraft-harmonyos-extra/releases/tag/craftanything-v0.7.0-ohos) | `craftanything-v0.7.0-ohos` | `craftanything-0.7.0-openharmony-arm64.hap` | 19,005,376 | `dfdb818a1c920b58…` | True | 4 |
| [StencilCraft Core 0.1.1](https://github.com/tzhazuma/artcraft-harmonyos-extra/releases/tag/stencilcraft-v0.1.1-ohos) | `stencilcraft-v0.1.1-ohos` | `stencilcraft-0.1.1-openharmony-arm64.hap` | 11,373,185 | `9e9f0d7a085fe71b…` | True | 4 |
| [LoopCraft Core 0.1.1](https://github.com/tzhazuma/artcraft-harmonyos-extra/releases/tag/loopcraft-v0.1.1-ohos) | `loopcraft-v0.1.1-ohos` | `loopcraft-0.1.1-openharmony-arm64.hap` | 5,162,998 | `8d34287b2cc22c59…` | True | 3 |
| [BoxCraft Core 0.1.0](https://github.com/tzhazuma/artcraft-harmonyos-extra/releases/tag/boxcraft-v0.1.0-ohos) | `boxcraft-v0.1.0-ohos` | `boxcraft-0.1.0-openharmony-arm64.hap` | 3,743,054 | `afe13d78297c9818…` | True | 6 |

Full SHA-256 values:

- `craftanything-0.7.0-openharmony-arm64.hap`: `dfdb818a1c920b58ab8ed97f7738cc9e5694c015c64ff855daf92bcaa5bf71e3` (matches `SHA256SUMS.txt` and GitHub API `digest`)
- `stencilcraft-0.1.1-openharmony-arm64.hap`: `9e9f0d7a085fe71b73c243809eb2b1d1018db3e9aa1b78964a7d0bda15493865` (matches `SHA256SUMS.txt` and GitHub API `digest`)
- `loopcraft-0.1.1-openharmony-arm64.hap`: `8d34287b2cc22c591f1aba12e8013dc0ae6508fcdba0340e263de75ff9bdb68e` (matches `SHA256SUMS.txt` and GitHub API `digest`)
- `boxcraft-0.1.0-openharmony-arm64.hap`: `afe13d78297c9818916e9aa2f9fee8d9dd910dbc74897a94b74d6cc09fef5500` (matches `SHA256SUMS.txt` and GitHub API `digest`)

### Upstream versions, pinned commits and crates included

| App | Upstream repo @ ref | Pinned commit | Version | Crates / modules vendored into the bridge |
|---|---|---|---|---|
| craftanything | [`storytold/craft-anything`](https://github.com/storytold/craft-anything/tree/147ae6fec8af767c5e90dc190794c2610431d52e) @ tag `v0.7.0` | `147ae6fec8af767c5e90dc190794c2610431d52e` | 0.7.0 | `craft-anything-evidence`, `craft-anything-formats` (+ transitive craft-libs@32764922 format crates: craft-wasm, craft-zip, craft-tar, craft-elf, craft-pe, craft-macho, craft-dex, craft-har, craft-jsonc, craft-sourcemap, craft-plist, craft-pkcs7, craft-sqlite, craft-dds, craft-evm, craft-java-class, craft-android-res, craft-pcap, craft-mime) |
| stencilcraft | [`storytold/stencilcraft`](https://github.com/storytold/stencilcraft/tree/11e40181ab2faeaa18e273d09d1e03c352664a2e) @ tag `v0.1.1` | `11e40181ab2faeaa18e273d09d1e03c352664a2e` | 0.1.1 | `stencilcraft-geom`, `stencilcraft-doc`, `stencilcraft-kerf`, `stencilcraft-tiling` (+ craft-libs@875531c: craft-stencilcraft-document, craft-stencilcraft-format, craft-file-formats, craft-atomic, …; vectorcraft@6b3a6b87: vectorcraft-geom, vectorcraft-pathops) |
| loopcraft | [`storytold/loopcraft`](https://github.com/storytold/loopcraft/tree/b8c44d83bc367d878033186893a0a80f5a78a20d) @ `main` (no release tag) | `b8c44d83bc367d878033186893a0a80f5a78a20d` | 0.1.1 (Cargo.toml) | `loopcraft-dsp`, `loopcraft-project`, `loopcraft-audio` (+ craft-mime from craft-libs@5383656) — all three are real cargo workspace crates, vendored normally |
| boxcraft | [`storytold/boxcraft`](https://github.com/storytold/boxcraft/tree/e6a3e069dc78a352d3585b8d2c355f715f72a204) @ `main` (no release tag) | `e6a3e069dc78a352d3585b8d2c355f715f72a204` | 0.1.0 (Cargo.toml) | `boxcraft-model` (pure-Rust crate, no extra workspace) |

LoopCraft and BoxCraft have no release tags upstream, so both are pinned to their `main` commit
SHA (the same commit the Android builds use). No upstream source files are copied into this repo:
all four bridges depend on vendored cargo crates generated on the runner.

### ArkUI workbenches (driving the real upstream Rust code)

| App | Features driven through the real upstream crates |
|---|---|
| **Craft Anything Core** | Built-in in-memory targets: a WebAssembly module authored byte-by-byte in the bridge (`add`, `compute`, imported `env.log`, memory, data segment) and an Electron ASAR bundle built with the upstream `asar::build`, plus deliberately broken variants (WASM header version 2, non-ASAR bytes). Runs `formats::wasm::inspect` / `validate` / `to_wat` / `scan_glue` (exports, functions, sections, validator verdict, 16 KiB WAT listing, JS glue scan) and `asar::parse` / `file_bytes` (entry list + extracted previews); each inspection is wrapped in a `craft_anything_evidence::EvidenceBuilder` record (canonical operation, subject with SHA-256, environment, confidence, authority, limitations, `carries_target_content`, canonical id, `verify()`, `summary_view()`), shown with a proportional Canvas byte map of the parsed sections/files. |
| **StencilCraft Core** | Interactive 2D stencil editor on a millimetre artboard: add/duplicate/remove Rect, Circle, Polygon, Star, Ring (counter) shapes; per-shape x/y/size/height/rotation/sides/inner-ratio/thickness sliders; tap-to-select on Canvas; live redraw of document polylines from `Document::push_shape` + `path_to_polylines`. Kerf compensation through `stencilcraft_kerf::apply_with` (width slider, Miter/Round/Bevel joins, miter limit) drawn in red over the originals; sheet tiling through `stencilcraft_tiling::layout` + `tile_document_with` (sheet size, overlap, Page/Artwork scope, registration marks, past-board warning) drawn as dashed tiles; clicking Export SVG builds an SVG from the upstream flattened kerf contours and writes it to the ability `filesDir`. A Cut operation is attached to the shapes so `tiling` emits sheets exactly as upstream expects. |
| **LoopCraft Core** | 16-step × 4-channel drum sequencer (velocities cycle 0 → 0.85 → 0.45 → 0) on the `loopcraft_project::Project::default()` DrumSynth rack (Kick/Clap/Hat/Snare); tempo, swing and master-pitch sliders, 1/2-bar pattern, three presets. Each change builds a real `Pattern` of `Note`s, runs `loopcraft_audio::render_offline` (`PlayMode::Pattern(0)`, `SampleBank`, 16 kHz) and displays the resulting in-memory buffer: 120-bucket waveform envelope on Canvas, 32-band log spectrum computed with `loopcraft_dsp::Fft`, and peak / RMS / BS.1770 LUFS via `loopcraft_dsp::loudness::integrated` together with `Pattern::step_on` truth. A timer animates the playhead column at 16th-note tempo; Save writes the pattern JSON to `filesDir`. |
| **BoxCraft Core** | Virtual-machine definition planner: name/guest/group/CPU-affinity fields, vCPU, memory (MiB), disk (GiB), sockets/threads, auto snapshots, network delay, idle pause sliders; upstream choices for Network, Architecture, Firmware, Display adapter, Secure Boot and Disk controller; toggles for TPM, Balloon, Overcommit, Sound, Microphone, Watchdog, RNG, Autostart and host-virtualization. Every edit calls `Definition::validate`, `check_firmware` and reports model-derived facts (`legacy_pc`, `agent_channel`, `agent_by_default`, `balloon_floor_mib`, `data_disk_limit`, `parse_cpu_affinity`/`format_cpu_affinity`, `Processor::exposes_virtualization`, `utc_label`). Snapshot panel runs `SnapshotHardware::from_definition` and `apply_to` to capture and restore guest hardware; library panel maintains a real `boxcraft_model::Library` and shows `has_name`/`free_name` plus `Library::validate` results (duplicate rejection, machine ids, timestamps). |

### Extra batch limits and notes

* **Not installed or run on a physical HarmonyOS / OpenHarmony device or emulator** (same as batch 3b).
* **Signed with the public OpenHarmony debug profile** in `signing/`; offline `verify-app` passed in CI
  and again locally on the downloaded assets.
* **Upstream desktop ui/egui frontends are not included** in any of the four.
* **BoxCraft**: only the pure-Rust `boxcraft-model` planner is ported. No hypervisor/QEMU/guest execution, no
  disk images, no host backends (`boxcraft-host`, `boxcraft-engine`, `boxcraft-remote`, `boxcraft-io` with HTTP
  downloads) and no MCP server; the bridge adds a small JSON form adapter over `Definition` because upstream's
  `Definition` has no container-level `serde(default)`.
* **LoopCraft**: no audio device output is opened (the cpal desktop path is excluded). Rendering is the real
  upstream offline renderer into an in-memory buffer; the playhead is an ArkUI timer, so the pattern is seen
  and analysed but not heard. Audio files, MIDI ports, plugins, song/playlist arrangement, the egui editor and
  the MCP/automation crates are not part of this port.
* **Craft Anything**: targets are the bridge-authored in-memory samples only (no disk/network targets, no AI
  planning/rebuild agent, no disassembler crate, no oxc-based JS/AST analysis). WAT listings are capped at
  16 KiB by upstream `to_wat`; the ASAR sample is built with upstream `asar::build`.
* **StencilCraft**: SVG export is assembled in the bridge from the upstream flattened kerf-compensated
  polylines (no upstream SVG writer is linked); raster tracing/import, text shaping, laser/G-code output and
  the egui editor are not included. Tiling sheets are emitted for the bridge-added Cut operation (upstream
  `tile_document_with` only outputs shapes referenced by output operations).
* `scripts/vendor_crates.py` now gives each extra workspace its own vendor directory prefix
  (`craft-` for craft-libs, `<repo>-` otherwise) so craft-libs' `craft-geom`/`craft-pathops` and
  VectorCraft's `vectorcraft-geom`/`vectorcraft-pathops` cannot collide in `vendor/`.

## Building and releasing

Workflow: `.github/workflows/build-hap.yml` (per-app matrix, `fail-fast: false`).

```
gh workflow run build-hap.yml -R tzhazuma/artcraft-harmonyos-extra --ref main -f app_filter=all -f publish=true
# rebuild a subset:
gh workflow run build-hap.yml -R tzhazuma/artcraft-harmonyos-extra --ref main -f app_filter=pdfcraft,figcraft -f publish=true
# extra batch (craftanything, stencilcraft, loopcraft, boxcraft):
gh workflow run build-hap.yml -R tzhazuma/artcraft-harmonyos-extra --ref main -f app_filter=all4 -f publish=true
```

Per app job (runner-side, no local upstream downloads):

1. `scripts/ci_vendor.py --app <app>` fetches the upstream source tarball from codeload into
   `$RUNNER_TEMP`, checks out any `craft-libs` git workspace at its pinned rev, normalizes
   crates.io-style dependency sub-tables, and runs `scripts/vendor_crates.py` to copy the selected
   crates plus their path-dependency closure into `rust/<app>/vendor/` with rewritten `Cargo.toml`s.
2. `cargo test --release` (host x86_64) proves the bridge against upstream code.
3. `cargo build --release --target aarch64-unknown-linux-ohos` builds the bridge staticlib.
4. `hvigorw assembleHap` builds the ArkUI app and NAPI native library.
5. `scripts/ohos_sign.py` signs with the public OpenHarmony debug materials in `signing/`; CI checks
   `verify-app`, ELF64 AArch64 and exported bridge symbols, writes `SHA256SUMS.txt` and publishes the
   per-app Release.

CI runs: pdfcraft {RUNS['pdfcraft']} · figcraft {RUNS['figcraft']} · deckcraft {RUNS['deckcraft']} · mailcraft {RUNS['mailcraft']}

## Limits and notes

* **Not installed or run on a physical HarmonyOS / OpenHarmony device or emulator.** Validation is
  build-time and host-side: upstream crate unit tests on the runner, `verify-app`, ELF header and
  exported symbol inspection of the packaged `lib<app>.so`.
* **Signing uses the public OpenHarmony debug materials** (`signing/OpenHarmony.p12`,
  `UnsgnedReleasedProfileTemplate.json`, `rootCA.cer`, `subCA.cer`) — suitable for sideload/testing,
  not for store distribution.
* **Upstream desktop UIs are not included.** Each `.hap` ships an ArkUI workbench that drives the
  upstream pure-Rust core crates; the upstream egui/desktop frontends are not compiled.
* **Data I/O scope:** all save/load and attachment writes go to the ability's `filesDir`
  (`ctx.filesDir`); no system file picker, no broad storage permissions. The older batch-3b and Extra
  apps make no network access; the upgrade-batch **Craft Anything AI** app declares
  `ohos.permission.INTERNET` and makes user-initiated HTTPS calls to the API endpoint configured by the
  user (no other app in this repository requests network permission).
* **PDFCraft text decoding:** text extraction/preview uses a single-byte (WinAnsi/Latin-1) content
  stream interpreter, so CID/Type0 fonts with custom `ToUnicode` maps are not decoded; the authoring
  path writes ASCII/Latin-1 text with standard Type1 Helvetica fonts.
* **FigCraft text metrics:** auto layout runs with `figcraft-layout::NoMeasure`, so text nodes are
  sized by their declared box (no font shaping); geometry, sizing modes, gap/padding and constraints
  reflow are real upstream behaviour.
* **DeckCraft rendering:** the Canvas preview draws shape fills, preset geometry (rect/ellipse/line)
  and resolved text runs/colours from the model; gradient/picture/effect fills and rotations are
  modelled but drawn as flat colour in the preview.
* **MailCraft:** composing/sending is local only (writes `.eml` bytes); no SMTP/IMAP/JMAP networking.
  Inline base64 attachment bytes from the compose form are not wired (name + generated text payload
  only); parsed attachments are fully decoded and saved.
* Upstream commits/tags are pinned in `apps.json`; `Cargo.lock` files are generated per CI run.

## Upgrade batch — Craft Anything AI (online AI pipeline) & LoopCraft Audio (OHAudio speaker output)

Two additional OpenHarmony upgrade releases built from the same pinned upstream commits as the
Android upgrades. Existing releases (`craftanything-v0.7.0-ohos`, `loopcraft-v0.1.1-ohos`) are
untouched; each upgrade ships under its own release tag and separate app bundle so old and new
install side by side.

### New releases (both verified by downloading back)

| App | Release tag | Asset | Size (bytes) | SHA-256 | `verify-app` | Bridge symbols |
|---|---|---|---|---|---|---|
| [Craft Anything AI 0.7.0](https://github.com/tzhazuma/artcraft-harmonyos-extra/releases/tag/craftanything-v0.7.0-ohos-ai) | `craftanything-v0.7.0-ohos-ai` | `craftanything-0.7.0-ai-openharmony-arm64.hap` | 74,013,579 | `638212f22727abaa…` | True | 10 (`caai_*`) |
| [LoopCraft Audio 0.1.1](https://github.com/tzhazuma/artcraft-harmonyos-extra/releases/tag/loopcraft-v0.1.1-ohos-audio) | `loopcraft-v0.1.1-ohos-audio` | `loopcraft-0.1.1-audio-openharmony-arm64.hap` | 5,268,983 | `7bd940b6ad76ba46…` | True | 4 (`loop_*`) + `RegisterLoopcraftAudioModule` |

Full SHA-256 values (each matches `SHA256SUMS.txt` and the GitHub API asset `digest`):

- `craftanything-0.7.0-ai-openharmony-arm64.hap`: `638212f22727abaa3f9aa62e1a26d2687d3986c9e6be61c3839a8baf6bfe4628` (`SHA256SUMS.txt`: `f73ca4c32dfc5d885dd6cfa7ac31538e0bc2d2fc26a378782e2d339c529c5d4a`)
- `loopcraft-0.1.1-audio-openharmony-arm64.hap`: `7bd940b6ad76ba461716dbca408af01a10c604803eb23e9279833192271973e3` (`SHA256SUMS.txt`: `c9b599fdb3aadd53f260f37a433879fcdbd6893dd30e2f70c2d71d748db57c3b`)

### Craft Anything AI 0.7.0 (`craftanything-ai` filter, bundle `org.tzhazuma.artcraft.extra.craftanythingai`)

- **Upstream pinned commit:** `storytold/craft-anything` v0.7.0 `147ae6fec8af767c5e90dc190794c2610431d52e`
  (same commit as the Android upgrade). `apps.json` entry `craftanything-ai` sets `project: craftanything_ai`,
  `bridge: craftanything_ai`, `release_tag: craftanything-v0.7.0-ohos-ai`, `asset` and
  `vendor_patch: ohos-ai`; `ci_vendor.py` still fetches the exact-SHA tarball from codeload and asserts the SHA.
- **Vendored closure:** `crates/ai` (`craft-anything-ai`) plus its path-dependency closure
  (`craft-anything-engine`, `-engines`, `-platform`, `-disasm`, `-js`, `-analysis`, `-evidence`, `-formats`)
  and the `craft-libs` crates at pinned rev `32764922248316a8888aa68721cda80c368d505b` (40 crates vendored;
  `vendor_crates.py` resolves workspace inheritance, features and extra workspace git deps).
- **Real online AI pipeline (upstream code):**
  - `craft-anything-ai::config` — `AiConfig` / `BackendEntry` / `BackendConfig` saved as `[[ai.backends]]`
    in `filesDir/config.toml` through `AiHub::save_config`.
  - `craft-anything-ai::keys` — `KeyStore::file_only(filesDir/ai-keys.toml)` (owner-only 0600 fallback file).
    Because the OHOS Rust target reports `target_os = "linux"`, upstream would activate the Linux D-Bus
    keyring crate; `ci_vendor.py` (`ohos-ai` patch) removes the `keyring` target dependency from the vendored
    `ai/Cargo.toml` and compiles upstream's keychain module out on Linux/OHOS, giving the same file + env
    fallback as Android.
  - `craft-anything-ai::http` / `openai` / `anthropic` — real HTTPS via `ureq 3.6` with `rustls 0.23`
    (`ring` crypto provider) and embedded `webpki-roots` (no system CA store needed), JSON POST with streamed
    SSE responses; backend kinds `openai`, `openai_compatible`, `openrouter`, `gemini`, `anthropic`.
  - `craft-anything-ai::AiHub` + `agent::ApiConversation` — blocking `test_backend`, `list_models` and
    `check_reachability` helpers (run on a worker thread) and the upstream multi-turn agent loop (its own
    background worker thread; `send` returns immediately and `poll` drains `AgentEvent`s).
- **Bridge & NAPI (`rust/craftanything_ai` → `libcraftanything_ai.so`):** exported C ABI
  `caai_version`, `caai_config_save`, `caai_test_backend`, `caai_list_models`, `caai_check_reachability`,
  `caai_prompt_start`, `caai_prompt_poll`, `caai_prompt_stop`, `caai_reset`, `caai_free_string`. The C++
  NAPI layer spawns `std::thread` workers for the blocking helpers and combines the job result with the
  chat state polled from Rust; ArkTS polls every 350 ms.
- **ArkUI workbench (`apps/craftanything_ai`):** backend name/kind/base URL/model/API-key form (default
  `https://api.deepseek.com/v1`, `deepseek-chat`), save config, test connection (shows real `TestReport`
  reply/model/latency), fetch model list (tap to fill model), reachability check, multi-line prompt, send /
  stop / clear, conversation history, loading state, streamed partial reply, tool/consent event summaries,
  token/cost turn summary and full error + remediation text. `entry/src/main/module.json5` declares
  `requestPermissions: [{ name: ohos.permission.INTERNET }]`, verified inside the signed `.hap`'s
  `module.json`.
- **Tests on runner:** `cargo test --release` in `rust/craftanything_ai` — 5 host tests pass: pinned version,
  kind mapping, config save/read-back through upstream `AiConfig`/`AiHub` + 0600 key file + `KeyStore::resolve`
  + upsert replacement, Anthropic backend save, and invalid request / unknown backend / empty reachability
  error contracts (no live network call in host tests).

### LoopCraft Audio 0.1.1 (`loopcraft-audio` filter, bundle `org.tzhazuma.artcraft.extra.loopcraftaudio`)

- **Upstream pinned commit:** `storytold/loopcraft` `b8c44d83bc367d878033186893a0a80f5a78a20d` (same as
  Android; upstream has no release tag), crates `dsp`, `project`, `audio` + `craft-mime` at
  `craft-libs@5383656fad25a938a7f17f2b59fde1c1a972515b`. `apps.json` entry `loopcraft-audio` sets
  `project: loopcraft_audio`, `bridge: loopcraft`, `release_tag: loopcraft-v0.1.1-ohos-audio`, `asset`,
  `needed_libs: ["libohaudio.so"]`.
- **Rust bridge (`rust/loopcraft`, shared with old LoopCraft):** added `loop_render_pcm` — builds the upstream
  `Project`/`Pattern`, runs `loopcraft_audio::render_offline` at 44,100 Hz, and writes interleaved stereo
  16-bit little-endian PCM to `filesDir/loop_pcm.s16` (seamless bar loop), returning frames/bytes/peak/RMS.
- **OHAudio NDK player (`apps/loopcraft_audio/.../ohaudio_player.cpp`):** `OH_AudioStreamBuilder_Create`
  → `SetSamplingRate(44100)` / `SetChannelCount(2)` / `SetSampleFormat(AUDIOSTREAM_SAMPLE_S16LE)` /
  `SetEncodingType(AUDIOSTREAM_ENCODING_TYPE_RAW)` / `SetLatencyMode(NORMAL)` /
  `SetRendererInfo(AUDIOSTREAM_USAGE_MUSIC)` / `SetRendererCallback` → `GenerateRenderer` →
  `OH_AudioRenderer_Start`; the write-data callback fills the renderer buffer from the PCM block and loops it;
  stream/interrupt/error callbacks are installed; `Stop` calls `OH_AudioRenderer_Stop`/`Flush`/`Release`.
  `Status` returns `OH_AudioRenderer_GetFramesWritten` device frames, callback-filled frames, loops, sample
  rate, state and error. NAPI exposes `audioStart(path, sampleRate)`, `audioStop()`, `audioStatus()` alongside
  `version`, `render`, `renderPcm`. `libloopcraft_audio.so` links `libohaudio.so` (`DT_NEEDED` checked in CI
  and locally; `OH_Audio*` imports resolved by the system library).
- **ArkUI workbench (`apps/loopcraft_audio`):** existing 4×16 grid, presets, tempo/swing/pitch/bars sliders,
  waveform envelope and FFT spectrum canvases, save `loop.json`, plus a speaker panel: **Play → Speaker**
  renders 44.1 kHz PCM, starts the OHAudio renderer, animates the playhead and polls status showing
  `扬声器输出状态: 播放中 (已播放 N 帧)` with device/callback frame counters, loops and errors; parameter or
  grid edits while playing re-render and restart the speaker stream; **Stop** stops and releases the renderer.
- **Tests on runner:** 6 host tests pass — original 4 plus PCM render test (44.1 kHz stereo, file size =
  frames×4, non-silent samples, peak > 0.005) and missing/invalid `pcm_path` error test.

### Upgrade limits and notes

* **Not installed or run on a physical HarmonyOS / OpenHarmony device or emulator.** In particular the live
  online API round-trip (needs a user-supplied key and Internet) and audible OHAudio speaker output were not
  exercised on a device. Verification is: host unit tests on the runner (config/key round-trip, error
  contracts, PCM file generation), CI and local `verify-app` signature checks on the downloaded `.hap`,
  ELF64 AArch64 header, exported bridge symbols, `DT_NEEDED libohaudio.so`, and the packed
  `ohos.permission.INTERNET` in `module.json`.
* Both upgrades use the same public OpenHarmony debug signing materials as the other apps.
* **Craft Anything AI:** the user must supply their own API key and network; no key, proxy or server is
  bundled. The key is stored in the app-private `filesDir/ai-keys.toml` (0600); no OS keychain on OHOS.
  Tools needing interactive consent are auto-refused by app policy (recorded in the tool event list).
  Upstream agent-CLI backends (claude-code/codex/...) and desktop egui UI are not part of this app; the
  vendored full upstream engine/oxc/rustls closure makes the `.hap` ~74 MB.
* **LoopCraft Audio:** OHAudio renderer output only (the cpal/desktop path, audio files, MIDI ports, plugins
  and egui UI are not compiled); the PCM block is re-rendered whenever tempo/swing/pitch/grid/bars change.
* **Workflow:** existing `all`, `all4` and app ids keep their old paths/tags/assets. Build the upgrades with:
  `gh workflow run build-hap.yml -R tzhazuma/artcraft-harmonyos-extra --ref main -f app_filter=craftanything-ai,loopcraft-audio -f publish=true`.
