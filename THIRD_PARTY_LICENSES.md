# Third-party licenses

Lumora PDF is built on the open-source projects below. Every dependency must use a license from the
allow-list in `docs/LUMORA_PDF_PLAN.md` (section 1): MIT, Apache-2.0, BSD-2/3, ISC, Zlib, MPL-2.0,
Unicode, CC0. GPL, LGPL and AGPL are not allowed.

`cargo deny check` (Rust) and `pnpm check-licenses` (JavaScript) enforce the allow-list for every
transitive dependency in CI. This file lists the **direct** dependencies and bundled binaries; update it
whenever you add one. The full license texts of everything that ships are collected before each build
by `scripts/generate-notices.mjs` and shown in **About Lumora PDF → Licenses**.

## Bundled binaries

| Component | Version | License | Source |
|---|---|---|---|
| PDFium (prebuilt, no V8/XFA) | `chromium/7881` (151.0.7881.0) | BSD-3-Clause AND Apache-2.0 | [bblanchon/pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) build of [PDFium](https://pdfium.googlesource.com/pdfium/); build scripts MIT |

PDFium statically includes third-party code under its own permissive licenses: FreeType (FreeType
License), libjpeg-turbo (IJG + BSD-3-Clause + Zlib), OpenJPEG (BSD-2-Clause), libpng (libpng
license), zlib (Zlib), LittleCMS (MIT), libtiff (libtiff license), AGG 2.3 (BSD-style), ICU
(Unicode-3.0), Abseil (Apache-2.0), simdutf (MIT/Apache-2.0), fast_float (MIT/Apache-2.0) and
LLVM libc (Apache-2.0 WITH LLVM-exception). The full notices ship with the app in
`pdfium/licenses/` (copied by `pnpm fetch-pdfium`).

## Rust crates (direct dependencies)

| Crate | Used for | License |
|---|---|---|
| `tauri`, `tauri-build` | App shell | MIT OR Apache-2.0 |
| `serde`, `serde_json` | Serialization | MIT OR Apache-2.0 |
| `pdfium-render` | Rust bindings to PDFium | MIT OR Apache-2.0 |
| `lopdf` (default features off) | Reading and writing PDF objects for annotations and incremental saves | MIT |
| `crossbeam-channel` | Engine worker request lanes | MIT OR Apache-2.0 |
| `thiserror` | Error types | MIT OR Apache-2.0 |
| `tracing`, `tracing-subscriber`, `tracing-appender` | Logging to rotating files | MIT |
| `quick-xml` (default features off) | Reading and writing comments as XFDF | MIT |
| `png` | PNG tile encoding and pictures in documents | MIT OR Apache-2.0 |
| `image` (JPEG only; brings `moxcms`, `pxfm`, `zune-core`, `zune-jpeg`) | Making pictures smaller when compressing | MIT OR Apache-2.0; `moxcms`, `pxfm` BSD-3-Clause OR Apache-2.0; `zune-*` MIT OR Apache-2.0 OR Zlib |
| `subsetter` | Reducing fonts to the characters in use | MIT OR Apache-2.0 |
| `image-webp` | WebP tile encoding | MIT OR Apache-2.0 |
| `lru` | Tile cache | MIT |
| `tauri-specta`, `specta`, `specta-typescript` | Typed IPC and generated TypeScript bindings | MIT |
| `tauri-plugin-dialog` | Native open and save dialogs | MIT OR Apache-2.0 |
| `rusqlite` (feature `bundled`, via `libsqlite3-sys`) | Local database: recent files and saved views | MIT; bundled SQLite source is public domain |
| `tauri-plugin-single-instance` | One window: later launches pass their files to it | MIT OR Apache-2.0 |
| `webview2-com`, `windows` (Windows only; already used by Tauri) | Printer list and printing with settings from Lumora's print window | MIT OR Apache-2.0 |
| `tauri-plugin-opener` | Opening confirmed web and email links in the default app | MIT OR Apache-2.0 |

## JavaScript packages (direct dependencies)

| Package | Used for | License |
|---|---|---|
| `@tauri-apps/api`, `@tauri-apps/cli` | Tauri frontend API and CLI | MIT OR Apache-2.0 |
| `@tauri-apps/plugin-dialog` | Native open and save dialogs | MIT OR Apache-2.0 |
| `react`, `react-dom` | UI | MIT |
| `@radix-ui/react-slot`, `@radix-ui/react-tooltip`, `@radix-ui/react-toggle-group`, `@radix-ui/react-dropdown-menu`, `@radix-ui/react-alert-dialog`, `@radix-ui/react-dialog` | Accessible UI primitives | MIT |
| `lucide-react` | Icons | ISC |
| `zustand` | UI state | MIT |
| `i18next`, `react-i18next` | UI strings (i18n layer) | MIT |
| `@fontsource/newsreader` | Newsreader font files (bundled, brand moments only) | OFL-1.1 (approved for fonts) |
| `vite`, `@vitejs/plugin-react` | Build tool | MIT |
| `typescript` | Type checking | Apache-2.0 |
| `@types/react`, `@types/react-dom`, `@types/node` | Type definitions | MIT |

## Development tools (not shipped)

| Package / tool | Used for | License |
|---|---|---|
| `tailwindcss`, `@tailwindcss/vite` | CSS utilities (build time) | MIT |
| `eslint`, `@eslint/js`, `typescript-eslint`, `globals` | Linting | MIT |
| `eslint-plugin-react-hooks`, `eslint-plugin-react-refresh` | React lint rules | MIT |
| `prettier` | Formatting | MIT |
| `@playwright/test` | End-to-end tests (`tests/e2e`) | Apache-2.0 |
| `vitest`, `jsdom` | Unit tests | MIT |
| `@testing-library/react`, `@testing-library/dom` | Component tests | MIT |
| `cargo-deny` | License and advisory checks | MIT OR Apache-2.0 |
