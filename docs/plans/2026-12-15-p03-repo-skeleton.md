# P03 Repo Skeleton and CI Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** The Cargo workspace has every crate from the design document (empty for now), shared rustfmt and clippy settings, `cargo-deny`, and a GitHub Actions workflow that is green on Windows and Ubuntu.

**Architecture:** Fourteen empty library crates join `app` and `agent` under `crates/`, all sharing lints from `[workspace.lints]`. The GPUI window moves from `app` into `ui`, and a script fails CI when any other crate depends on GPUI directly or a UI-free crate pulls it in. One workflow runs five parallel jobs: `fmt`, `linux` (UI-free crates and the musl agent), `windows` (whole workspace), `deny` (licences, bans, sources) and `advisories` (reported, not blocking).

**Tech stack:** Rust 1.100.1, `gpui`/`gpui_platform` 0.3.0, `cargo-deny` 0.22.2, GitHub Actions on `windows-2025-vs2026` and `ubuntu-26.04`, `actions/checkout` v7.0.1, `Swatinem/rust-cache` v2.9.3, `taiki-e/install-action` v2.91.1

**Design source:** `docs/design/XSCode design document.md`: phase P03, "Crates", "Development environment and build", "Tech stack".

## Global Constraints

- Rust `1.100.1`, pinned in `rust-toolchain.toml`. Edition 2024. Do not change the pin in this phase.
- Only `ui` depends on `gpui` or `gpui_platform`. `app` reaches GPUI through `ui`.
- UI-free crates (build and test on Linux, may run in the agent): `agent`, `ai`, `backend`, `buffer`, `editor`, `exthost`, `fuzzy`, `git`, `lsp`, `search`, `syntax`, `terminal`, `theme`. GUI crates (Windows only): `app`, `ui`, `workbench`.
- Every crate sets `publish = false` through the workspace and declares no `license` (the licence is still an open question).
- Source files are LF (`core.autocrlf` is `false` here). Do not write files with `Set-Content`, which writes CRLF on Windows; the steps use `[IO.File]::WriteAllText`.
- Third-party actions are pinned to a commit SHA with the tag in a comment. Runner images are pinned (`windows-2025-vs2026`, `ubuntu-26.04`), never `-latest`.
- Every cargo command in CI passes `--locked`.
- Commit messages follow Conventional Commits, with no tool attribution trailers (as in the existing history).
- The remote is `origin` = `github.com/m-de-graaff/xscode`, a **public** repo. Pushing a branch and opening a PR are part of this phase; merging to `main` needs the user's go-ahead.
- Always name the WSL distro: `wsl -d Ubuntu-26.04`.
- All local commands are PowerShell 7, run from `D:\repos\xscode`. If linking fails with `could not open 'msvcrt.lib'`, follow `docs/reference/dev-environment.md` (Visual Studio 2026 libraries).

## Starting state (checked 2026-12-15)

| Need | State |
| --- | --- |
| Workspace | `Cargo.toml` with `members = ["crates/*"]`, crates `app` (GPUI window) and `agent` (banner), `Cargo.lock` committed |
| GPUI boundary | **Broken on purpose since P02:** `app` depends on `gpui` and `gpui_platform` directly |
| rustfmt / clippy config | None; both components are in the toolchain |
| `cargo-deny` | **Not installed** |
| `.github/` | **Missing** |
| GitHub | `origin` exists, public, `main` up to date, no branch protection |
| Dependency licences | 582 packages. Besides MIT/Apache-2.0: Unicode-3.0, Zlib, BSD-2/3-Clause, Unlicense, ISC (`libloading`), BSL-1.0 (`ryu`), NCSA (`libfuzzer-sys`), CC0-1.0, 0BSD, MIT-0, and MPL-2.0 (`cbindgen`, `dwrote`, `option-ext`). GPL/LGPL appear only as one choice of an `OR` (`self_cell`, `r-efi`) |
| Runner images | `windows-latest` = `windows-2025-vs2026`; `ubuntu-latest` = `ubuntu-26.04` |
| `cargo tree -p agent -i gpui` | Exits 101, "did not match any packages": gpui is not in the agent's tree |

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `Cargo.toml` | Modify | Adds `[workspace.lints]` and the `ui` path dependency |
| `rustfmt.toml` | Create | Edition for editors that run `rustfmt` without Cargo |
| `crates/{ui,workbench,buffer,editor,syntax,theme,lsp,search,git,terminal,fuzzy,exthost,backend,ai}/Cargo.toml`, `src/lib.rs` | Create | One empty library per crate in the design's Crates table, with a doc comment naming its job |
| `crates/agent/Cargo.toml` | Modify | Opts into workspace lints |
| `crates/ui/Cargo.toml`, `crates/ui/src/lib.rs` | Create (Task 1), then fill (Task 2) | Owns GPUI; exposes `ui::run()` |
| `crates/app/Cargo.toml`, `crates/app/src/main.rs` | Modify | Depends on `ui` only; `main` calls `ui::run()` |
| `scripts/check-gpui-boundary.ps1` | Create | Fails when the GPUI rule is broken |
| `deny.toml` | Create | `cargo-deny` policy |
| `.github/workflows/ci.yml` | Create | The CI workflow |
| `docs/reference/dev-environment.md` | Modify | `cargo-deny`, the boundary check, CI jobs and timings, flaky-test rule |
| `docs/reference/crates.md` | Modify | Says `cargo-deny` now runs |
| `docs/design/XSCode design document.md` | Modify | CI and `cargo-deny` lines match what was built |
| `Cargo.lock` | Modify (generated) | New workspace members |

---

### Task 1: Workspace lints, rustfmt and the empty crates

**Files:**
- Modify: `Cargo.toml`
- Create: `rustfmt.toml`
- Create: `crates/<name>/Cargo.toml` and `crates/<name>/src/lib.rs` for the 14 names below
- Modify: `crates/agent/Cargo.toml`, `crates/app/Cargo.toml` (add `[lints]`)
- Modify: `Cargo.lock` (generated)

**Interfaces:**
- Consumes: the P02 workspace (`[workspace.package]`, `[workspace.dependencies]` with `gpui` and `gpui_platform`)
- Produces: 16 workspace members: `agent`, `ai`, `app`, `backend`, `buffer`, `editor`, `exthost`, `fuzzy`, `git`, `lsp`, `search`, `syntax`, `terminal`, `theme`, `ui`, `workbench`. Each library is `crates/<name>/src/lib.rs` with only a `//!` doc comment. Every crate has `[lints] workspace = true`. Workspace lints: `unsafe_code = "deny"` (rust); `dbg_macro`, `todo`, `unimplemented` = `"deny"` (clippy).

- [ ] **Step 1: Create the branch**

```powershell
git switch main
git pull --ff-only
git switch -c build/p03-repo-skeleton
```

- [ ] **Step 2: Write the member check, and watch it fail**

```powershell
(cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages.name | Sort-Object
```

Expect now: only `agent` and `app`.

- [ ] **Step 3: Create the 14 library crates**

```powershell
$crates = [ordered]@{
    ui        = 'Window, rendering, input and layout. The only crate that depends on GPUI.'
    workbench = 'Explorer, tabs, splits, command palette, panels and status bar, on top of `ui`.'
    buffer    = 'Text storage: the rope, edit transactions, undo and redo.'
    editor    = 'Cursors, selections, find and replace, and word wrap over a `buffer`.'
    syntax    = 'Highlighting, folding, brackets and sticky scroll, from tree-sitter.'
    theme     = 'VS Code color themes and icon themes.'
    lsp       = 'Language server client and the built-in server configs.'
    search    = 'Text search and file-name search, on the ripgrep library crates.'
    git       = 'Status, diff, blame, log and branches, on `gix`.'
    terminal  = 'Terminal emulator and PTY.'
    fuzzy     = 'Fuzzy matching for quick open and the command palette.'
    exthost   = 'VS Code extension runtime and the `vscode` API, on V8.'
    backend   = 'The `Backend` trait, its protocol, and the local and remote implementations.'
    ai        = 'The AI layer. Designed in a later revision of the design document.'
}
foreach ($name in $crates.Keys) {
    New-Item -ItemType Directory -Force "crates/$name/src" | Out-Null
    $manifest = @"
[package]
name = "$name"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
publish.workspace = true

[lints]
workspace = true

[dependencies]
"@
    [IO.File]::WriteAllText("$PWD/crates/$name/Cargo.toml", ($manifest -replace "`r`n", "`n") + "`n")
    [IO.File]::WriteAllText("$PWD/crates/$name/src/lib.rs", "//! $($crates[$name])`n")
}
```

- [ ] **Step 4: Run the member check, and watch it pass**

Run the step 2 command again. Expect the 16 names listed under Interfaces, in alphabetical order. Then:

```powershell
cargo check --workspace
```

Expect: success. `Cargo.lock` gains the 14 new path packages.

- [ ] **Step 5: Show that clippy does not yet catch `dbg!`**

Temporarily change `main` in `crates/agent/src/main.rs` to:

```rust
fn main() {
    println!("{}", dbg!(banner()));
}
```

```powershell
cargo clippy -p agent -- -D warnings
```

Expect: success. `dbg_macro` is a restriction lint, off by default; this is the gap the workspace lints close.

- [ ] **Step 6: Add the workspace lints and `rustfmt.toml`**

Append to the root `Cargo.toml`:

```toml

[workspace.lints.rust]
# A crate that needs unsafe (Windows APIs, PTYs) allows it at the module that uses it, with a
# comment saying why.
unsafe_code = "deny"

[workspace.lints.clippy]
# Debug leftovers and unfinished code never reach main ("Leaves main usable").
dbg_macro = "deny"
todo = "deny"
unimplemented = "deny"
```

Append to `crates/agent/Cargo.toml` and to `crates/app/Cargo.toml`:

```toml

[lints]
workspace = true
```

Create `rustfmt.toml`:

```toml
# Cargo passes the edition to rustfmt; editors that run rustfmt on a single file do not.
edition = "2024"
style_edition = "2024"
```

- [ ] **Step 7: Watch clippy catch `dbg!`, then remove it**

```powershell
cargo clippy -p agent -- -D warnings
```

Expect: `error: the 'dbg!' macro is intended as a debugging tool`, pointing at `-D clippy::dbg-macro` from the workspace lints. Change `main` back to:

```rust
fn main() {
    println!("{}", banner());
}
```

- [ ] **Step 8: Format, lint, test**

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
git diff --stat crates/agent/src/main.rs
```

Expect: no output from `fmt`; no warnings; the agent test passes; and no diff in `main.rs`. If `fmt` reports changes, run `cargo fmt --all` and check the diff is only whitespace.

- [ ] **Step 9: Commit**

```powershell
git add Cargo.toml Cargo.lock rustfmt.toml crates
git status --short
git commit -m "build: add the design's crates as empty libraries, with shared lints"
```

Expect `git status` to show only the files in this task.

---

### Task 2: Move GPUI into `ui`, and check the boundary

**Files:**
- Create: `scripts/check-gpui-boundary.ps1`
- Modify: `Cargo.toml` (`[workspace.dependencies]`)
- Modify: `crates/ui/Cargo.toml`, `crates/ui/src/lib.rs`
- Modify: `crates/app/Cargo.toml`, `crates/app/src/main.rs`
- Modify: `Cargo.lock` (generated)

**Interfaces:**
- Consumes: the 16 workspace members and workspace lints from Task 1
- Produces: `ui::run()` (`pub fn run()`, no arguments, returns when the app quits), which opens the 500×500 "Hello, xscode!" window; workspace dependency `ui = { path = "crates/ui" }`; `scripts/check-gpui-boundary.ps1` (no parameters; prints `OK: …` and exits 0, or prints one `FAIL: …` line per problem and exits 1)

- [ ] **Step 1: Write `scripts/check-gpui-boundary.ps1`**

```powershell
<#
.SYNOPSIS
Fails when the GPUI rule in the design document is broken.

.DESCRIPTION
Two checks:
1. No crate except ui lists gpui or gpui_platform as a direct dependency.
2. No UI-free crate has gpui or gpui_platform anywhere in its dependency tree, for any target.
   These crates are built and tested on Linux and may run in the agent.
Prints OK and exits 0, or one FAIL line per problem and exits 1.
#>
$ErrorActionPreference = 'Stop'
$gpuiCrates = @('gpui', 'gpui_platform')
# Keep in step with the Global Constraints of the P03 plan and the CI linux job.
$uiFree = @('agent', 'ai', 'backend', 'buffer', 'editor', 'exthost', 'fuzzy', 'git',
    'lsp', 'search', 'syntax', 'terminal', 'theme')

$json = cargo metadata --format-version 1 --no-deps --locked
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
$packages = ($json | ConvertFrom-Json).packages

$problems = @()
foreach ($package in $packages) {
    if ($package.name -eq 'ui') { continue }
    $direct = @($package.dependencies | Where-Object { $_.name -in $gpuiCrates } | ForEach-Object { $_.name })
    if ($direct.Count -gt 0) {
        $problems += "$($package.name) depends on $($direct -join ', ') directly; only ui may"
    }
}

foreach ($name in $uiFree) {
    if ($name -notin $packages.name) {
        $problems += "$name is not a workspace member"
        continue
    }
    $tree = cargo tree --locked -p $name -e normal,build --target all --prefix none --format '{p}'
    if ($LASTEXITCODE -ne 0) { throw "cargo tree failed for $name" }
    $found = @($tree | Where-Object { $_ -match '^(gpui|gpui_platform) v' } | Sort-Object -Unique)
    if ($found.Count -gt 0) {
        $problems += "$name is UI-free but pulls in $($found -join ', ')"
    }
}

if ($problems.Count -gt 0) {
    $problems | ForEach-Object { "FAIL: $_" }
    exit 1
}
"OK: only ui depends on GPUI, and the $($uiFree.Count) UI-free crates do not pull it in"
```

- [ ] **Step 2: Run it, and watch it fail on `app`**

```powershell
pwsh -NoProfile -File scripts/check-gpui-boundary.ps1; "exit $LASTEXITCODE"
```

Expect: `FAIL: app depends on gpui, gpui_platform directly; only ui may`, then `exit 1`. This is the P02 shortcut this task removes.

- [ ] **Step 3: Give `ui` its dependencies**

In the root `Cargo.toml`, add to `[workspace.dependencies]`, below `gpui_platform`:

```toml
# Workspace crates. Add one here when another crate first depends on it.
ui = { path = "crates/ui" }
```

Set the `[dependencies]` table of `crates/ui/Cargo.toml` to:

```toml
[dependencies]
gpui.workspace = true
gpui_platform.workspace = true
```

- [ ] **Step 4: Write `crates/ui/src/lib.rs`**

The window code is P02's `crates/app/src/main.rs`, unchanged apart from living in `run`.

```rust
//! Window, rendering, input and layout. The only crate that depends on GPUI.

use gpui::{
    App, Bounds, Context, SharedString, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size,
};
use gpui_platform::application;

struct Hello {
    text: SharedString,
}

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .justify_center()
            .items_center()
            .bg(rgb(0x1e1e1e))
            .text_xl()
            .text_color(rgb(0xcccccc))
            .child(format!("Hello, {}!", self.text))
    }
}

/// Opens the main window and runs the event loop. Returns when the app quits.
pub fn run() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.0), px(500.0)), cx);
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|_| Hello {
                    text: "xscode".into(),
                })
            },
        );
        // No logger is installed yet, so a failed window must not be swallowed: say why and
        // quit, rather than keep running with no window.
        cx.spawn(async move |cx| {
            if let Err(err) = window.await {
                eprintln!("could not open the window: {err:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
```

- [ ] **Step 5: Make `app` a thin binary over `ui`**

Set the `[dependencies]` table of `crates/app/Cargo.toml` to:

```toml
[dependencies]
ui.workspace = true
```

Replace all of `crates/app/src/main.rs` with:

```rust
// Release builds are GUI programs: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    ui::run();
}
```

- [ ] **Step 6: Run the boundary check, and watch it pass**

```powershell
pwsh -NoProfile -File scripts/check-gpui-boundary.ps1; "exit $LASTEXITCODE"
```

Expect: `OK: only ui depends on GPUI, and the 13 UI-free crates do not pull it in`, then `exit 0`.

- [ ] **Step 7: Prove the check sees a transitive dependency**

Temporarily add `ui.workspace = true` under `[dependencies]` in `crates/agent/Cargo.toml`, run the check, then remove the line:

```powershell
pwsh -NoProfile -File scripts/check-gpui-boundary.ps1; "exit $LASTEXITCODE"
```

Expect: `FAIL: agent is UI-free but pulls in gpui v0.3.0, gpui_platform v0.3.0` and `exit 1`. After removing the line, `git diff crates/agent` must be empty and the check must print `OK` again. (If `cargo` refuses because `Cargo.lock` needs updating under `--locked`, run `cargo check -p agent` once first; remove the line afterwards and run `cargo check -p agent` again so `Cargo.lock` returns to its committed state.)

- [ ] **Step 8: Check the window still opens**

```powershell
cargo build -p app
$exe = '.\target\debug\app.exe'
$p = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 5
$p.Refresh()
"exited early: $($p.HasExited)   has window: $($p.MainWindowHandle -ne 0)"
if (-not $p.HasExited) { $p.CloseMainWindow() | Out-Null; Start-Sleep -Seconds 2; $p.Refresh(); if (-not $p.HasExited) { Stop-Process -Id $p.Id } }
```

Expect: `exited early: False   has window: True`, and by eye the same "Hello, xscode!" window as before.

- [ ] **Step 9: Format, lint, test, commit**

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
git add Cargo.toml Cargo.lock crates/ui crates/app scripts/check-gpui-boundary.ps1
git status --short
git commit -m "refactor(ui): move the GPUI window into ui and check that only ui uses GPUI"
```

---

### Task 3: `cargo-deny`

**Files:**
- Create: `deny.toml`
- Modify: `docs/reference/crates.md:7-9`

**Interfaces:**
- Consumes: the final dependency graph from Task 2 (`Cargo.lock`)
- Produces: `deny.toml`; the commands `cargo deny check bans licenses sources` (must pass; CI job `deny`) and `cargo deny check advisories` (reported; CI job `advisories`)

- [ ] **Step 1: Install `cargo-deny` 0.22.2**

```powershell
cargo install --locked cargo-deny --version 0.22.2
cargo deny --version
```

Expect: `cargo-deny 0.22.2`. Compiling from source takes several minutes under Sophos. CI uses the same version.

- [ ] **Step 2: Run the licence check with no policy, and watch it fail**

```powershell
cargo deny check licenses; "exit $LASTEXITCODE"
```

Expect: many `rejected` licence errors and a non-zero exit: with no `deny.toml`, no licence is allowed.

- [ ] **Step 3: Create `deny.toml`**

```toml
# cargo-deny policy. In CI, bans, licenses and sources block a merge; advisories are reported
# but do not, because the advisory database changes without any change of ours.

[graph]
# Only the platforms we ship. Dependencies used only on macOS or wasm do not count.
targets = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-musl"]

[licenses]
confidence-threshold = 0.93
# Permissive licences, plus MPL-2.0: its copyleft is per file, and we never modify those files
# (cbindgen, dwrote, option-ext). GPL and AGPL are never allowed (design document, Licences).
# LGPL is allowed only through a written exception below.
allow = [
    "0BSD",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSL-1.0",
    "CC0-1.0",
    "ISC",
    "MIT",
    "MIT-0",
    "MPL-2.0",
    "NCSA",
    "Unicode-3.0",
    "Unlicense",
    "Zlib",
]

[licenses.private]
# Our own crates are publish = false and have no licence yet (open question in the design).
ignore = true

[bans]
# GPUI's tree has duplicate versions we cannot fix; revisit when binary size matters.
multiple-versions = "allow"
wildcards = "deny"
# Our own crates depend on each other by path.
allow-wildcard-paths = true

[sources]
unknown-registry = "deny"
unknown-git = "deny"

[advisories]
yanked = "deny"
# Report unmaintained crates only when we depend on them directly.
unmaintained = "workspace"
# Each entry: { id = "RUSTSEC-YYYY-NNNN", reason = "<why it does not affect us, and what would>" }
ignore = []
```

- [ ] **Step 4: Run the blocking checks, and watch them pass**

```powershell
cargo deny check bans licenses sources; "exit $LASTEXITCODE"
```

Expect: `bans ok, licenses ok, sources ok` and `exit 0`. Warnings about an allowed licence that was not encountered are fine. If a licence is rejected:

| Rejected licence | Action |
| --- | --- |
| A permissive one not in the list (for example `BSD-1-Clause`, `OFL-1.1` on a font) | Add it to `allow`, with a comment naming the crate if it is unusual |
| GPL or AGPL with no permissive alternative | Stop. The crate that brings it in must go; ask the user before changing dependencies |
| LGPL with no permissive alternative | Stop and ask the user; it needs a written reason to keep (P02 rule) |

- [ ] **Step 5: Run the advisory check and decide each finding**

```powershell
cargo deny check advisories; "exit $LASTEXITCODE"
```

For each advisory reported:

- In a crate we depend on directly: upgrade it if a fixed version exists (`cargo update -p <crate>`), then rerun.
- Only reachable through `gpui`: add `{ id = "RUSTSEC-…", reason = "Transitive through gpui 0.3.0; <what the advisory affects and why our use does not hit it>. Recheck when gpui is upgraded." }` to `ignore`.
- Unsure: leave it reported. The `advisories` job does not block, so a red result there is acceptable; say so in the PR description.

Write down the outcome (for example "no advisories", or the ids ignored) for the PR description.

- [ ] **Step 6: Prove a GPL dependency is blocked**

Two crates in the tree offer GPL or LGPL as one choice of an `OR`. Check that cargo-deny takes the permissive choice, and rejects the crate once that choice is gone:

```powershell
cargo deny check licenses --hide-inclusion-graph 2>&1 | Select-String 'self_cell|r-efi'
```

Expect: no rejection lines for `self_cell` (`Apache-2.0 OR GPL-2.0-only`) or `r-efi` (`MIT OR Apache-2.0 OR LGPL-2.1-or-later`): cargo-deny picks the permissive choice. Then, in `deny.toml`, temporarily delete `"Apache-2.0",` from `allow` and rerun the same command. Expect: `self_cell` rejected, because its only remaining choice is GPL. Restore the line; `git diff deny.toml` against step 3 must be empty apart from step 5's `ignore` entries.

- [ ] **Step 7: Update `docs/reference/crates.md`**

Replace:

```markdown
Flags: no release in 12 months, no stable release, copyleft licence. P03 adds `cargo-deny` to
enforce licences across all transitive dependencies; this review covers only the crates we
choose directly.
```

with:

```markdown
Flags: no release in 12 months, no stable release, copyleft licence. `cargo-deny` (`deny.toml`,
run in CI) enforces licences across all transitive dependencies; this review covers only the
crates we choose directly.
```

- [ ] **Step 8: Commit**

```powershell
git add deny.toml docs/reference/crates.md
git commit -m "build: add cargo-deny for licences, sources and advisories"
```

---

### Task 4: GitHub Actions CI, green on both platforms

**Files:**
- Create: `.github/workflows/ci.yml`
- Modify: `docs/reference/dev-environment.md`
- Modify: `docs/design/XSCode design document.md:273-274` and the `cargo-deny` row under "Tech stack"

**Interfaces:**
- Consumes: `scripts/check-gpui-boundary.ps1` (Task 2), `deny.toml` and cargo-deny 0.22.2 (Task 3), the UI-free and GUI crate lists (Global Constraints), `rust-toolchain.toml`
- Produces: workflow `CI` with job ids and check names `fmt`, `linux`, `windows`, `deny`, `advisories`; triggered on push to `main`, on every pull request, and weekly (Monday 06:00 UTC)

- [ ] **Step 1: Create `.github/workflows/ci.yml`**

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:
  schedule:
    # Mondays 06:00 UTC: picks up new advisories in weeks with no pushes.
    - cron: '0 6 * * 1'

permissions:
  contents: read

concurrency:
  group: ci-${{ github.ref }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}

env:
  CARGO_TERM_COLOR: always
  RUST_BACKTRACE: 1

jobs:
  fmt:
    name: fmt
    runs-on: ubuntu-26.04
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - name: Install the pinned toolchain
        run: rustup toolchain install
      - name: Check formatting
        run: cargo fmt --all --check
      - name: Only ui depends on GPUI
        shell: pwsh
        run: ./scripts/check-gpui-boundary.ps1

  linux:
    name: linux
    runs-on: ubuntu-26.04
    timeout-minutes: 30
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - name: Install the pinned toolchain
        run: rustup toolchain install
      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
      # app, ui and workbench are Windows GUI crates; everything else must build on Linux.
      - name: Clippy (UI-free crates)
        run: cargo clippy --locked --workspace --exclude app --exclude ui --exclude workbench --all-targets -- -D warnings
      - name: Test (UI-free crates)
        run: cargo test --locked --workspace --exclude app --exclude ui --exclude workbench
      - name: Build the agent as a static musl binary
        run: cargo build --locked -p agent --target x86_64-unknown-linux-musl
      - name: Run the agent
        run: |
          bin=target/x86_64-unknown-linux-musl/debug/agent
          out=$("$bin")
          echo "$out"
          echo "$out" | grep -Eqx 'agent [0-9.]+ on linux x86_64'
          file "$bin"
          file "$bin" | grep -Eq 'static(-pie)? linked'

  windows:
    name: windows
    runs-on: windows-2025-vs2026
    timeout-minutes: 45
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - name: Install the pinned toolchain
        run: rustup toolchain install
      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
      - name: Clippy (whole workspace)
        run: cargo clippy --locked --workspace --all-targets -- -D warnings
      - name: Test (whole workspace)
        run: cargo test --locked --workspace

  deny:
    name: deny
    runs-on: ubuntu-26.04
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - name: Install the pinned toolchain
        run: rustup toolchain install
      - uses: taiki-e/install-action@062d82859d20a0f57c83c675991076a8024f2d02 # v2.91.1
        with:
          tool: cargo-deny@0.22.2
      - name: Licences, bans and sources
        run: cargo deny check bans licenses sources

  # Not a required check: the advisory database changes daily, so this can turn red with no
  # change of ours. Read it, then upgrade, or ignore with a reason in deny.toml.
  advisories:
    name: advisories
    runs-on: ubuntu-26.04
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - name: Install the pinned toolchain
        run: rustup toolchain install
      - uses: taiki-e/install-action@062d82859d20a0f57c83c675991076a8024f2d02 # v2.91.1
        with:
          tool: cargo-deny@0.22.2
      - name: Advisories
        run: cargo deny check advisories
```

`rustup toolchain install` with no argument installs the toolchain in `rust-toolchain.toml`, with its components and both targets.

- [ ] **Step 2: Run every CI command locally first**

The Linux commands run here on Windows; that is enough to catch typos before spending a CI run.

```powershell
cargo fmt --all --check
pwsh -NoProfile -File scripts/check-gpui-boundary.ps1
cargo clippy --locked --workspace --exclude app --exclude ui --exclude workbench --all-targets -- -D warnings
cargo test --locked --workspace --exclude app --exclude ui --exclude workbench
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo deny check bans licenses sources
```

Expect: all clean.

- [ ] **Step 3: Commit the workflow**

```powershell
git add .github/workflows/ci.yml
git commit -m "ci: check formatting, lints, tests, licences and the agent on Windows and Ubuntu"
```

- [ ] **Step 4: Watch CI go red on a deliberate mistake**

A check never seen red may check nothing. Ask the user before this step: it pushes a throwaway branch and opens a draft PR on the public repo.

```powershell
git switch -c ci-red-check
[IO.File]::AppendAllText("$PWD/crates/agent/src/main.rs", "`nfn  unused( ) {}`n")
git commit -am "test: deliberately broken, to see CI fail"
git push -u origin ci-red-check
gh pr create --draft --base main --title "CI red check (will be closed)" --body "Throwaway: proves fmt, linux and windows fail on a formatting error and an unused function."
gh pr checks --watch
```

Expect: `fmt` fails (formatting), `linux` and `windows` fail (`function 'unused' is never used`, denied by `-D warnings`); `deny` and `advisories` are unaffected. Then clean up:

```powershell
gh pr close ci-red-check --delete-branch
git switch build/p03-repo-skeleton
git branch -D ci-red-check
```

If a job fails for a different reason, read its log and use the table in step 6 before going on.

- [ ] **Step 5: Push the real branch and open the PR**

```powershell
git push -u origin build/p03-repo-skeleton
gh pr create --base main --title "P03: repo skeleton and CI" --body-file -
```

Body (pass on stdin; replace the advisory line with the outcome from Task 3 step 5):

```markdown
Adds the design's crates as empty libraries with shared lints, moves the GPUI window into `ui`,
adds `cargo-deny`, and adds CI on Windows and Ubuntu.

- `scripts/check-gpui-boundary.ps1` fails when a crate other than `ui` uses GPUI directly, or a
  UI-free crate pulls it in. `app` no longer depends on GPUI.
- CI jobs: `fmt`, `linux` (UI-free crates, static musl agent run on the runner), `windows`
  (whole workspace), `deny` (licences, bans, sources), `advisories` (reported, not blocking).
- Advisories: <outcome from Task 3 step 5>.
```

- [ ] **Step 6: Watch CI go green**

```powershell
gh pr checks --watch
```

Expect: all five checks pass. If one fails:

| Job, message | Fix |
| --- | --- |
| Any job, `rustup toolchain install` errors or installs `stable` | The runner's rustup predates installing from `rust-toolchain.toml`; use `rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy --target x86_64-pc-windows-msvc,x86_64-unknown-linux-musl` and keep the version in step with `rust-toolchain.toml` |
| `windows`, `could not open 'msvcrt.lib'` | Same cause as on this machine (`docs/reference/dev-environment.md`). Change `runs-on` to `windows-2022` (Visual Studio 2022), and note why in a comment |
| `windows`, GPUI build script fails on `fxc.exe` | Set `GPUI_FXC_PATH` for the job to the runner's Windows SDK `x64\fxc.exe` (find it with `Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Recurse -Filter fxc.exe`) |
| `linux`, musl link error naming `cc` or `crt1.o` | Add a step before the build: `sudo apt-get update && sudo apt-get install -y musl-tools` |
| `linux`, a crate fails to compile because it needs GPUI | A UI-free crate depends on `ui` or `workbench`; the `fmt` job's boundary check names it |
| `deny`, a licence rejected that passed locally | The `[graph] targets` differ from what ran locally; rerun Task 3 step 4 and use its table |

Do not add retries to make a job pass.

- [ ] **Step 7: Record the job times**

```powershell
$run = gh run list --branch build/p03-repo-skeleton --workflow CI --limit 1 --json databaseId --jq '.[0].databaseId'
gh run view $run --json jobs --jq '.jobs[] | "\(.name): \(((.completedAt | fromdate) - (.startedAt | fromdate)) / 60 | floor) min"'
```

These are cold-cache times (no cache exists yet for this branch). Note them for step 8. If `windows` takes more than about 15 minutes, say so in the PR; it is the case for adding `sccache` later.

- [ ] **Step 8: Document CI in `docs/reference/dev-environment.md`**

In the "What is installed" table, add a row after `cargo-zigbuild`:

```markdown
| `cargo-deny` | 0.22.2 | Licence, source and advisory checks (`deny.toml`); same version as CI |
```

In the "Install on a new machine" block, add as the last line:

```powershell
cargo install --locked cargo-deny --version 0.22.2
```

Add this section after "Build and run", replacing the `<…>` values with the times from step 7:

````markdown
## Checks and CI

Run these before pushing; CI runs the same commands (`.github/workflows/ci.yml`):

```powershell
cargo fmt --all --check
pwsh -NoProfile -File scripts/check-gpui-boundary.ps1
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check bans licenses sources
```

| Job | Runner | What it checks | Blocks a merge | Cold time |
| --- | --- | --- | --- | --- |
| `fmt` | `ubuntu-26.04` | Formatting; only `ui` depends on GPUI | Yes | <n> min |
| `linux` | `ubuntu-26.04` | Clippy and tests for the UI-free crates; the musl agent builds, runs and is static | Yes | <n> min |
| `windows` | `windows-2025-vs2026` | Clippy and tests for the whole workspace | Yes | <n> min |
| `deny` | `ubuntu-26.04` | Licences, duplicate and wildcard bans, sources | Yes | <n> min |
| `advisories` | `ubuntu-26.04` | Known vulnerabilities, unmaintained direct dependencies | No | <n> min |

`advisories` does not block because the advisory database changes without any change of ours.
When it is red, upgrade the crate, or add an `ignore` entry with a reason to `deny.toml`.

Actions are pinned to commit SHAs. To upgrade one, look up the new tag's SHA with
`gh api repos/<owner>/<repo>/commits/<tag> --jq .sha` and update the SHA and the comment together.

Flaky tests: a test that fails intermittently is marked `#[ignore = "flaky: <link to issue>"]`
within a day and fixed or deleted within two weeks. Never add retries to a job.
````

- [ ] **Step 9: Update the design document**

In `docs/design/XSCode design document.md`, replace line 273:

```markdown
- **CI:** GitHub Actions with `windows-latest` (app and tests) and `ubuntu-latest` (agent and the UI-free crates), from day one.
```

with:

```markdown
- **CI:** GitHub Actions (`.github/workflows/ci.yml`) on pinned images: `windows-2025-vs2026` (the whole workspace) and `ubuntu-26.04` (formatting, the UI-free crates, the musl agent, `cargo-deny`). Advisories are reported but do not block a merge.
```

Replace line 274:

```markdown
- **Workspace layout:** one Cargo workspace. `ui` is the only crate that depends on GPUI. `app` is the Windows binary, `agent` is the Linux binary, and both link the same core crates.
```

with:

```markdown
- **Workspace layout:** one Cargo workspace. `ui` is the only crate that depends on GPUI, which `scripts/check-gpui-boundary.ps1` checks in CI. `app` is the Windows binary, `agent` is the Linux binary, and both link the same core crates.
```

Under "Tech stack", "Language and toolchain", replace the row:

```markdown
| Licence and advisory checks | `cargo-deny` | Blocks GPL dependencies and known vulnerabilities |
```

with:

```markdown
| Licence and advisory checks | `cargo-deny` | Blocks licences outside the allow list in `deny.toml` (no GPL) and unknown sources; reports known vulnerabilities |
```

- [ ] **Step 10: Commit, push, and confirm CI is still green**

```powershell
git add docs/reference/dev-environment.md "docs/design/XSCode design document.md"
git commit -m "docs: document the checks, CI jobs and cargo-deny"
git push
gh pr checks --watch
```

Expect: all five checks pass on the new commit. This second run also shows whether the cache hits: the `Swatinem/rust-cache` step logs `Cache restored` on `linux` and `windows`, and those jobs finish faster than in step 7.

---

## Done when

- The PR's checks `fmt`, `linux`, `windows`, `deny` and `advisories` are green (Task 4 step 10), and each blocking check was seen red on a deliberate mistake (Task 4 step 4).
- `app` depends only on `ui`, and the boundary check passes (Task 2 step 6).
- `target\debug\app.exe` still opens the window (Task 2 step 8).

Then merge the PR with `gh pr merge --rebase --delete-branch` so `main` keeps each commit, as in P02 — **ask the user first**. After the merge, check that the push to `main` ran CI green: `gh run list --branch main --workflow CI --limit 1`.

## Open question for the user

**Make the checks required on `main`?** Not needed for "CI is green", so not a task. Requiring `fmt`, `linux`, `windows` and `deny` means a commit can only reach `main` after they pass on it, which in practice means every change goes through a PR (today commits go straight to `main`). If the user says yes, after the merge:

```powershell
@'
{
  "name": "main",
  "target": "branch",
  "enforcement": "active",
  "conditions": { "ref_name": { "include": ["~DEFAULT_BRANCH"], "exclude": [] } },
  "rules": [
    {
      "type": "required_status_checks",
      "parameters": {
        "strict_required_status_checks_policy": false,
        "required_status_checks": [
          { "context": "fmt", "integration_id": 15368 },
          { "context": "linux", "integration_id": 15368 },
          { "context": "windows", "integration_id": 15368 },
          { "context": "deny", "integration_id": 15368 }
        ]
      }
    }
  ]
}
'@ | gh api repos/m-de-graaff/xscode/rulesets --method POST --input -
```

(`15368` is the GitHub Actions app, so only Actions can satisfy the checks.) `advisories` stays off the list on purpose.

## Not in this phase

- Code in any of the new crates (P05 onward)
- `sccache`, `cargo-nextest`: add when the step 7 times call for them
- Release builds, signing and the installer in CI (later, with Velopack)
- Building the agent with `cargo-zigbuild` in CI: the Linux runner builds musl natively; `cargo-zigbuild` stays the local route from Windows
- An `aarch64` agent
- Pre-commit hooks
