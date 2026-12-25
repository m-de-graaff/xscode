<div align="center">

<img src="docs/images/logo.svg" alt="" width="96">

# XSCode

A native code editor for Windows, written from scratch in Rust, that looks and behaves like VS Code without Electron.

[![CI](https://github.com/m-de-graaff/xscode/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/m-de-graaff/xscode/actions/workflows/ci.yml)

[Status](#status) · [Build and run](#build-and-run) · [Performance](#performance) · [Architecture](#architecture) · [Roadmap](#roadmap) · [Development](#development)

<img src="docs/images/editor.png" alt="The XSCode window with a Rust file in its syntax colors. The activity bar, side bar, panel and status bar are still empty." width="900">

</div>

XSCode is for people who like how VS Code works but not what it costs to keep open. The plan is
one native process on the GPU-rendered [GPUI](https://github.com/zed-industries/zed) framework,
with VS Code's layout, keybindings, `settings.json` keys and, later, its extensions. Projects in
WSL are the main use case: a small Linux agent works next to the code while the Windows app
only draws.

## Status

> [!WARNING]
> XSCode has no language servers, terminal or Git yet, and WSL support has only begun. There are no releases.

**Works today**

- A window with VS Code's layout and sizes, which reopens where you closed it
- Opening and saving a file, in the encoding and with the line endings it had
- Scrolling with the wheel, the touchpad and draggable scrollbars
- Editing with VS Code's keys and mouse: several cursors, rectangles, words, clipboard, undo
- VS Code's `settings.json` and `keybindings.json` for what is built so far (Ctrl+, and Ctrl+K Ctrl+S open them)
- Find and replace in the file with VS Code's widget and keys (Ctrl+F, Ctrl+H), with regular expressions, case, whole word and Find in Selection
- Word wrap as in VS Code (`editor.wordWrap`, `wordWrapColumn`, `wrappingIndent`, `wordBreak`, `wrappingStrategy`, Alt+Z), and files of 100 MB that open, scroll and search without stalling
- Auto-save (`files.autoSave`, `files.autoSaveDelay`) and hot exit (`files.hotExit`): unsaved text is kept when the window closes or the app is killed, and comes back at the next start
- Syntax colors for Rust, TypeScript, JavaScript and JSON, from tree-sitter, parsed in the background while you type
- XSCode's own colors, or a VS Code color theme (`workbench.colorTheme`): the built-in ones, and those of `.vsix` files in the `extensions` folder
- Folding by syntax (Rust, TypeScript, JavaScript, JSON) or by indentation, with VS Code's commands, keys and gutter, and indent guides
- Bracket pair colors, matching brackets and bracket pair guides as in VS Code, with Go to Bracket, Select to Bracket and Remove Brackets
- Sticky scroll as in VS Code: the lines of the scopes you are in stay at the top, from the outline in Rust, TypeScript, JavaScript and JSON, and from folding or indentation elsewhere
- File icon themes (`workbench.iconTheme`): XSCode's Lucide icons, vscode-icons, or a theme from a `.vsix`, in a tab for the open file and an explorer of its folder
- VS Code's Modern layout: an activity bar, a side bar and a bottom panel that hide, move and resize (Ctrl+B, Ctrl+J), and keep their sizes across restarts; a status bar with the cursor, indentation, encoding, line endings and language, each opening a picker, and Go to Line (Ctrl+G)
- Folders: open one (Ctrl+K Ctrl+O) and the explorer shows it as VS Code does, with its sort orders, `files.exclude`, file nesting and compact folders, and changes other programs make within a second; new, rename, delete, cut, copy, paste, drag and drop, undo, a context menu and find in the tree; settings, state and backups kept per folder
- Editor tabs, preview tabs, groups and splits; the command palette and Go to File (Ctrl+Shift+P, Ctrl+P); search and replace across files (Ctrl+Shift+F); notifications; zen mode
- Markdown previews beside the text or in its tab (Ctrl+K V, Ctrl+Shift+V), scrolling together, with README HTML, images, links and VS Code's settings; and image files, with zoom and copy
- Folders and files in WSL, by their Windows path (`\\wsl.localhost\<distro>\home\me\project`): a small Linux agent reads, writes and watches them inside the distro. Search still goes through Windows

**Next:** search inside WSL, and opening a distro's folder from a list. See the [roadmap](#roadmap).

## Build and run

XSCode is built and tested on Windows 11. You need:

- [rustup](https://rustup.rs), which installs the Rust version pinned in `rust-toolchain.toml`
- [Visual Studio Build Tools 2022](https://visualstudio.microsoft.com/downloads/) with the
  "Desktop development with C++" workload and a Windows 11 SDK

```powershell
git clone https://github.com/m-de-graaff/xscode.git
cd xscode
cargo run --release -p app -- README.md
```

The first build takes a few minutes. It also builds the agent for Linux, which needs nothing more. Leave out the file name to open an empty window.

| Argument | What it does |
| --- | --- |
| `<file>` | Opens this file, or a new one with this name. A folder opens as the workspace. In a WSL distro, a name without a `.` is a folder |
| `--user-data-dir <dir>` | Keeps the app's state and settings in `<dir>` instead of `%LOCALAPPDATA%\xscode` |
| `--check-wsl <distro>` | Installs and starts the agent in a WSL distro, prints what it says, uses a few files in its `/tmp`, and stops, without a window. A release build has no console: add `2>&1 \| Out-Host` to see it |

If linking fails with `could not open 'msvcrt.lib'`, see the fix in
[the development environment guide](docs/reference/dev-environment.md#linking-fails-with-could-not-open-msvcrtlib).

## Performance

The targets, against VS Code with only its built-in extensions and the WSL extension, on the
same project: at most 25 % of its idle memory and idle CPU, and at most 50 % of its startup time.

Measured with this repo open and one source file showing:

| | VS Code 1.150.0 | Target | XSCode today |
| --- | ---: | ---: | ---: |
| Startup to window | 7728 ms | ≤ 3860 ms | 139 ms |
| Idle memory | 1118 MiB | ≤ 279 MiB | 58 MiB |
| Idle CPU, % of one core | 2.39 | ≤ 0.59 | 0.03 |

**This is not a like-for-like comparison.** XSCode does very little of what VS Code does, so its
numbers will rise as features land. With a 100 MB file open: 794 ms to the window, 177 MiB idle. The table shows how much room is left. The VS Code figures
are also rough: they come from a shortened run with other programs open.

Scrolling through 10,000 lines at 60 Hz had a median frame of 16.6 ms, with 0 of 601 frames late.

The harness is in [`crates/bench`](crates/bench). [Benchmarks](docs/reference/benchmarks.md)
explains the method, and the [design document](docs/design/XSCode%20design%20document.md#baselines-and-targets)
has the results for all three test projects.

## Architecture

This is the design. Today the app has the workbench and the editor, on local files and on those in WSL; search in the agent, git, terminals and language servers are to come.

```mermaid
flowchart LR
  subgraph WIN["Windows: one app process"]
    UI["ui + workbench<br/>GPUI"] --> CORE["editor, buffer, syntax, lsp"]
    CORE --> BT["Backend trait"]
    BT --> LB["LocalBackend"]
    BT --> RB["RemoteBackend"]
  end
  subgraph WSL["WSL distro"]
    AG["agent<br/>files, search, git, PTY"] --> LS["language servers, shells"]
  end
  RB -- "messages over stdio" --> AG
```

- **Local and remote share one path.** Files, search, git, terminals and language servers all go
  through the `Backend` trait, so WSL is not an add-on.
- **WSL files are never read through `\\wsl$`.** The agent reads, searches and watches them inside
  the distro, and only results cross to Windows.
- **Only `ui` depends on GPUI.** CI checks this. Everything below the UI builds and is tested on
  Linux too, because the agent will use the same crates.
- **VS Code is the reference, not the code base.** Behaviour is checked against the source and
  release of one pinned version, [1.150.0](docs/reference/vscode.md), and its tests are ported
  where they exist.

### Crates

| Crate | Job | State |
| --- | --- | --- |
| [`app`](crates/app) | The Windows program | Working |
| [`ui`](crates/ui) | Window, drawing and input, on GPUI | Working |
| [`editor`](crates/editor) | Cursors, typing, clipboard, find and replace, word wrap, settings, layout and scrolling rules | Working |
| [`buffer`](crates/buffer) | Text in a rope, edits, undo and redo | Working |
| [`encoding`](crates/encoding) | Bytes of a file to text and back, and guessing the encoding | Working |
| [`markdown`](crates/markdown) | Markdown and its HTML to the blocks of a preview | Working |
| [`backend`](crates/backend) | Reading and writing files; later everything that touches a project, local or remote | Files, here and in WSL |
| [`settings`](crates/settings) | `settings.json`, `keybindings.json` and VS Code's default keys | Working |
| [`state`](crates/state) | What is kept between runs, such as the window's place | Working |
| [`syntax`](crates/syntax) | tree-sitter parsing and highlighting, and TextMate scopes for each token | Rust, TypeScript, JavaScript, JSON |
| [`theme`](crates/theme) | VS Code color themes from the built-in set, `.vsix` files and extension folders, and their token colors | Working |
| [`bench`](crates/bench) | Measures startup, memory and CPU of XSCode and VS Code | Working |
| [`agent`](crates/agent) | The Linux program that runs inside WSL. The app carries it and installs it | Files and watching; search is next |
| `workbench`, `search`, `git`, `lsp`, `terminal`, `fuzzy`, `exthost`, `ai` | See the [design document](docs/design/XSCode%20design%20document.md#crates) | Empty |

[`vendor/gpui_platform_windows`](vendor/gpui_platform_windows) is GPUI's Windows backend with two
patches: it stops redrawing idle windows on every screen refresh, and a window reopened on a
screen with another scale keeps its size. [PATCHES.md](vendor/gpui_platform_windows/PATCHES.md)
has the details.

## Roadmap

| | Milestone | State |
| --- | --- | --- |
| M0 | Setup, CI and VS Code baselines | Done |
| M1 | Foundation: editing, files, settings, find and replace, auto-save | Done: 9 of 9 phases |
| M2 | Syntax highlighting, folding, VS Code color and icon themes | Done |
| M3 | Workbench: explorer, tabs, splits, command palette, search | Done |
| M4 | WSL agent | In progress: 3 of 8 phases done |
| M5 | Language servers, after which it should be usable every day | |
| M6 | Terminal | |
| M7 | Git | |
| M8 | VS Code extensions from [Open VSX](https://open-vsx.org) | |
| M9 | SSH and dev containers | |
| M10 | AI, still to be designed | |

Each milestone is split into phases of one to three weeks, listed with their "done when" in the
[design document](docs/design/XSCode%20design%20document.md#detailed-phases).

Not planned: a debugger, notebooks, Live Share, Settings Sync, a minimap, macOS support, and
Microsoft's marketplace, whose licence does not allow other editors.
[The full list](docs/design/XSCode%20design%20document.md#out-of-scope) is in the design document.

## Development

Run these before pushing. CI runs the same checks, and `main` only takes changes through a pull
request.

```powershell
cargo fmt --all --check
pwsh -NoProfile -File scripts/check-gpui-boundary.ps1
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check bans licenses sources
```

| Read | For |
| --- | --- |
| [Design document](docs/design/XSCode%20design%20document.md) | Goals, scope, decisions, phases and open questions |
| [Development environment](docs/reference/dev-environment.md) | Tools, building the Linux agent, CI and known problems |
| [Benchmarks](docs/reference/benchmarks.md) | Measuring startup, memory, CPU and scrolling |
| [VS Code reference](docs/reference/vscode.md) | The pinned version and how to get its source |
| [Crate review](docs/reference/crates.md) | Why each dependency was chosen |
| [Phase plans](docs/plans) | What each phase built, and what changed along the way |

## Licence

XSCode has no licence yet, so you may read the code here but have no permission to reuse it.
Third-party parts keep their own licences: code and tests ported from
[VS Code](https://github.com/microsoft/vscode) (MIT), the patched GPUI backend
([Apache-2.0](vendor/gpui_platform_windows/LICENSE-APACHE)), the
[Lucide](https://lucide.dev) icons ([licence](crates/ui/icons/LICENSE-LUCIDE), and [in the icon theme](crates/theme/icon-themes/lucide/LICENSE)) and the [vscode-icons](https://github.com/vscode-icons/vscode-icons) theme (MIT, in `crates/theme/icon-themes/vscode-icons.vsix`).

XSCode is not affiliated with Microsoft. Visual Studio Code is a Microsoft product.
