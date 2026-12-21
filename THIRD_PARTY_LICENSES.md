# Third-Party Licenses

WallShift is built with the open-source components listed below. Versions are the ones resolved in `src-tauri/Cargo.lock` and `package-lock.json` at release 0.1.0.

## Rust crates

| Crate | Version | License |
|---|---|---|
| tauri | 2.11.3 | MIT OR Apache-2.0 |
| tauri-build | 2.6.3 | MIT OR Apache-2.0 |
| tauri-plugin-autostart | 2.5.1 | MIT OR Apache-2.0 |
| tauri-plugin-dialog | 2.7.1 | MIT OR Apache-2.0 |
| tauri-plugin-opener | 2.5.5 | MIT OR Apache-2.0 |
| serde | 1.0.228 | MIT OR Apache-2.0 |
| serde_json | 1.0.150 | MIT OR Apache-2.0 |
| rand | 0.8.6 | MIT OR Apache-2.0 |
| chrono | 0.4.45 | MIT OR Apache-2.0 |
| resvg (and usvg, tiny-skia) | 0.45.1 | MPL-2.0 |
| rusqlite | 0.32.1 | MIT |
| libsqlite3-sys (bundled SQLite) | 0.30.1 | MIT (SQLite: Public Domain) |
| walkdir | 2.5.0 | MIT OR Unlicense |
| image | 0.25.10 | MIT OR Apache-2.0 |
| winreg | 0.52.0 | MIT |
| arboard | 3.7.0 | MIT OR Apache-2.0 |
| windows | 0.58.0 | MIT OR Apache-2.0 |

Transitive Rust dependencies are listed in `src-tauri/Cargo.lock`; each crate's license text is in its crate source under `~/.cargo/registry/src/`.

Note on resvg: resvg, usvg and tiny-skia are licensed under MPL-2.0. WallShift uses them as unmodified libraries. The source of these crates is available from crates.io.

## npm packages

| Package | Version | License |
|---|---|---|
| vue | 3.5.39 | MIT |
| vite | 5.4.21 | MIT |
| @vitejs/plugin-vue | 5.2.4 | MIT |
| tailwindcss | 3.4.19 | MIT |
| postcss | 8.5.16 | MIT |
| autoprefixer | 10.5.2 | MIT |
| lucide-vue-next | 0.300.0 | ISC |
| typescript | 5.9.3 | Apache-2.0 |
| vue-tsc | 2.2.12 | MIT |
| @tauri-apps/api | 2.11.1 | Apache-2.0 OR MIT |
| @tauri-apps/cli | 2.11.4 | Apache-2.0 OR MIT |
| @tauri-apps/plugin-autostart | 2.5.1 | MIT OR Apache-2.0 |

Transitive npm dependencies are listed in `package-lock.json`; their license files are in `node_modules/<package>/`.

## Upstream attribution

WallShift 0.1.0 is derived from ShufflePaper 0.4.0, MIT licensed per its README (the upstream tree had no `LICENSE` file). The MIT license text with the upstream copyright notice is in [LICENSE](LICENSE); the reuse record is in [ATTRIBUTION.md](ATTRIBUTION.md).
