# Third-party inventory

This is a source repository inventory for the audited lockfiles. It records upstream declarations, including dev and optional platform packages. The two local Rust packages and the terminal root are excluded. See [LICENSE](LICENSE) for the original EXCHANGE code.

The core crate is standard library only. The gateway uses Axum and Tokio (MIT) and Serde and serde_json (MIT or Apache-2.0). The UI uses React and React DOM (MIT), Three.js on the CRASH page only (MIT), ECharts (Apache-2.0), zrender (BSD-3-Clause), scheduler (MIT) and tslib (0BSD). Build and browser-test tools are included below. Some upstream packages offer alternatives. Preserve compound conditions where multiple notices apply.

Before distributing compiled artifacts, inventory the packages actually included and package their required license texts, attributions and applicable notices. In particular inspect the ECharts LICENSE, NOTICE and licenses/LICENSE-d3 files in terminal/node_modules, plus zrender, Three.js, React, React DOM, scheduler and tslib. Include applicable Rust transitives for the target. This inventory alone is not a binary distribution notice bundle.

## Source release compatibility

The dependency declarations permit a source release of the original project under [MIT](https://opensource.org/license/mit). This repository references third-party packages through manifests and lockfiles. It does not relicense them. The applicable permissive paths include MIT and [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0) alternatives. For example, r-efi permits MIT as an alternative to LGPL. matchit requires both MIT and [BSD-3-Clause](https://opensource.org/license/bsd-3-clause) terms. unicode-ident additionally requires the [Unicode notice](https://www.unicode.org/license.txt). Also retain applicable [ISC](https://opensource.org/license/isc) notices and account for [0BSD](https://opensource.org/license/0bsd) components.

For a compiled distribution, check the precise built targets, preserve required copyright, license and disclaimer text, observe BSD non-endorsement terms and include applicable Apache notices and modification disclosures. The source-only review does not clear a bundled binary release.

## Cargo

Generated from offline locked Cargo metadata. Check each package's upstream license files when preparing a distribution.

| Package | Version | Declared license |
|---|---|---|
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT |
| axum | 0.8.9 | MIT |
| axum-core | 0.5.6 | MIT |
| base64 | 0.22.1 | MIT OR Apache-2.0 |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 |
| bytes | 1.12.2 | MIT |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 |
| data-encoding | 2.11.1 | MIT |
| digest | 0.10.7 | MIT OR Apache-2.0 |
| form_urlencoded | 1.2.3 | MIT OR Apache-2.0 |
| futures-core | 0.3.34 | MIT OR Apache-2.0 |
| futures-sink | 0.3.34 | MIT OR Apache-2.0 |
| futures-task | 0.3.34 | MIT OR Apache-2.0 |
| futures-util | 0.3.34 | MIT OR Apache-2.0 |
| generic-array | 0.14.7 | MIT |
| getrandom | 0.3.4 | MIT OR Apache-2.0 |
| http | 1.6.0 | MIT OR Apache-2.0 |
| http-body | 1.1.0 | MIT |
| http-body-util | 0.1.5 | MIT |
| httparse | 1.10.1 | MIT OR Apache-2.0 |
| httpdate | 1.0.4 | MIT OR Apache-2.0 |
| hyper | 1.13.1 | MIT |
| hyper-util | 0.1.22 | MIT |
| itoa | 1.0.19 | MIT OR Apache-2.0 |
| libc | 0.2.191 | MIT OR Apache-2.0 |
| log | 0.4.35 | MIT OR Apache-2.0 |
| matchit | 0.8.4 | MIT AND BSD-3-Clause |
| memchr | 2.8.4 | Unlicense OR MIT |
| mime | 0.3.18 | MIT OR Apache-2.0 |
| mio | 1.2.6 | MIT |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 |
| pin-project-lite | 0.2.19 | Apache-2.0 OR MIT |
| ppv-lite86 | 0.2.21 | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| rand | 0.9.5 | MIT OR Apache-2.0 |
| rand_chacha | 0.9.0 | MIT OR Apache-2.0 |
| rand_core | 0.9.5 | MIT OR Apache-2.0 |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 |
| serde | 1.0.230 | MIT OR Apache-2.0 |
| serde_core | 1.0.230 | MIT OR Apache-2.0 |
| serde_derive | 1.0.230 | MIT OR Apache-2.0 |
| serde_json | 1.0.157 | MIT OR Apache-2.0 |
| serde_path_to_error | 0.1.20 | MIT OR Apache-2.0 |
| serde_urlencoded | 0.7.1 | MIT/Apache-2.0 |
| sha1 | 0.10.7 | MIT OR Apache-2.0 |
| slab | 0.4.12 | MIT |
| smallvec | 1.16.6 | MIT OR Apache-2.0 |
| socket2 | 0.6.7 | MIT OR Apache-2.0 |
| syn | 2.0.119 | MIT OR Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| sync_wrapper | 1.0.3 | Apache-2.0 |
| thiserror | 2.0.21 | MIT OR Apache-2.0 |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 |
| tokio | 1.54.2 | MIT |
| tokio-macros | 2.7.2 | MIT |
| tokio-tungstenite | 0.29.0 | MIT |
| tower | 0.5.3 | MIT |
| tower-layer | 0.3.3 | MIT |
| tower-service | 0.3.3 | MIT |
| tungstenite | 0.29.0 | MIT OR Apache-2.0 |
| typenum | 1.20.1 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| version_check | 0.9.5 | MIT/Apache-2.0 |
| wasi | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| wasip2 | 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| wit-bindgen | 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| zerocopy | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| zerocopy-derive | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| zmij | 1.0.23 | MIT |

## npm

From the packages section of terminal/package-lock.json. Optional platform variants may be absent from a particular installation.

| Package | Version | Declared license |
|---|---|---|
| @dimforge/rapier3d-compat | 0.21.0 | Apache-2.0 |
| @esbuild/aix-ppc64 | 0.28.2 | MIT |
| @esbuild/android-arm | 0.28.2 | MIT |
| @esbuild/android-arm64 | 0.28.2 | MIT |
| @esbuild/android-x64 | 0.28.2 | MIT |
| @esbuild/darwin-arm64 | 0.28.2 | MIT |
| @esbuild/darwin-x64 | 0.28.2 | MIT |
| @esbuild/freebsd-arm64 | 0.28.2 | MIT |
| @esbuild/freebsd-x64 | 0.28.2 | MIT |
| @esbuild/linux-arm | 0.28.2 | MIT |
| @esbuild/linux-arm64 | 0.28.2 | MIT |
| @esbuild/linux-ia32 | 0.28.2 | MIT |
| @esbuild/linux-loong64 | 0.28.2 | MIT |
| @esbuild/linux-mips64el | 0.28.2 | MIT |
| @esbuild/linux-ppc64 | 0.28.2 | MIT |
| @esbuild/linux-riscv64 | 0.28.2 | MIT |
| @esbuild/linux-s390x | 0.28.2 | MIT |
| @esbuild/linux-x64 | 0.28.2 | MIT |
| @esbuild/netbsd-arm64 | 0.28.2 | MIT |
| @esbuild/netbsd-x64 | 0.28.2 | MIT |
| @esbuild/openbsd-arm64 | 0.28.2 | MIT |
| @esbuild/openbsd-x64 | 0.28.2 | MIT |
| @esbuild/openharmony-arm64 | 0.28.2 | MIT |
| @esbuild/sunos-x64 | 0.28.2 | MIT |
| @esbuild/win32-arm64 | 0.28.2 | MIT |
| @esbuild/win32-ia32 | 0.28.2 | MIT |
| @esbuild/win32-x64 | 0.28.2 | MIT |
| @rollup/rollup-android-arm-eabi | 4.71.1 | MIT |
| @rollup/rollup-android-arm64 | 4.71.1 | MIT |
| @rollup/rollup-android-x64 | 4.71.1 | MIT |
| @rollup/rollup-darwin-arm64 | 4.71.1 | MIT |
| @rollup/rollup-darwin-x64 | 4.71.1 | MIT |
| @rollup/rollup-freebsd-arm64 | 4.71.1 | MIT |
| @rollup/rollup-freebsd-x64 | 4.71.1 | MIT |
| @rollup/rollup-linux-arm-gnueabihf | 4.71.1 | MIT |
| @rollup/rollup-linux-arm-musleabihf | 4.71.1 | MIT |
| @rollup/rollup-linux-arm64-gnu | 4.71.1 | MIT |
| @rollup/rollup-linux-arm64-musl | 4.71.1 | MIT |
| @rollup/rollup-linux-loong64-gnu | 4.71.1 | MIT |
| @rollup/rollup-linux-loong64-musl | 4.71.1 | MIT |
| @rollup/rollup-linux-ppc64-gnu | 4.71.1 | MIT |
| @rollup/rollup-linux-ppc64-musl | 4.71.1 | MIT |
| @rollup/rollup-linux-riscv64-gnu | 4.71.1 | MIT |
| @rollup/rollup-linux-riscv64-musl | 4.71.1 | MIT |
| @rollup/rollup-linux-s390x-gnu | 4.71.1 | MIT |
| @rollup/rollup-linux-x64-gnu | 4.71.1 | MIT |
| @rollup/rollup-linux-x64-musl | 4.71.1 | MIT |
| @rollup/rollup-openbsd-x64 | 4.71.1 | MIT |
| @rollup/rollup-openharmony-arm64 | 4.71.1 | MIT |
| @rollup/rollup-win32-arm64-msvc | 4.71.1 | MIT |
| @rollup/rollup-win32-ia32-msvc | 4.71.1 | MIT |
| @rollup/rollup-win32-x64-gnu | 4.71.1 | MIT |
| @rollup/rollup-win32-x64-msvc | 4.71.1 | MIT |
| @tweenjs/tween.js | 23.1.3 | MIT |
| @types/estree | 1.0.11 | MIT |
| @types/react | 19.3.4 | MIT |
| @types/react-dom | 19.3.0 | MIT |
| @types/stats.js | 0.17.4 | MIT |
| @types/three | 0.188.0 | MIT |
| @types/webxr | 0.5.24 | MIT |
| csstype | 3.2.4 | MIT |
| echarts | 6.1.0 | Apache-2.0 |
| esbuild | 0.28.2 | MIT |
| fdir | 6.5.0 | MIT |
| fflate | 0.8.4 | MIT |
| fsevents | 2.3.3 | MIT |
| meshoptimizer | 1.1.1 | MIT |
| nanoid | 3.3.20 | MIT |
| picocolors | 1.1.1 | ISC |
| picomatch | 4.0.7 | MIT |
| playwright-core | 1.66.1 | Apache-2.0 |
| postcss | 8.5.35 | MIT |
| react | 19.3.1 | MIT |
| react-dom | 19.3.1 | MIT |
| rollup | 4.71.1 | MIT |
| scheduler | 0.28.0 | MIT |
| source-map-js | 1.3.0 | BSD-3-Clause |
| three | 0.188.0 | MIT |
| tinyglobby | 0.2.17 | MIT |
| tslib | 2.3.0 | 0BSD |
| typescript | 5.9.3 | Apache-2.0 |
| vite | 7.3.8 | MIT |
| zrender | 6.1.0 | BSD-3-Clause |
