# Crate review

Checked on 2026-12-15 with `scripts/crate-review.ps1` against crates.io. Version is the newest
stable release on that day. It is not a pin: `Cargo.lock` pins each crate when a phase first
adds it.

Flags: no release in 12 months, no stable release, copyleft licence. `cargo-deny` (`deny.toml`,
run in CI) enforces licences across all transitive dependencies; this review covers only the
crates we choose directly.
| Crate | Version | Released | Licence | Downloads (90 days) | Flags | Verdict |
| --- | --- | --- | --- | ---: | --- | --- |
| `gpui` | 0.3.0 | 2026-12-09 | Apache-2.0 | 491424 |  | keep |
| `gpui_platform` | 0.3.0 | 2026-12-09 | Apache-2.0 | 41513 |  | keep |
| `gpui-component` | 1.0.0 | 2026-12-14 | Apache-2.0 | 1142959 |  | keep |
| `windows` | 0.101.0 | 2026-11-30 | MIT OR Apache-2.0 | 138081346 |  | keep |
| `windows-sys` | 0.101.0 | 2026-11-30 | MIT OR Apache-2.0 | 600907112 |  | keep |
| `wry` | 0.58.2 | 2026-11-26 | Apache-2.0 OR MIT | 25287207 |  | keep |
| `pulldown-cmark` | 0.13.6 | 2026-10-30 | MIT | 91181799 |  | keep |
| `image` | 0.25.10 | 2026-03-10 | MIT OR Apache-2.0 | 105597385 |  | keep |
| `mimalloc` | 0.1.52 | 2026-05-22 | MIT | 38131016 |  | keep |
| `tokio` | 1.54.2 | 2026-12-11 | MIT | 376156526 |  | keep |
| `flume` | 0.12.0 | 2025-12-08 | Apache-2.0/MIT | 101700506 | no release in 12 months | keep |
| `async-channel` | 2.5.0 | 2025-07-06 | Apache-2.0 OR MIT | 103977656 | no release in 12 months | keep |
| `anyhow` | 1.0.105 | 2026-11-23 | MIT OR Apache-2.0 | 357213096 |  | keep |
| `thiserror` | 2.0.21 | 2026-09-23 | MIT OR Apache-2.0 | 655824282 |  | keep |
| `tracing` | 0.1.45 | 2026-12-14 | MIT | 342877392 |  | keep |
| `tracing-subscriber` | 0.3.24 | 2026-12-14 | MIT | 236664656 |  | keep |
| `tracing-appender` | 0.2.5 | 2026-04-17 | MIT | 57684697 |  | keep |
| `serde` | 1.0.230 | 2026-12-08 | MIT OR Apache-2.0 | 528043222 |  | keep |
| `serde_json` | 1.0.157 | 2026-12-07 | MIT OR Apache-2.0 | 532783181 |  | keep |
| `jsonc-parser` | 0.34.2 | 2026-12-04 | MIT | 4333123 |  | keep |
| `rmp-serde` | 1.3.1 | 2025-12-23 | MIT | 36833530 |  | keep |
| `redb` | 5.0.1 | 2026-12-02 | MIT OR Apache-2.0 | 8191451 |  | keep |
| `dunce` | 1.0.5 | 2024-08-04 | CC0-1.0 OR MIT-0 OR Apache-2.0 | 175867614 | no release in 12 months | keep |
| `directories` | 6.0.0 | 2025-01-12 | MIT OR Apache-2.0 | 20118563 | no release in 12 months | keep |
| `ropey` | 1.6.1 | 2023-10-18 | MIT | 6775886 | no release in 12 months | keep |
| `unicode-segmentation` | 1.14.0 | 2026-12-08 | MIT OR Apache-2.0 | 224088545 |  | keep |
| `unicode-width` | 0.2.3 | 2026-10-28 | MIT OR Apache-2.0 | 280767492 |  | not needed (P08) |
| `encoding_rs` | 0.8.44 | 2026-10-30 | (Apache-2.0 OR MIT) AND BSD-3-Clause | 195338242 |  | keep |
| `chardetng` | 1.0.0 | 2026-03-30 | Apache-2.0 OR MIT | 9314343 |  | keep |
| `tree-sitter` | 0.27.3 | 2026-12-14 | MIT | 30386868 |  | keep |
| `onig` | 6.5.3 | 2026-04-27 | MIT | 32856261 |  | keep |
| `nucleo` | 0.5.0 | 2024-04-02 | MPL-2.0 | 677695 | no release in 12 months | keep |
| `regex` | 1.13.2 | 2026-11-18 | MIT OR Apache-2.0 | 399215660 |  | keep |
| `fancy-regex` | 0.21.0 | 2026-12-03 | MIT | 138255195 |  | not needed (P11) |
| `regress` | 0.12.0 | 2026-08-23 | MIT OR Apache-2.0 | 18793377 |  | keep |
| `notify` | 9.0.0 | 2026-11-21 | CC0-1.0 | 72959770 |  | keep |
| `ignore` | 0.4.35 | 2026-11-22 | Unlicense OR MIT | 66288470 |  | keep |
| `grep-searcher` | 0.1.18 | 2026-11-22 | Unlicense OR MIT | 14347804 |  | keep |
| `grep-regex` | 0.1.15 | 2026-11-22 | Unlicense OR MIT | 14097582 |  | keep |
| `trash` | 5.4.2 | 2026-12-13 | MIT | 2814831 |  | keep |
| `gix` | 0.91.0 | 2026-11-22 | MIT OR Apache-2.0 | 15768403 |  | keep |
| `imara-diff` | 0.2.0 | 2025-06-14 | Apache-2.0 | 6818427 | no release in 12 months | keep |
| `lsp-types` | 0.97.0 | 2024-06-04 | MIT | 15339579 | no release in 12 months | keep, watch |
| `async-lsp` | 0.2.4 | 2026-04-24 | MIT OR Apache-2.0 | 925565 |  | keep |
| `alacritty_terminal` | 0.26.0 | 2026-04-06 | Apache-2.0 | 2152832 |  | keep |
| `portable-pty` | 0.9.0 | 2025-02-11 | MIT | 22639163 | no release in 12 months | keep |
| `deno_core` | 0.414.0 | 2026-12-07 | MIT | 3839955 |  | keep |
| `zip` | 9.9.0 | 2026-11-28 | MIT | 128321768 |  | keep |
| `reqwest` | 0.13.5 | 2026-09-08 | MIT OR Apache-2.0 | 321881809 |  | keep |
| `semver` | 1.0.28 | 2026-04-04 | MIT OR Apache-2.0 | 356126340 |  | keep |
| `tokio-vsock` | 0.7.3 | 2026-11-02 | Apache-2.0 | 3725179 |  | keep |
| `russh` | 0.66.1 | 2026-12-05 | Apache-2.0 | 6525535 |  | keep |
| `bollard` | 0.22.0 | 2026-11-30 | Apache-2.0 | 26200372 |  | keep |
| `rmcp` | 3.14.0 | 2026-12-14 | Apache-2.0 | 38282414 |  | keep |
| `agent-client-protocol` | 5.9.0 | 2026-12-11 | Apache-2.0 | 3224745 |  | keep |
| `insta` | 1.49.0 | 2026-10-03 | Apache-2.0 | 49082541 |  | keep |
| `proptest` | 1.12.0 | 2026-10-10 | MIT OR Apache-2.0 | 100134805 |  | keep |
| `divan` | 0.1.21 | 2025-04-10 | MIT OR Apache-2.0 | 4829579 | no release in 12 months | keep |
| `criterion` | 0.8.2 | 2026-02-04 | Apache-2.0 OR MIT | 94941176 |  | keep |
| `tracing-tracy` | 0.12.0 | 2026-08-25 | MIT/Apache-2.0 | 2623916 |  | keep |
| `dhat` | 0.3.3 | 2024-02-04 | MIT OR Apache-2.0 | 6209907 | no release in 12 months | keep |
| `velopack` | 1.2.161 | 2026-09-29 | MIT | 279545 |  | keep |
| `cargo-nextest` | 0.9.154 | 2026-12-14 | Apache-2.0 OR MIT | 1919400 |  | keep |
| `cargo-deny` | 0.22.3 | 2026-12-03 | MIT OR Apache-2.0 | 3118304 |  | keep |
| `cargo-zigbuild` | 0.25.0 | 2026-12-13 | MIT | 2101836 |  | keep |
| `sccache` | 0.21.0 | 2026-12-04 | Apache-2.0 | 149996 |  | keep |

## Decisions on flagged crates

All 11 flags are "no release in 12 months". Each was checked for an archived repository, the
last push to it, and advisories in the RustSec database. Nothing is replaced, so the Tech stack in
the design document is unchanged.

- `flume`: keep. Released 2025-12-08, one week past the cutoff, and the repository was active in November 2026.
- `async-channel`: keep. Part of smol-rs; the repository was active in November 2026, and the API is small and stable.
- `dunce`: keep. A finished, tiny crate with no RustSec advisories; the repository is on GitLab, so its activity was not checked.
- `directories`: keep. The GitHub repository is archived only because the project moved to Codeberg (`codeberg.org/dirs/directories-rs`); its one advisory, RUSTSEC-2020-0054 ("unmaintained"), was withdrawn in 2021.
- `ropey`: keep. 1.6.1 is the last stable release, 2.0.0-beta.1 exists and the repository was active in September 2026; re-check when 2.0 is stable.
- `nucleo`: keep. Maintained by the Helix project (active June 2026). MPL-2.0 is file-level copyleft, not GPL: linking it unmodified puts no terms on our code, and only changes to its own files would have to be published.
- `imara-diff`: keep. The repository was active in June 2026, and `gix` uses it.
- `lsp-types`: keep, watch. No push since July 2024, but `async-lsp` 0.2.4 depends on `lsp-types` ^0.95 and exposes its types, so the maintained fork `ls-types` (tower-lsp-community) can only replace it together with `async-lsp`. Decide when LSP work starts.
- `portable-pty`: keep. Lives in the WezTerm repository, which was active in December 2026.
- `divan`: keep. A development-only benchmark harness; the repository was active in July 2026.
- `dhat`: keep. A development-only heap profiler, finished, with no RustSec advisories.
