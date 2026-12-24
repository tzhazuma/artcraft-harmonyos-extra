# ArtCraft Extra — native OpenHarmony `.hap` ports (PDFCraft, FigCraft, DeckCraft, MailCraft)

Native OpenHarmony / HarmonyOS (arm64-v8a) packages for the four remaining ArtCraft suite apps.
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

## Building and releasing

Workflow: `.github/workflows/build-hap.yml` (per-app matrix, `fail-fast: false`).

```
gh workflow run build-hap.yml -R tzhazuma/artcraft-harmonyos-extra --ref main -f app_filter=all -f publish=true
# rebuild a subset:
gh workflow run build-hap.yml -R tzhazuma/artcraft-harmonyos-extra --ref main -f app_filter=pdfcraft,figcraft -f publish=true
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
  (`ctx.filesDir`); no network access, no system file picker, no broad storage permissions.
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
