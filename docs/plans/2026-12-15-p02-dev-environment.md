# P02 Dev Environment Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** A hello-world GPUI window runs on Windows, and a hello-world static musl binary, built on Windows, runs in WSL. Both are the first versions of the real `app` and `agent` binaries.

**Architecture:** One root Cargo workspace with two binary crates: `crates/app` (GPUI window, Windows) and `crates/agent` (plain Rust, cross-compiled to `x86_64-unknown-linux-musl` with `cargo-zigbuild`). The toolchain is pinned in `rust-toolchain.toml`, and Windows links with `rust-lld`. A separate task checks every crate in the design document's Tech stack against crates.io for maintenance and licence.

**Tech stack:** Rust 1.100.1 (edition 2024), `gpui` 0.3.0 and `gpui_platform` 0.3.0, `rust-lld`, Zig 0.17.1 with `cargo-zigbuild` 0.25.0

**Design source:** `docs/design/XSCode design document.md`: phase P02, "Development environment and build" and "Tech stack".

## Global Constraints

- Rust `1.100.1`, pinned in `rust-toolchain.toml`. Edition 2024. GPUI tracks the latest stable Rust and needs 1.100 or newer.
- Windows target `x86_64-pc-windows-msvc`. Agent target `x86_64-unknown-linux-musl`.
- `gpui` and `gpui_platform` are always the same version, and are upgraded together and on purpose only.
- The repo is at `D:\repos\xscode`, on a Dev Drive (`C:\DevDrives\repos.vhdx`, ReFS). Never build from `/mnt/d` inside WSL.
- Always name the distro: `wsl -d Ubuntu-26.04`. The default distro on this machine is `docker-desktop`, which is the wrong target.
- The antivirus is Sophos, not Defender, so the Dev Drive's Defender performance mode does not apply. Expect slow first builds.
- The workspace excludes `.opensrc`: the VS Code checkout contains a `Cargo.toml` of its own.
- No licence is chosen yet (an open question), so no crate declares `license`. All crates set `publish = false`.
- Commit messages follow Conventional Commits, with no tool attribution trailers.
- Nothing is pushed. The repo has no remote until P03.
- All commands are PowerShell 7, run from `D:\repos\xscode`.

## Starting state (checked 2026-12-15)

| Need | State |
| --- | --- |
| Dev Drive | Already done: `D:` is a Dev Drive VHDX, 46 GB free |
| MSVC and Windows SDK | Build Tools 2022, MSVC 14.44, SDK 10.0.26100 with `fxc.exe` (GPUI release builds need it) |
| Rust, rustup | **Missing** |
| Zig, `cargo-zigbuild` | **Missing** |
| WSL | WSL 2.6.1, `Ubuntu-26.04` (x86_64), user `markdegraaff`, no Rust inside (none needed) |
| GPU | Intel Arc 140T and NVIDIA RTX PRO 500; both support Direct3D 11, which GPUI needs |

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `rust-toolchain.toml` | Create | Pins Rust, components and targets |
| `.cargo/config.toml` | Create | Uses `rust-lld` to link on Windows |
| `Cargo.toml` | Create | Workspace root, shared package settings, dependency versions |
| `Cargo.lock` | Create (generated) | Exact dependency versions; committed because we ship binaries |
| `.gitignore` | Modify | Adds `/target/` |
| `crates/agent/Cargo.toml`, `crates/agent/src/main.rs` | Create | Linux agent binary; for now it prints a banner |
| `crates/app/Cargo.toml`, `crates/app/src/main.rs` | Create | Windows app binary; for now it opens one GPUI window |
| `scripts/crate-review.ps1` | Create | Queries crates.io for a list of crates and writes a Markdown table |
| `docs/reference/crates.md` | Create | The crate review: generated table plus verdicts |
| `docs/reference/dev-environment.md` | Create | Toolchain setup, build and run commands, measured build times |
| `docs/design/XSCode design document.md` | Modify | Tech stack rows for any crate whose verdict is "replace" |

`app` depending on `gpui` directly breaks the design rule that only `ui` depends on GPUI. That is temporary: P03 creates `ui` and moves the GPUI code there.

---

### Task 1: Rust toolchain

**Files:**
- Create: `rust-toolchain.toml`
- Create: `.cargo/config.toml`
- Modify: `.gitignore`

**Interfaces:**
- Consumes: nothing
- Produces: Rust 1.100.1 with `rustfmt`, `clippy` and the musl target; `rust-lld` as the Windows linker for every crate in the repo

- [ ] **Step 1: Create the branch**

```powershell
git switch -c build/p02-dev-environment
```

- [ ] **Step 2: Confirm Rust is missing**

```powershell
$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')
Get-Command rustup, cargo -ErrorAction SilentlyContinue
```

Expect: no output.

- [ ] **Step 3: Install rustup**

```powershell
winget install --id Rustlang.Rustup -e --source winget --accept-package-agreements --accept-source-agreements
$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')
rustup --version
```

Expect: `rustup 1.29.x`. If `rustup` is not found, open a new terminal; the installer puts `%USERPROFILE%\.cargo\bin` on the user `PATH`.

- [ ] **Step 4: Create `rust-toolchain.toml`**

```toml
[toolchain]
channel = "1.100.1"
profile = "minimal"
components = ["rustfmt", "clippy"]
targets = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-musl"]
```

- [ ] **Step 5: Create `.cargo/config.toml`**

```toml
# rust-lld links much faster than MSVC's link.exe. It still uses the MSVC
# libraries and the Windows SDK from Build Tools 2022.
[target.x86_64-pc-windows-msvc]
linker = "rust-lld.exe"
```

- [ ] **Step 6: Ignore build output**

Append to `.gitignore`:

```gitignore
# Cargo build output
/target/
```

- [ ] **Step 7: Install the pinned toolchain and verify it**

```powershell
rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy --target x86_64-pc-windows-msvc,x86_64-unknown-linux-musl
rustc -vV
rustup show active-toolchain
rustup target list --installed
```

Expect: `rustc 1.100.1`, `host: x86_64-pc-windows-msvc`, active toolchain `1.100.1-x86_64-pc-windows-msvc (overridden by ...rust-toolchain.toml)`, and both targets listed. If the host says `gnu`, run `rustup set default-host x86_64-pc-windows-msvc` and repeat this step.

- [ ] **Step 8: Commit**

```powershell
git add rust-toolchain.toml .cargo/config.toml .gitignore
git commit -m "build: pin Rust 1.100.1 and link with rust-lld"
```

---

### Task 2: Workspace and the agent, running in WSL

**Files:**
- Create: `Cargo.toml`
- Create: `crates/agent/Cargo.toml`
- Create: `crates/agent/src/main.rs`
- Create (generated): `Cargo.lock`

**Interfaces:**
- Consumes: Rust 1.100.1 with the musl target (Task 1)
- Produces: workspace root `Cargo.toml` with `[workspace.package]` (`version = "0.0.0"`, `edition = "2024"`, `rust-version = "1.100"`, `publish = false`) and a `[workspace.dependencies]` table; package `agent`, binary `agent`; `fn banner() -> String` in `crates/agent/src/main.rs`, which returns `agent <version> on <os> <arch>`; the binary at `target\x86_64-unknown-linux-musl\debug\agent`

- [ ] **Step 1: Create the workspace root `Cargo.toml`**

```toml
[workspace]
resolver = "3"
members = ["crates/*"]
# Reference checkouts contain Cargo manifests of their own.
exclude = [".opensrc"]

[workspace.package]
version = "0.0.0"
edition = "2024"
rust-version = "1.100"
publish = false

[workspace.dependencies]
```

- [ ] **Step 2: Create `crates/agent/Cargo.toml`**

```toml
[package]
name = "agent"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
publish.workspace = true

[dependencies]
```

- [ ] **Step 3: Write the failing test in `crates/agent/src/main.rs`**

```rust
fn main() {
    println!("{}", banner());
}

#[cfg(test)]
mod tests {
    use super::banner;

    #[test]
    fn banner_names_version_os_and_arch() {
        let expected = format!(
            "agent {} on {} {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        assert_eq!(banner(), expected);
    }
}
```

- [ ] **Step 4: Run it and watch it fail**

```powershell
cargo test -p agent
```

Expect: a compile error, `cannot find function 'banner'`.

- [ ] **Step 5: Implement `banner`**

Add above `main` in `crates/agent/src/main.rs`:

```rust
/// One line that says which agent build is running, and where.
fn banner() -> String {
    format!(
        "agent {} on {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}
```

- [ ] **Step 6: Run the test and watch it pass**

```powershell
cargo test -p agent
```

Expect: `test tests::banner_names_version_os_and_arch ... ok`. This is a Windows build, so it also proves `rust-lld` links. To confirm the linker, run `cargo build -p agent -v` and look for `-C linker=rust-lld.exe`.

- [ ] **Step 7: Install Zig and `cargo-zigbuild`**

```powershell
winget install --id zig.zig -e --source winget --accept-package-agreements --accept-source-agreements
$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')
zig version
cargo install --locked cargo-zigbuild --version 0.25.0
cargo zigbuild --version
```

Expect: `0.17.1` and `cargo-zigbuild 0.25.0`. The `cargo install` compiles from source and may take several minutes under Sophos.

- [ ] **Step 8: Build the agent for Linux and watch it run in WSL**

```powershell
cargo zigbuild -p agent --target x86_64-unknown-linux-musl
wsl -d Ubuntu-26.04 -- /mnt/d/repos/xscode/target/x86_64-unknown-linux-musl/debug/agent
wsl -d Ubuntu-26.04 -- ldd /mnt/d/repos/xscode/target/x86_64-unknown-linux-musl/debug/agent
```

Expect: `agent 0.0.0 on linux x86_64`, then `statically linked` (or `not a dynamic executable`). Running one file over `/mnt/d` is fine; only building across it is forbidden.

If the build fails:

| Message | Fix |
| --- | --- |
| `zig` not found | Open a new terminal, or refresh `PATH` as in step 7 |
| An error that names the Zig version | Install the Zig that cargo-zigbuild supports instead: `python -m pip install ziglang`, then `$env:CARGO_ZIGBUILD_PYTHON_PATH = 'python'` and repeat |
| `can't find crate for std` | `rustup target add x86_64-unknown-linux-musl` |

- [ ] **Step 9: Format, lint and commit**

```powershell
cargo fmt --all --check
cargo clippy -p agent -- -D warnings
git add Cargo.toml Cargo.lock crates/agent
git commit -m "feat(agent): add workspace and a musl agent that runs in WSL"
```

Expect: no output from `fmt`, and no warnings from `clippy`.

---

### Task 3: The app, a GPUI window on Windows

**Files:**
- Modify: `Cargo.toml` (`[workspace.dependencies]`)
- Create: `crates/app/Cargo.toml`
- Create: `crates/app/src/main.rs`
- Modify: `Cargo.lock` (generated)
- Create: `docs/reference/dev-environment.md`

**Interfaces:**
- Consumes: the workspace root and `[workspace.package]` from Task 2; `rust-lld` from Task 1
- Produces: package `app`, binary `target\debug\app.exe`, which opens one 500×500 window reading "Hello, xscode!"; workspace dependencies `gpui = "0.3.0"` and `gpui_platform = "0.3.0"`; `docs/reference/dev-environment.md`, which later phases extend

- [ ] **Step 1: Write the window check, and watch it fail**

Save this as one command block, and run it again in step 5:

```powershell
$exe = '.\target\debug\app.exe'
if (-not (Test-Path $exe)) { 'FAIL: app.exe not built'; return }
$p = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 5
$p.Refresh()
"exited early: $($p.HasExited)   has window: $($p.MainWindowHandle -ne 0)"
if (-not $p.HasExited) { $p.CloseMainWindow() | Out-Null; Start-Sleep -Seconds 2; $p.Refresh(); if (-not $p.HasExited) { Stop-Process -Id $p.Id } }
```

Expect now: `FAIL: app.exe not built`.

- [ ] **Step 2: Add GPUI to the workspace**

In the root `Cargo.toml`, set the table to:

```toml
[workspace.dependencies]
# Upgrade both together, on purpose only (pre-1.0: every minor version breaks).
gpui = "0.3.0"
gpui_platform = "0.3.0"
```

- [ ] **Step 3: Create `crates/app/Cargo.toml`**

```toml
[package]
name = "app"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
publish.workspace = true

[dependencies]
gpui.workspace = true
gpui_platform.workspace = true
```

- [ ] **Step 4: Create `crates/app/src/main.rs`**

This follows GPUI 0.3.0's own `crates/gpui/examples/hello_world.rs` (tag `v0.3.0`).

```rust
// Release builds are GUI programs: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.0), px(500.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Hello { text: "xscode".into() }),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
```

- [ ] **Step 5: Build from clean, time it, and run the window check**

```powershell
$t = Measure-Command { cargo build -p app 2>&1 | Out-Host }
"debug build: $([int]$t.TotalSeconds) s"
```

Then run the step 1 check. Expect `exited early: False   has window: True`. Look at the window once by eye: centred text "Hello, xscode!" on dark grey, sharp and not blurry. Write down the build time for step 8.

If the build fails:

| Message | Fix |
| --- | --- |
| `link.exe` / `rust-lld` cannot find `kernel32.lib` or `msvcrt.lib` | `rust-lld` did not find the MSVC libraries. Run once from "Developer PowerShell for VS 2022"; if that works, record it in the doc. If not, remove `.cargo/config.toml` to check whether MSVC's own linker works |
| An unresolved import from `gpui` | The 0.3.0 API differs from this code. Compare with `crates/gpui/examples/hello_world.rs` at tag `v0.3.0` of `zed-industries/gpui` and adjust |

- [ ] **Step 6: Build release, which proves the shader compiler is found**

```powershell
$t = Measure-Command { cargo build -p app --release 2>&1 | Out-Host }
"release build: $([int]$t.TotalSeconds) s"
(Get-Item .\target\release\app.exe).Length / 1MB
```

Expect: success, and a size in MB to record. Release builds compile shaders with the Windows SDK's `fxc.exe`. If it is not found, set `$env:GPUI_FXC_PATH = 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\fxc.exe'` and repeat. Start `.\target\release\app.exe` once: the window must open with no console window.

- [ ] **Step 7: Format and lint**

```powershell
cargo fmt --all --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
```

Expect: no output from `fmt`, no warnings, and the agent test passing.

- [ ] **Step 8: Write `docs/reference/dev-environment.md`**

Replace the `<…>` values with the times and size measured in steps 5 and 6.

````markdown
# Development environment

How to set up this Windows machine to build the app and the agent.

## What is installed

| Tool | Version | Why |
| --- | --- | --- |
| Visual Studio Build Tools 2022 | 17.14, MSVC 14.44, Windows SDK 10.0.26100 | MSVC libraries, Windows SDK, `fxc.exe` for GPUI's shaders |
| rustup | 1.29 | Installs the toolchain pinned in `rust-toolchain.toml` |
| Rust | 1.100.1 | Pinned; GPUI needs the latest stable Rust |
| Zig | 0.17.1 | Linker for the Linux agent |
| `cargo-zigbuild` | 0.25.0 | Cross-compiles the agent to static musl from Windows |

Install on a new machine:

```powershell
winget install --id Rustlang.Rustup -e --source winget
winget install --id zig.zig -e --source winget
rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy --target x86_64-pc-windows-msvc,x86_64-unknown-linux-musl
cargo install --locked cargo-zigbuild --version 0.25.0
```

Visual Studio Build Tools needs the "Desktop development with C++" workload with a Windows 11 SDK.

## Where things live

- The repo is on a Dev Drive: `D:` is `C:\DevDrives\repos.vhdx`, formatted ReFS.
- The antivirus is Sophos, not Defender, so the Dev Drive's Defender performance mode does not
  speed up builds. To speed them up, ask IT for a Sophos exclusion of `D:\repos\xscode\target`
  and `%USERPROFILE%\.cargo`.
- Windows links with `rust-lld` (`.cargo/config.toml`).

## Build and run

```powershell
cargo run -p app                                      # the GPUI window
cargo zigbuild -p agent --target x86_64-unknown-linux-musl
wsl -d Ubuntu-26.04 -- /mnt/d/repos/xscode/target/x86_64-unknown-linux-musl/debug/agent
```

Always pass `-d Ubuntu-26.04`: the default distro is `docker-desktop`. Never build from `/mnt/d`
inside WSL.

## Measured on 2026-12-15

| Build | Time |
| --- | --- |
| `app`, debug, from clean | <seconds> s |
| `app`, release | <seconds> s |
| `app.exe` release size | <size> MB |
````

- [ ] **Step 9: Commit**

```powershell
git add Cargo.toml Cargo.lock crates/app docs/reference/dev-environment.md
git commit -m "feat(app): open a GPUI window on Windows"
```

---

### Task 4: Crate review

**Files:**
- Create: `scripts/crate-review.ps1`
- Create: `docs/reference/crates.md`
- Modify: `docs/design/XSCode design document.md` (Tech stack rows, only for "replace" verdicts)

**Interfaces:**
- Consumes: nothing from earlier tasks. It can run in parallel with Tasks 2 and 3.
- Produces: `scripts/crate-review.ps1 [-Crates <string[]>] [-OutFile <path>]`, which writes a Markdown table with the columns Crate, Version, Released, Licence, Downloads (90 days), Flags, Verdict; `docs/reference/crates.md`

- [ ] **Step 1: Run the check for two known crates, and watch it fail**

```powershell
pwsh -NoProfile -File scripts/crate-review.ps1 -Crates serde, no-such-crate-xscode
```

Expect: an error that `scripts/crate-review.ps1` does not exist.

- [ ] **Step 2: Create `scripts/crate-review.ps1`**

```powershell
<#
.SYNOPSIS
Checks crates on crates.io for maintenance and licence, as a Markdown table.

.DESCRIPTION
For each crate: the newest stable version, when it was released, its licence and recent
downloads. Flags crates with no release in 12 months, no stable release, or a copyleft
licence. Flagged rows get the verdict REVIEW; the others get keep. Verdicts are edited by
hand afterwards, so re-running with -OutFile overwrites them.
#>
param(
    # Every crate named in the Tech stack section of the design document.
    [string[]]$Crates = @(
        'gpui', 'gpui_platform', 'gpui-component', 'windows', 'windows-sys', 'wry',
        'pulldown-cmark', 'image', 'mimalloc',
        'tokio', 'flume', 'async-channel', 'anyhow', 'thiserror',
        'tracing', 'tracing-subscriber', 'tracing-appender', 'serde', 'serde_json',
        'jsonc-parser', 'rmp-serde', 'redb', 'dunce', 'directories',
        'ropey', 'unicode-segmentation', 'unicode-width', 'encoding_rs', 'chardetng',
        'tree-sitter', 'onig', 'nucleo', 'regex', 'fancy-regex',
        'notify', 'ignore', 'grep-searcher', 'grep-regex', 'trash', 'gix', 'imara-diff',
        'lsp-types', 'async-lsp', 'alacritty_terminal', 'portable-pty',
        'deno_core', 'zip', 'reqwest', 'semver',
        'tokio-vsock', 'russh', 'bollard',
        'rmcp', 'agent-client-protocol',
        'insta', 'proptest', 'divan', 'criterion', 'tracing-tracy', 'dhat', 'velopack',
        'cargo-nextest', 'cargo-deny', 'cargo-zigbuild', 'sccache'
    ),
    # Write the table here instead of to the console.
    [string]$OutFile
)

$ErrorActionPreference = 'Stop'
$headers = @{ 'User-Agent' = 'crate-review script (local, one request per second)' }
$cutoff = (Get-Date).AddMonths(-12)

$rows = foreach ($name in $Crates) {
    # crates.io allows one request per second.
    Start-Sleep -Milliseconds 1100
    try {
        $data = Invoke-RestMethod "https://crates.io/api/v1/crates/$name" -Headers $headers
    } catch {
        [pscustomobject]@{ Crate = $name; Version = '-'; Released = '-'; Licence = '-'; Downloads = '-'; Flags = 'not on crates.io'; Verdict = 'REVIEW' }
        continue
    }
    $crate = $data.crate
    $flags = @()
    $version = $data.versions | Where-Object { $_.num -eq $crate.max_stable_version } | Select-Object -First 1
    if (-not $version) {
        $flags += 'no stable release'
        $version = $data.versions | Where-Object { -not $_.yanked } | Select-Object -First 1
    }
    $released = [datetime]$version.created_at
    if ($released -lt $cutoff) { $flags += 'no release in 12 months' }
    if ($version.license -match 'GPL') { $flags += 'copyleft licence' }
    [pscustomobject]@{
        Crate     = $name
        Version   = $version.num
        Released  = $released.ToString('yyyy-MM-dd')
        Licence   = $version.license
        Downloads = $crate.recent_downloads
        Flags     = $flags -join ', '
        Verdict   = if ($flags) { 'REVIEW' } else { 'keep' }
    }
}

$lines = @(
    '| Crate | Version | Released | Licence | Downloads (90 days) | Flags | Verdict |'
    '| --- | --- | --- | --- | ---: | --- | --- |'
)
$lines += $rows | ForEach-Object {
    "| ``$($_.Crate)`` | $($_.Version) | $($_.Released) | $($_.Licence) | $($_.Downloads) | $($_.Flags) | $($_.Verdict) |"
}

if ($OutFile) {
    Set-Content -Path $OutFile -Value $lines -Encoding utf8
    "Wrote $($rows.Count) crates to $OutFile"
} else {
    $lines
}
```

- [ ] **Step 3: Run the two-crate check again, and watch it pass**

```powershell
pwsh -NoProfile -File scripts/crate-review.ps1 -Crates serde, no-such-crate-xscode
```

Expect: a header, then a `serde` row with a version 1.x, a date in the last 12 months, `MIT OR Apache-2.0`, empty flags and `keep`; then a `no-such-crate-xscode` row with `not on crates.io` and `REVIEW`.

- [ ] **Step 4: Run the full review**

```powershell
pwsh -NoProfile -File scripts/crate-review.ps1 -OutFile $env:TEMP\crate-table.md
Get-Content $env:TEMP\crate-table.md | Select-String 'REVIEW'
```

Expect: about 65 rows in about 75 seconds, and a `REVIEW` row for every crate not released in the last 12 months. Finished, stable crates such as `dunce` often land here; that alone is not a reason to replace them.

- [ ] **Step 5: Decide every `REVIEW` row and write `docs/reference/crates.md`**

For each `REVIEW` row, open its repository and decide:

- **keep**: still the best choice (for example, finished and stable with no open security advisories, or a tool installed from another source).
- **replace with `<crate>`**: unmaintained, archived, or copyleft. Name the replacement, and run the script on it with `-Crates <name>` to check it in turn.

GPL or AGPL in our own dependencies is always "replace" (the design doc's licence rule). LGPL needs a written reason to keep it.

Write the file as below. Paste the table from step 4, with each `REVIEW` changed to its verdict, and fill the notes list with one line per decided row: crate, verdict and reason.

````markdown
# Crate review

Checked on 2026-12-15 with `scripts/crate-review.ps1` against crates.io. Version is the newest
stable release on that day. It is not a pin: `Cargo.lock` pins each crate when a phase first
adds it.

Flags: no release in 12 months, no stable release, copyleft licence. P03 adds `cargo-deny` to
enforce licences across all transitive dependencies; this review covers only the crates we
choose directly.

<table from step 4, with verdicts>

## Decisions on flagged crates

- `<crate>`: <keep | replace with `<crate>`>. <one sentence why>
````

- [ ] **Step 6: Update the design document for every "replace"**

In `docs/design/XSCode design document.md`, under "Tech stack", change the Choice cell of each replaced crate to its replacement and add the reason in Notes. If nothing was replaced, change nothing.

- [ ] **Step 7: Commit**

```powershell
git add scripts/crate-review.ps1 docs/reference/crates.md "docs/design/XSCode design document.md"
git commit -m "docs: review Tech stack crates for maintenance and licence"
```

---

## Done when

- `target\debug\app.exe` opens a GPUI window on Windows (Task 3 step 5).
- The agent, built on Windows for `x86_64-unknown-linux-musl`, prints `agent 0.0.0 on linux x86_64` in `Ubuntu-26.04` and is statically linked (Task 2 step 8).
- `cargo fmt --all --check`, `cargo clippy --workspace -- -D warnings` and `cargo test --workspace` are clean.
- `docs/reference/crates.md` has a verdict for every crate.

Then merge `build/p02-dev-environment` into `main` (ask first; that is the `git-workflow` rule).

## Not in this phase

- Library crates, rustfmt and clippy configuration, `cargo-deny`, CI (P03)
- `sccache` and `cargo-nextest`: optional, add when build or test times call for them
- The "deploy agent" command that copies the agent into WSL (P28)
- A second clone inside WSL: only when agent work needs Linux-native testing
- Debuggers and profilers (Visual Studio is installed; RemedyBG, PIX, RenderDoc when needed)
