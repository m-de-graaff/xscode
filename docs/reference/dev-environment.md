# Development environment

How to set up this Windows machine to build the app and the agent.

## What is installed

| Tool | Version | Why |
| --- | --- | --- |
| Visual Studio Build Tools 2022 | 17.14, MSVC 14.44, Windows SDK 10.0.26100 | MSVC libraries, Windows SDK, `fxc.exe` for GPUI's shaders |
| rustup | 1.29 | Installs the toolchain pinned in `rust-toolchain.toml` |
| Rust | 1.100.1 | Pinned; GPUI needs the latest stable Rust |
| `cargo-deny` | 0.22.2 | Licence, source and advisory checks (`deny.toml`); same version as CI |

Install on a new machine:

```powershell
winget install --id Rustlang.Rustup -e --source winget
rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy --target x86_64-pc-windows-msvc,x86_64-unknown-linux-musl
cargo install --locked cargo-deny --version 0.22.2
```

Visual Studio Build Tools needs the "Desktop development with C++" workload with a Windows 11 SDK.

## Linking fails with "could not open 'msvcrt.lib'"

rustc uses the newest Visual Studio it finds. This machine also has Visual Studio Professional
2026, whose MSVC 14.52 has only the `onecore` libraries and no desktop x64 libraries, so every
link fails with `could not open 'msvcrt.lib'` (with `rust-lld` and with `link.exe` alike).

The fix is to add the x64 libraries to Visual Studio 2026, once, from an elevated prompt (or in
Visual Studio Installer: Modify, Individual components, "MSVC Build Tools for x64/x86 (Latest)"):

```powershell
& "C:\Program Files (x86)\Microsoft Visual Studio\Installer\setup.exe" modify --installPath "C:\Program Files\Microsoft Visual Studio\18\Professional" --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --passive
```

Until then, build from a Visual Studio 2022 developer shell, which sets `LIB` to Build Tools
2022's libraries:

```powershell
Import-Module 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\Tools\Microsoft.VisualStudio.DevShell.dll'
Enter-VsDevShell -VsInstallPath 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools' -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64'
```

## Where things live

- The repo is on a Dev Drive: `D:` is `C:\DevDrives\repos.vhdx`, formatted ReFS.
- The antivirus is Sophos, not Defender, so the Dev Drive's Defender performance mode does not
  speed up builds. To speed them up, ask IT for a Sophos exclusion of `D:\repos\xscode\target`
  and `%USERPROFILE%\.cargo`.
- Windows links with `rust-lld` (`.cargo/config.toml`).

## Build and run

```powershell
cargo run -p app                                      # the GPUI window
cargo build -p agent --target x86_64-unknown-linux-musl   # the agent alone
scripts/test-linux.ps1 -Distro Ubuntu-24.04 -Package agent   # its Linux tests, in a distro
scripts/check-wsl-agent.ps1                           # install, upgrade and use it in a new distro
```

`app` builds the agent too, as a release, and carries it. Rust's own `rust-lld` and musl link it, so
it needs no Zig or C compiler. A crate that builds C code would, so the agent has none. Name the
distro with `-d` or `-Distro`; the default one may be `docker-desktop`. Never build from `/mnt/d` inside
WSL.

Benchmarks (startup, idle memory and CPU, against VS Code) are in `docs/reference/benchmarks.md`.

## Checks and CI

Run these before pushing; CI runs the same commands (`.github/workflows/ci.yml`):

```powershell
cargo fmt --all --check
pwsh -NoProfile -File scripts/check-gpui-boundary.ps1
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check bans licenses sources
```

| Job | Runner | What it checks | Blocks a merge | Uncached time |
| --- | --- | --- | --- | --- |
| `fmt` | `ubuntu-26.04` | Formatting; only `ui` depends on GPUI | Yes | under 1 min |
| `linux` | `ubuntu-26.04` | Clippy and tests for the UI-free crates; the musl agent builds, runs and is static | Yes | under 1 min |
| `windows` | `windows-2025-vs2026` | Clippy and tests for the whole workspace | Yes | 6 min |
| `deny` | `ubuntu-26.04` | Licences, duplicate and wildcard bans, sources | Yes | under 1 min |
| `advisories` | `ubuntu-26.04` | Known vulnerabilities, unmaintained direct dependencies | No | under 1 min |

`main` has a ruleset (`gh api repos/m-de-graaff/xscode/rulesets`): `fmt`, `linux`, `windows` and
`deny` must pass on a commit before it reaches `main`, so every change goes through a PR. Force-pushes
to `main` and deleting it are blocked.

`advisories` does not block because the advisory database changes without any change of ours.
When it is red, upgrade the crate, or add an `ignore` entry with a reason to `deny.toml`.

Actions are pinned to commit SHAs. To upgrade one, look up the new tag's SHA with
`gh api repos/<owner>/<repo>/commits/<tag> --jq .sha` and update the SHA and the comment together.

Flaky tests: a test that fails intermittently is marked `#[ignore = "flaky: <link to issue>"]`
within a day and fixed or deleted within two weeks. Never add retries to a job.

## Measured on 2026-12-15

| Build | Time |
| --- | --- |
| `app`, debug, from clean | 157 s |
| `app`, release | 185 s |
| `app.exe` release size | 11.6 MB |
