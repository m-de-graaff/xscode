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
cargo zigbuild -p agent --target x86_64-unknown-linux-musl
wsl -d Ubuntu-26.04 -- /mnt/d/repos/xscode/target/x86_64-unknown-linux-musl/debug/agent
```

Always pass `-d Ubuntu-26.04`: the default distro is `docker-desktop`. Never build from `/mnt/d`
inside WSL.

## Measured on 2026-12-15

| Build | Time |
| --- | --- |
| `app`, debug, from clean | 157 s |
| `app`, release | 185 s |
| `app.exe` release size | 11.6 MB |
