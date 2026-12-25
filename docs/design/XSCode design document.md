# Native code editor — design document

Dec 14, 2026 · @Mark

## Summary

A native, single-binary code editor written from scratch in Rust that keeps the VS Code look, behaviour and extension ecosystem I actually use, with a fraction of the memory and CPU, first-class WSL support and an AI layer built in. A pinned checkout of VS Code (Code-OSS) is the reference for how each feature should look and behave. It is not the code base.

### Goals

- **One application.** Everything I write ships as one native Windows binary. No Electron, no web UI, no Node process per window.
- **Low footprint.** Idle memory and CPU far below VS Code with the same project open. Targets are in Baselines and targets, measured in P04.
- **VS Code parity for the features I use.** Same keybindings, same layout, same themes, same `settings.json` keys. The feature scope is the selected list below.
- **VS Code extensions keep working** through an in-process extension runtime, installed from Open VSX.
- **The best WSL experience of any editor.** Code lives in WSL; the editor feels local.
- **AI-native**, like Cursor. That design comes in a later revision.

### Non-goals

- Being a 1:1 clone of every VS Code feature. Anything not in scope is left out, not stubbed.
- Debugging (DAP), notebooks, Live Share, Settings Sync, localization and screen-reader support in v1.
- macOS. The design keeps it possible (GPUI runs there), but Windows is the only target for now.
- Using Microsoft's marketplace or Microsoft-only extensions (Pylance, C/C++, Remote-\*), which their licences forbid outside VS Code.

## Decisions so far

The editor is built from the ground up. VS Code is used only as the reference for how each part looks and works, and each part is rebuilt natively, optimised for this design.

| Option | What it means | Verdict |
| --- | --- | --- |
| Fork Code-OSS and strip it (the Cursor/Windsurf approach) | Fastest route with full compatibility, but still Electron and Chromium | Rejected: misses the main goal of a low footprint |
| Fork [rscode](https://github.com/rokartur/rscode) (Apache-2.0 Rust/GPUI port of VS Code) | About 93% ported, extension host on Bun, but Windows barely started and no remote support | Rejected as a base; kept as a second reference |
| Port VS Code incrementally, part by part, into the existing app | Chromium keeps running until the whole UI is native, so there is no memory win along the way | Rejected |
| **Greenfield native app, VS Code as reference** | Full control over architecture, memory and WSL design | **Chosen** |

### Ground rules

- **Reference, not source.** VS Code is pinned to tag 1.150.0: its source is checked out for reading, and the matching release runs side by side (see `docs/reference/vscode.md`). Code-OSS is built from source only when a debugger or upstream's own tests are needed. Each module names the upstream files it follows in its header.
- **Port the tests.** VS Code's text-buffer, cursor, word-wrap, diff and fuzzy-matching tests become a conformance suite.
- **Licences.** Code-OSS is MIT: porting logic and tests is fine with its notice kept. rscode is Apache-2.0: code may be borrowed with notice. Zed's editor is GPL-3: read for ideas only, never copied. GPUI itself is Apache-2.0.
- **No VS Code branding.** No "Visual Studio Code" name or icons. Extensions come from Open VSX.
- **Name.** Not chosen yet.

## Feature scope

Scope is the list picked from VS Code's common features, plus five small features the picked ones depend on or that are used daily without being noticed. Everything else is out.

### In scope (picked)

- **Editor core:** find and replace in file, syntax highlighting, code folding, bracket matching and colorization, indentation guides, sticky scroll, word wrap, format on save, auto-save, inline diff gutter
- **Language intelligence (LSP):** autocomplete, hover info, code actions and quick fix, Problems panel, inlay hints, semantic highlighting, call and type hierarchy
- **Workbench:** file explorer, tabs, split editors, quick open (Ctrl+P), command palette, global search, settings JSON, color themes, icon themes, notifications, zen mode
- **Source control:** Git panel (stage, commit), diff editor, 3-way merge editor, inline blame, timeline and local history, branch picker
- **Terminal:** integrated terminal, split terminals, shell integration
- **Remote:** WSL (top priority), SSH, dev containers, tunnels (see Other remotes for the replacement)
- **Extensions:** extension runtime, Open VSX marketplace, webview panels, Testing panel
- **Previews:** Markdown preview, image preview

### Recommended additions (confirm or drop)

- **Go to definition and find references** (F12 / Shift+F12). Call hierarchy was picked without them; likely an oversight.
- **Rename symbol** (F2).
- **Multi-cursor and column select.**
- **Status bar.** The branch picker, error count and the remote indicator ("WSL: Ubuntu") live there.
- **Snippets.** Extensions contribute them and the code is small.

### Out of scope

Minimap, breadcrumbs, Emmet, Vim mode, outline view, Settings UI, keybindings editor, multi-root workspaces, profiles, Settings Sync, tasks (`tasks.json`), debugger (DAP, breakpoints, debug console, `launch.json`), custom editors, Jupyter notebooks, Live Share, hex editor, accessibility / screen-reader support, localization.

## Architecture overview

One native Windows process holds everything I write; a small agent inside each WSL distro does the file, search, git, terminal and language-server work next to the code. The only other processes are ones that can't be avoided: language servers, shells, and WebView2 while a webview is open.

**One app draws; the agent works next to the code**

```mermaid
flowchart TB
  subgraph WIN["Windows · one app process"]
    direction TB
    UI["ui · GPUI<br/>rendering and input"]
    WB["workbench<br/>tabs, search, palette"]
    ED["editor + syntax<br/>rope, tree-sitter"]
    AI["ai<br/>design pending"]
    LSP["lsp client"]
    EXU["exthost · V8<br/>UI extensions"]
    ST["local state<br/>backups, history"]
    SET["settings<br/>settings.json, keys"]
    BT["Backend trait<br/>files · watch · search · git · processes · PTY · language servers · extensions"]
    LB["LocalBackend<br/>local folders, in-process"]
    RB["RemoteBackend<br/>WSL, SSH, containers"]
    BT --> LB
    BT --> RB
  end
  subgraph WSL["WSL distro"]
    subgraph AG["agent · one static Linux binary"]
      F["files + watch<br/>inotify on ext4"]
      SG["search + git<br/>ripgrep, gix"]
      PTY["pty<br/>login shell"]
      EXW["exthost · V8<br/>workspace extensions"]
    end
    LS["language servers<br/>tsserver, rust-analyzer"]
    SH["shells<br/>bash, zsh, fish"]
    AG -- spawns --> LS
    AG -- spawns --> SH
  end
  RB -- "framed messages over stdio, later vsock" --> AG
```

Everything above the Backend trait is identical for local and remote work. `LocalBackend` calls the same core crates in-process; `RemoteBackend` sends the same calls to the agent.

### Crates

| Crate | Job | Built on | Runs in |
| --- | --- | --- | --- |
| `ui` | Window, rendering, input, layout | GPUI | App |
| `workbench` | Explorer, tabs, splits, palette, panels, status bar | `ui` | App |
| `buffer` / `editor` | Text storage, edits, undo, cursors, find, wrap | `ropey` | App |
| `encoding` | Bytes of a file to text and back | `encoding_rs`, `chardetng` | App |
| `markdown` | Markdown and its HTML to the blocks of a preview | `pulldown-cmark`, `html5ever` | App |
| `settings` | `settings.json`, `keybindings.json`, VS Code's default keys, the command for a key | `jsonc-parser` | App |
| `syntax` / `theme` | Highlighting, folding, brackets, sticky scroll, themes | tree-sitter | App |
| `lsp` | LSP client and built-in server configs | `lsp-types` | App (servers spawn via Backend) |
| `search` | Text and file search | ripgrep crates (`grep-searcher`, `ignore`) | App and agent |
| `git` | Status, diff, blame, log, branches | `gix` | App and agent |
| `terminal` | Terminal emulator and PTY | `alacritty_terminal` or libghostty-vt, ConPTY | App and agent |
| `fuzzy` | Quick open and command palette matching | `nucleo` | App |
| `exthost` | VS Code extension runtime and `vscode` API | `deno_core` (V8) | App and agent |
| `backend` | The Backend trait, protocol, Local and Remote implementations | tokio | App and agent |
| `state` | App state kept between runs: window placement (P05); later recent projects and the local history index | `redb` | App |
| `agent` | The Linux binary | all core crates | WSL, SSH, containers |
| `ai` | AI layer | to be designed | App |

## Backend abstraction

Every operation that touches the workspace goes through one `Backend` trait, from the first commit. That way local folders, WSL, SSH and containers share one code path, and remote is never retrofitted. Every editor that added remote later ended up with two code paths.

### What the trait covers

- **Files:** stat, read, write, rename, delete, list, with streaming for large files
- **Watching:** subscribe to a folder and receive batched change events
- **Search:** text search and file-name search, results streamed back
- **Git:** status, diff against `HEAD`, blame, log, branches, stage, commit
- **Processes:** spawn a process, or a PTY for the terminal, with stdin/stdout streams, resize and kill
- **Language servers:** start a server with an environment and working directory, and carry its JSON-RPC stream
- **Extension runtime:** run the extensions that must live next to the code (see Extensions)
- **Environment:** the resolved login-shell environment, home folder, OS and path style

### Implementations

| Backend | Where the work runs | Transport |
| --- | --- | --- |
| `LocalBackend` | In the app process, calling the crates directly | Function calls |
| `RemoteBackend` (WSL) | In the agent inside the distro | stdio through `wsl.exe` first, Hyper-V socket (AF\_VSOCK) later |
| `RemoteBackend` (SSH) | In the agent on the remote host | SSH channel |
| `RemoteBackend` (container) | In the agent inside the container | `docker exec` stdio |

### Rules

- The UI never knows which backend it is talking to. No `if wsl` in UI code.
- All calls are async and cancellable. The UI thread never waits on a backend.
- One message protocol for every remote transport: length-prefixed binary frames of MessagePack, with request ids, streaming responses and cancellation.
- **The protocol, as built in P27** (`crates/backend/src/protocol`): a frame has a header of 13 bytes (size, kind, request id) and up to 1 GiB of MessagePack with field names, so a field can be added without a new version. A request is a Rust type with the name of its method; its answer is any number of items, then a reply or an error. Dropping the answer cancels the request in the agent. A request that the agent does not know or that panics ends alone, not the connection. The agent stops making items while the connection is behind. A frame is not cut up, so a large one holds up the others: large files are read and written in parts (P29).
- The protocol is versioned. App and agent check versions in the handshake, and the app upgrades the agent when they differ. Another version of the protocol is refused by both sides; another version of the program is only told, for the upgrade (P28).
- Calls are added to the trait in the phase that first uses them. P09 has `read` and `write` for whole files. They return boxed futures, so the trait needs no async runtime; `LocalBackend` does its work on the thread that polls them.

## WSL support

WSL is the primary way of working, not an add-on: the code lives in the distro, a small agent does the work there, and the Windows app only draws. The hard rule is that **no hot path ever goes through `\\wsl$`**. File reads, search, git and watching over 9P are what make other editors slow on WSL.

### The agent

- One static Linux binary (`x86_64-unknown-linux-musl`, a few MB), built from the same crates as the app: `search`, `git`, `lsp` process handling, PTY, file watching, `exthost`.
- Installed by the app on first connect to `~/.xscode-server/<version>-<hash>/agent` and replaced automatically when the app updates. Old versions are cleaned up.
- Started with `wsl.exe -d <distro> --cd ~ --exec /bin/sh -c <script>`. One agent per distro, shared by all windows on that distro.
- **The agent, as built in P28** (`crates/backend/src/remote.rs`, `crates/agent`): `app.exe` carries the agent, about 1 MB, which its build script builds. The hash is that of the program, so an app only ever meets the agent it carries, and an upgrade is an agent that is not there yet. The script starts the agent or says that it is missing or has the wrong size; the app then sends it over standard input, and it gets its name only when it is whole. Installations take turns, with `flock`. A new distro takes one to three seconds, and one that has the agent 0.1 to 0.2 s. Errors of `wsl.exe` and the shell are shown in their own words. Sharing one agent between windows comes with the windows on a distro (P31).
- **Remote files and watching, as built in P29** (`crates/backend/src/remote/`, `places.rs`, `wsl.rs`, `watch/`): the app writes a path in a distro as Windows does, `\\wsl.localhost\<distro>\home\me`, and only `Places`, the backend of the window, looks at it: it gives the call to `LocalBackend` or to the `RemoteBackend` of that distro. So the UI does not know where a file is. `RemoteBackend` connects at the first call, and again at the next call after the connection was closed. Its calls are those of `Backend`; the agent answers them with a `LocalBackend` of its own. Files go in parts of 256 KB. Names that Windows does not allow are shown as WSL shows them. What goes from one place to another is read here and written there. There is no recycle bin in a distro, so delete asks whether it is for good, as VS Code does. On Linux each folder is watched by itself, without those whose content is excluded, by `files.watcherExclude` or because it is in a package of `node_modules` or a folder of `target`. At the limit of the system the rest is still watched, and VS Code's warning shows. Search still reads through `\\wsl.localhost` until P30.
- Transport: stdio through `wsl.exe` first. Later, Hyper-V sockets (AF\_VSOCK), a direct host-to-VM socket that doesn't depend on WSL networking mode.

### Features that make it feel local

| Area | Design |
| --- | --- |
| Opening | Distro picker and "Open WSL folder" on the welcome screen. Recent projects remember distro and folder. |
| CLI | A shim inside WSL (`<app> .`) that uses WSL interop to tell the Windows app to open that folder, like `code .` |
| File watching | Native inotify in the agent. Exclude `node_modules`, `target` and `.git/objects` by default. Warn and degrade gracefully at the `max_user_watches` limit. |
| Search and git | Run in the agent on ext4 (ripgrep crates, `gix`). Only results cross to Windows. |
| Paths | Two-way translation between `\\wsl.localhost\<distro>\…` and `/home/…`. Paths in terminal output and stack traces are clickable both ways. |
| Terminal | The distro's login shell on a real Linux PTY in the agent. Shell integration through VS Code's OSC 633 sequences. |
| Environment | Resolve the login-shell environment (nvm, cargo, pyenv, PATH) once and pass it to language servers and tasks. This is the #1 cause of "my LSP can't find node". |
| Git credentials | Bridge to Windows Git Credential Manager, so push and pull don't ask for a login inside WSL. |
| Ports | Detect listening ports (watch `/proc/net/tcp`), show a notification, open in the Windows browser. Handle both NAT and mirrored networking mode. |
| Resilience | Survive `wsl --shutdown`, sleep/resume and VM restarts: reconnect, re-sync open buffers, keep hot-exit backups of unsaved edits on the Windows side. |
| Explorer integration | Dragging files in from Windows Explorer streams the copy through the agent. "Reveal in Explorer" opens the `\\wsl.localhost` path. |
| Multi-distro | One agent per distro. A status-bar item shows which distro a window is in. |
| Docker | Dev containers run the same agent through `docker exec`, using Docker inside WSL. |
| Extensions | Workspace extensions (language servers, linters, git tooling) run in the agent's extension runtime. UI extensions (themes, keymaps) run on Windows. VS Code's `extensionKind` decides which is which. |

## Subsystem designs

Each subsystem is its own crate with no UI dependency, so it is testable without a window and reusable in the agent. Only the `ui` crate depends on GPUI.

### Editor core (`buffer`, `editor`)

- **Text storage:** a rope (`ropey`), with edits as transactions for undo/redo and multi-cursor. Mixed line endings are kept, unlike in VS Code, so saving changes only the edited lines. New lines get the ending that most lines have.
- **Positions:** chars internally; lines and columns start at 1, as in VS Code. Converted to UTF-16 only at the LSP and extension boundaries, the way rscode does it.
- **Large files:** open a 100 MB file without stalling. Highlighting and folding are done lazily for visible ranges.
- **Drawing:** only the lines in view are shaped and painted. Scroll positions are `f64`, because `f32` skips pixels in files of about a million lines. P07 scrolled 10,000 lines at 60 Hz with a median frame of 16.6 ms and 0 of 601 frames late.
- **Cursors:** one `Editor` per open file owns the text, the settings and all cursors, and has a method per command. It needs no window. Every command is one undo step for all cursors together.
- **Files:** a file keeps its encoding, byte order mark and line endings. The encoding is guessed when the bytes are not UTF-8, and a guess only counts if it gives the same bytes back. Saving never replaces a character without asking.
- **Features:** find/replace (regex, case, whole word, in selection), word wrap, auto-save (delay, focus change), format on save (via LSP or an extension formatter), inline diff gutter (from `git`).
- **Reference:** port VS Code's text-buffer, cursor and word-wrap tests.

### Syntax and looks (`syntax`, `theme`)

- **Highlighting:** tree-sitter, incremental, on a background thread. Semantic tokens from LSP are layered on top.
- **Highlighting, as built in P14:** the grammar crates' own highlight queries, the last matching pattern winning as in `tree-sitter-highlight`; only the lines in view are highlighted, when drawn, and each line only up to 20,000 chars (`editor.maxTokenizationLineLength`). Typing into 5,000 lines costs the UI thread under 4 ms a keystroke; a parse takes under 50 ms, so the colors are at most one keystroke behind.
- **Themes:** load VS Code color themes and icon themes directly from `.vsix` files or Open VSX. Themes are TextMate-scope based, so tree-sitter captures are mapped to TextMate scopes.
- **Themes, as built in P15:** the app is drawn in its own palette (`crates/ui/src/colors.rs`) unless `workbench.colorTheme` names a VS Code theme: one of VS Code's ten built-in themes, or one from a `.vsix` file or extension folder in `<user data>/extensions`, read as VS Code reads them (includes, VS Code's default for each color a theme leaves out). Token colors come from a port of vscode-textmate's theme matching; the palette's `SYNTAX_*` colors are matched to scopes the same way. Captures become TextMate scopes from their names, the text of keywords and operators, and patterns of our own around each grammar's query. On VS Code's colorize test files, 91 % to 100 % of the chars have VS Code's color in Dark 2026.
- **Folding, brackets, indent guides, sticky scroll:** all derived from the tree-sitter tree, with indentation-based fallbacks for languages without a grammar.
- **Folding and indent guides, as built in P16:** folding queries of our own for each grammar, comments and imports included, and VS Code's ranges by indentation for other files; VS Code's folding model, commands, keys and chevrons, ported; the ranges are found on a background thread 200 ms after a change, and move with the edits until then. Indent guides and the active guide as VS Code draws them. `editor.wrappingStrategy` `advanced` measures each char in the font and keeps VS Code's monospace break rules.
- **Brackets, as built in P17:** each language's brackets as VS Code's language configurations have them, found in the text and dropped inside the strings, comments and regular expressions of the tree; VS Code's pairing, levels, colors, bracket matching commands and bracket pair guides, ported; the pairs are found on a background thread after each parse and move with the edits until then. Auto-closing, surrounding and the other language configuration rules come in a phase of their own.
- **Sticky scroll, as built in P18:** the scopes come from the outline of the tree, made as TypeScript's navigation tree, rust-analyzer's file structure and the JSON language service make theirs, else from the foldable ranges of the tree, else from the indentation, as `editor.stickyScroll.defaultModel` orders them; found on a background thread a moment after each change; VS Code's model, widget, mouse, keys and toggle, ported. Go to Definition from a sticky line waits for language servers.
- **Icon themes, as built in P19:** VS Code's file icon themes, picked by `workbench.iconTheme`: XSCode's own of Lucide's icons, tinted per kind of file (the default), and vscode-icons, both built in, and those of `.vsix` files and folders in `extensions`. The icon of a file or folder is the one VS Code's CSS would pick, from the theme's rules and their specificity, with VS Code's language ids. SVG and image icons are drawn; font icons (Seti) are not yet. They show in a tab for the open file and in a first explorer of its folder, until P21 and P22 bring the real ones.

### Workbench (`ui`, `workbench`)

- **Layout:** activity bar, side bar, editor groups with tabs and splits, bottom panel, status bar. Same sizes and keybindings as VS Code.
- **Layout, as built in P20:** VS Code's Modern UI: the activity bar, side bar, editor and panel are rounded cards on the workbench background, with VS Code's sizes and the colors of its Modern defaults where a theme sets none. The side bar goes left or right; the panel goes below, above or beside the editor, and maximizes. Sashes resize both, snap them shut below half their minimum, and reset them on a double-click. What is shown and how big is kept in the state store. The commands, keys and title bar controls are VS Code's. The status bar shows the cursor and selection, indentation, encoding, line endings, language, the message of a key chord and a failed auto-save, which stays until a save works; each item opens a quick pick with VS Code's filter (`matchesFuzzy`) until P23 brings `nucleo`. Converting indentation, trimming whitespace and file associations from those pickers come later.
- **Explorer, as built in P21:** a folder opens as in VS Code (Ctrl+K Ctrl+O, the command line, the last folder at startup, the Open Folder button), and its settings (`.vscode/settings.json`), explorer state, find options, last open file and backups are kept per folder. The tree has VS Code's sort orders, `files.exclude`, `explorer.excludeGitIgnore`, file nesting and compact folders; a watcher on the folder shows what other programs change within a second, and the open file follows it. New file, new folder, rename, delete (to the Recycle Bin, Shift+Delete for good), cut, copy and paste, drag and drop, undo and redo, the context menu, find in the tree and type to jump are VS Code's, with its questions, copy names and keys. GPUI's prompts have no "Do not ask me again" box, and a drop on a folder of the same name replaces it without offering to merge.
- **Quick open and command palette:** `nucleo` fuzzy matcher (from Helix). Every action is a command with VS Code's command id, so keybindings, menus, the palette and `vscode.commands.executeCommand` all hit the same code.
- **Search:** ripgrep's library crates (`grep-searcher`, `ignore`) in-process, results streamed into the view.
- **Settings:** `settings.json` only (JSON with comments), with VS Code's setting keys and defaults. It is in `User` in the user data folder, next to `keybindings.json`. A file that cannot be read changes nothing: the last good settings stay.
- **Keys:** the last rule that matches wins, as in VS Code. GPUI's own keymap is not used, because it ranks by place in the window. Enter and Tab are commands; other keys without a rule are text.
- **Notifications and zen mode** as in VS Code.
- **Native previews, as built in P26:** Markdown and images are drawn with GPUI, without a web view. The `markdown` crate makes the HTML that VS Code's `markdown-it` makes, reads it as a browser does (`html5ever`) and gives the blocks to draw with their lines, so the raw HTML of a README works. A preview shows beside its text or in its tab, follows the file that is edited unless it is locked, scrolls with it both ways, and has VS Code's settings, links, front matter and copy button; code has the editor's colors. Images load from the folder and over `https:` only, which is the app's only network access. An image file opens as an image, with VS Code's zoom, status bar, menu and copy; an SVG opens as text or as an image. Previews and images come back at the next start. Not there: selecting and finding text in a preview, math, Mermaid, custom CSS and previews of diffs.

### Language intelligence (`lsp`)

- **Native LSP client, first.** Most language extensions are only launchers for a server. With a native client and built-in server configs (TypeScript, Rust, Python, Go, JSON, CSS, HTML, ...), the editor is useful long before the extension runtime exists.
- **Features:** completion, hover, code actions, diagnostics (Problems panel), inlay hints, semantic tokens, call and type hierarchy, formatting, plus the recommended go to definition, references and rename.
- **Servers spawn through the `Backend`,** so on WSL they run inside the distro with the right environment automatically.
- **Requests** are debounced and cancelled when stale, following VS Code's language-feature debounce rules.

### Terminal (`terminal`)

- **Emulator:** `alacritty_terminal`, or libghostty-vt as rscode uses. Rendered by GPUI.
- **PTY:** ConPTY for local Windows shells. A Linux PTY in the agent for WSL, SSH and containers.
- **Shell integration:** VS Code's OSC 633 sequences for command boundaries, exit codes and the working directory.
- **Splits** and multiple terminals per panel.

### Source control (`git`)

- **`gix`** (pure Rust) for status, diffs, blame, log and branches, with no `git.exe` calls on hot paths. Fall back to the git CLI for rare operations (rebase, hooks).
- **Views:** Source Control panel (stage, unstage, commit), diff editor, inline blame, branch picker, timeline. Local history is snapshots of saved files, kept on the Windows side.
- **3-way merge editor** last: it is the hardest view.

### Extensions (`exthost`)

- **In-process runtime:** V8 embedded via `deno_core`, on its own threads. No Node.js process.
- **The `vscode` API** is implemented as Rust ops behind a JS module. Deno's Node-compatibility layer covers `fs`, `path`, `child_process`, `os` and `events`.
- **Lazy start:** V8 only starts when the first extension activates. A heap limit per isolate stops one extension from eating memory.
- **Placement by `extensionKind`:** UI extensions run in the app, workspace extensions run in the agent's runtime.
- **API coverage is driven by the extensions I actually use.** The list of those extensions is an open question.
- **Webviews:** WebView2 child windows, created only when a webview opens. Markdown and image previews are native GPUI, so webviews stay off the common path.
- **Marketplace:** Open VSX for search, install and updates. **Testing panel** through the `vscode.tests` API.

## Other remotes and AI

SSH and dev containers reuse the WSL agent unchanged; only the transport differs. Tunnels are replaced, and the AI layer is designed in a later revision.

### Other remotes

- **SSH:** connect with the `russh` crate (or the system `ssh`), upload the agent, run it over an SSH channel. Main use: the homelab.
- **Dev containers:** read `devcontainer.json` with the open-source `@devcontainers/cli`, then `docker exec` the agent into the container.
- **Tunnels:** Microsoft's tunnels go through Microsoft's relay service, which another editor can't use. Replaced by SSH over Tailscale or WireGuard, which covers remote access to the homelab for free.

### AI layer (placeholder)

- Lives in its own crate (`ai`) on top of `Backend`, `lsp`, `buffer` and `git`, with views in the workbench.
- Detailed requirements are still to come.
- Building blocks already identified in this design: inline completions and next-edit prediction, a chat panel, agent mode with diff review, Claude Code through ACP (Agent Client Protocol), an MCP client, a codebase index (tree-sitter chunks plus embeddings), `@`-file and symbol context, AI commit messages, AI in the terminal.

## Development environment and build

The app is built and run natively on Windows from a Dev Drive. The agent is cross-compiled for Linux from the same repo. This project is the one exception to moving all projects into WSL, because its main output is a Windows GUI app.

- **Repo location:** a Windows Dev Drive (ReFS, Defender in performance mode), for example `D:\dev\<app>`. Defender scanning `target\` is the main cause of slow Rust builds on Windows.
- **App toolchain:** `rustup` with the MSVC toolchain, Visual Studio Build Tools ("Desktop development with C++", which includes the Windows SDK), `rust-lld` as the linker. Optional: `sccache`, `cargo-nextest`.
- **Agent:** built with the app, by `crates/app/build.rs`, for `x86_64-unknown-linux-musl`, giving one static binary. `rust-lld` links it, with the musl that comes with Rust, so there is no Zig or C compiler to install. The app puts it into WSL when it connects. `scripts/test-linux.ps1` runs Linux tests in a distro from Windows. Add a second clone inside WSL only when agent work needs Linux-native testing (inotify, PTY). Never build across `/mnt/d`.
- **Debugging and profiling:** Visual Studio or RemedyBG for breakpoints, PIX or RenderDoc for GPU frames, Windows Performance Analyzer for memory and CPU.
- **Editing until it is usable:** regular VS Code on Windows, opening the Dev Drive folder directly (not through Remote-WSL).
- **Dogfooding:** once the WSL agent works, the agent's own code is opened in WSL through the editor itself.
- **CI:** GitHub Actions (`.github/workflows/ci.yml`) on pinned images: `windows-2025-vs2026` (the whole workspace) and `ubuntu-26.04` (formatting, the UI-free crates, the musl agent, `cargo-deny`). Advisories are reported but do not block a merge.
- **Workspace layout:** one Cargo workspace. `ui` is the only crate that depends on GPUI, which `scripts/check-gpui-boundary.ps1` checks in CI. `app` is the Windows binary, `agent` is the Linux binary, `bench` is the benchmark harness (a Windows driver and a Linux sampler), and the app and the agent link the same core crates.

## Baselines and targets

VS Code 1.150.0 was measured in P04 with `crates/bench` (method in `docs/reference/benchmarks.md`) on three projects: a C#, PHP and TypeScript repo of 1.4k files opened in WSL through Remote-WSL; a TypeScript monorepo of 1.7k files on Windows, with `node_modules`; and this repo (Rust) on Windows. Each opened one source file. "Bare" is VS Code with its built-in extensions and the WSL extension; "daily" adds my everyday extensions (`eamodio.gitlens`, `editorconfig.editorconfig`, `ms-azuretools.vscode-containers`, `ms-vscode-remote.remote-containers`, `oxc.oxc-vscode`, `vscode-icons-team.vscode-icons`). Memory is private memory of the editor's own processes (private bytes on Windows, PSS in WSL); language servers are counted apart.

Measured 2026-12-15 on an Intel Core Ultra 7 255H (16 cores), 31.5 GB RAM, Windows 11 build 26300, WSL VM with 7 GB. **These are rough numbers.** The run was shortened to the minimum (3 startups after a warm-up, one idle run of 1 minute after 1 minute to settle), and Chrome, Docker Desktop and a second VS Code were running. Re-measure with the defaults in `benchmarks.md` (10 startups, 3 idle runs of 5 minutes) before a phase depends on the exact figures.

**VS Code 1.150.0** (startup: median and range; idle: one run)

| Project · setup | Startup to window (ms) | VS Code startup (ms) | Editor idle memory (MiB) | Editor peak (MiB) | Language servers (MiB) | Editor idle CPU (% of a core) | Language servers CPU (% of a core) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| WSL repo · bare | 9408 (7612–12382) | 21508 | 1548 | 1585 | 674 | 5.55 | 1.45 |
| WSL repo · daily | 7989 (7085–16273) | 15571 | 1859 | 1910 | 849 | 8.56 | 1.07 |
| TypeScript monorepo · bare | 7823 (7445–17607) | 6116 | 1216 | 1232 | 451 | 3.47 | 0.03 |
| TypeScript monorepo · daily | 9284 (7259–10420) | 7127 | 1363 | 1381 | 750 | 3.92 | 0.00 |
| This repo · bare | 7728 (7703–7790) | 6128 | 1118 | 1135 | 0 | 2.39 | 0.00 |
| This repo · daily | 9212 (7525–9245) | 6990 | 1202 | 1250 | 0 | 2.80 | 0.00 |
| Our app, P04 (empty window) | 404 (391–458) | – | 56 | 56 | – | 0.72 | – |
| Our app, P05 (window shell, patched GPUI) | 334 (313–408) | – | 65 | 68 | – | 0.04 | – |
| Our app, P07 (one file open) | 534 (411–893) | – | 63 | 73 | – | 0.28 | – |
| Our app, P08 (editing; idle use not measured yet) | 446 (429–488) | – | – | – | – | – | – |
| Our app, P09 (opening and saving; startup until the file shows) | 531 (494–607) | – | 68 | 68 | – | 0.30 | – |
| Our app, P10 (settings and keybindings) | 522 (496–777) | – | 68 | 70 | – | 0.39 | – |
| Our app, P11 (find and replace) | 520 (487–653) | – | 68 | 69 | – | 0.21 | – |
| Our app, P12 (word wrap) | 652 (601–727) | – | 68 | 68 | – | 0.36 | – |
| Our app, P12, 100 MB file | 794 (762–894) | – | 177 | 178 | – | 0.36 | – |
| Our app, P13 (auto-save and backups) | 567 (534–634) | – | 68 | 68 | – | 0.50 | – |
| Our app, P14 (tree-sitter, a colored Rust file) | 670 (629–778) | – | 69 | 72 | – | 0.43 | – |
| Our app, P15 (color themes, a colored Rust file in XSCode's palette) | 879 (656–993) | – | 63 | 68 | – | 0.32 | – |
| Our app, P16 (folding and indent guides, a Rust file) | 681 (624–949) | – | 63 | 63 | – | 0.07 | – |
| Our app, P17 (bracket pairs and colors, a Rust file) | 608 (570–834) | – | 63 | 65 | – | 0.13 | – |
| Our app, P18 (sticky scroll, a Rust file) | 126 (114–150) | – | 51 | 51 | – | 0.25 | – |
| Our app, P26 (the workbench of M3: this repo open and a Rust file) | 139 (128–177) | – | 58 | 61 | – | 0.03 | – |

For the WSL repo, bare VS Code's editor memory splits into 923 MiB on Windows and 624 MiB in WSL. "Startup to window" runs from launching the exe until the window title names the folder; "VS Code startup" is VS Code's own figure, which for WSL includes connecting to the server. Neither profile has a Rust language server, so this repo shows none.

**Targets.** Against bare VS Code on the same project: idle editor memory at most 25 %, idle editor CPU at most 25 %, startup to window at most 50 %. Language servers are measured, with no target.

| Project | Editor idle memory (MiB) | Editor idle CPU (% of a core) | Startup to window (ms) |
| --- | ---: | ---: | ---: |
| WSL repo | ≤ 387 | ≤ 1.38 | ≤ 4700 |
| TypeScript monorepo | ≤ 304 | ≤ 0.86 | ≤ 3910 |
| This repo | ≤ 279 | ≤ 0.59 | ≤ 3860 |

Phases that touch rendering, files or memory re-run the benchmarks and compare with this table. For the WSL project the target covers the app and the agent together. P04's empty window idled at 0.72 % of a core, above this repo's CPU target. P05 found why: GPUI's Windows backend redrew every window at every vsync, idle or not (`inactive_frame_interval` only spaces out frames a window asks for). A patched copy of `gpui_platform_windows` in `vendor/` stops the ticks while a window is idle, as GPUI's macOS backend does: the P05 window shell idles at 0.37 % without the patch and 0.04 % with it.

## Phased roadmap

The editor becomes my daily driver after Phase 5, about 9 to 13 months in, using native LSP and WSL with no extensions. Extensions that feel solid come around 2 to 3 years in. WSL comes before LSP on purpose, so everything after it is built remote-first.

**Usable every day after phase 5, around a year in** (phases in order, not to scale)

```mermaid
flowchart LR
  P1["1 Foundation<br/>2–3 months"] --> P2["2 Syntax<br/>1–2 months"] --> P3["3 Workbench<br/>about 2 months"] --> P4["4 WSL agent<br/>2–3 months"] --> P5["5 Native LSP<br/>2–3 months"]
  P5 --> G{{"Gate: my daily editor, no extensions"}}
  G --> P6["6 Terminal<br/>1–2 months"] --> P7["7 Git<br/>2–3 months"] --> P8["8 Extensions<br/>4–6 months, then ongoing"] --> P9["9 More remotes<br/>SSH, containers"] --> P10["10 AI<br/>to be designed"]
```

Phase 0 (about 1 week) comes first: pin and build Code-OSS as the reference, set up the Dev Drive, toolchains and CI, and measure VS Code's memory and CPU on my own projects to set targets.

1. **Foundation.** Cargo workspace, GPUI window, `Backend` trait with `LocalBackend`, buffer and rendering, cursors and selections, undo, open and save, find and replace, word wrap, auto-save, `settings.json`. Done when it opens a 100 MB file without stalling.
2. **Syntax and looks.** tree-sitter highlighting, folding, brackets, indent guides, sticky scroll, VS Code color and icon themes loaded from `.vsix`.
3. **Workbench.** Explorer, tabs, split editors, quick open, command palette, global search, notifications, zen mode, status bar.
4. **WSL agent.** `RemoteBackend`, agent auto-install and upgrade, stdio transport, remote files and watching, remote search, path translation, the `<app> .` shim, reconnect after `wsl --shutdown` and sleep.
5. **Native LSP.** Completion, hover, code actions, Problems panel, inlay hints, semantic tokens, call and type hierarchy, formatting, go to definition, references, rename. Servers run in WSL. Done when ObsCope-style TypeScript work happens in it daily.
6. **Terminal.** Emulator, PTY in the agent, ConPTY locally, splits, shell integration, login-shell environment, port detection.
7. **Git.** Diff gutter, Source Control panel, diff editor, inline blame, branch picker, timeline and local history, then the 3-way merge editor.
8. **Extensions.** `deno_core` runtime, `vscode` API scoped to my extension list, Open VSX, placement by `extensionKind`, WebView2 webviews, Testing panel, Markdown and image previews.
9. **More remotes.** SSH (homelab first), then dev containers. Tunnels replaced by SSH over Tailscale.
10. **AI.** Designed in a later revision of this document.

## Detailed phases

The 10 milestones above break into 66 small phases of roughly 1 to 3 weeks each. Each phase is one focused branch that merges to `main` on its own.

**Rules for every phase**

- Ends in something you can run or test. No phase is "internal plumbing only" for more than a week.
- Ships with its tests. A ported feature ports the matching VS Code tests where they exist.
- Leaves `main` usable. Unfinished features hide behind a setting or Cargo feature, never a broken build.
- Updates this document when it changes a design decision.
- Is measured: phases that touch rendering, files or memory re-run the P04 benchmarks (`docs/reference/benchmarks.md`) and compare with Baselines and targets.

### M0 · Setup

| Phase | Scope | Done when |
| --- | --- | --- |
| P01 Reference source | Pin a VS Code tag, check out its source | The pinned source is checked out and documented, and the matching release runs next to it |
| P02 Dev environment | Dev Drive, MSVC toolchain, `rust-lld`, `cargo-zigbuild` | A hello-world GPUI window runs on Windows and a hello-world musl binary runs in WSL |
| P03 Repo skeleton and CI | Cargo workspace with empty crates, rustfmt, clippy, GitHub Actions (Windows and Ubuntu) | CI is green on both platforms |
| P04 Baselines | Benchmark harness; measure VS Code startup, idle memory and CPU on 3 of my projects | Targets written into this document |

### M1 · Foundation

| Phase | Scope | Done when |
| --- | --- | --- |
| P05 Window shell | GPUI window, empty layout regions, window size and position restored | The window reopens where it was closed |
| P06 Text buffer | Rope, edit transactions, undo and redo | VS Code's text-buffer tests pass |
| P07 Text rendering | Draw the buffer, scrolling, line numbers, font settings | A 10k-line file scrolls smoothly |
| P08 Cursors and selection | Keyboard and mouse movement, selection, clipboard, multi-cursor | VS Code's cursor tests pass |
| P09 Backend v1 and files | `Backend` trait, `LocalBackend`, open and save, encodings, line endings, dirty state | Files round-trip byte-for-byte |
| P10 Settings and commands | `settings.json` (JSON with comments), defaults, command registry, keybinding resolver | VS Code default keybindings work for everything built so far |
| P11 Find and replace | In-file find and replace, regex, case, whole word, in selection | Matches VS Code on a test corpus |
| P12 Word wrap and large files | Word wrap; lazy work for huge files | A 100 MB file opens without stalling |
| P13 Auto-save and backups | Auto-save modes, hot-exit backups | Killing the process loses no edits |

### M2 · Syntax and looks

| Phase | Scope | Done when |
| --- | --- | --- |
| P14 tree-sitter | Incremental parsing on a background thread; TypeScript, Rust, JSON | Highlighting keeps up while typing in a 5k-line file |
| P15 Color themes | Load VS Code themes from `.vsix`; tree-sitter to TextMate scope mapping | My current theme looks the same as in VS Code |
| P16 Folding and indent guides | Syntax-based folding with an indentation fallback; indent guides; the rest of word wrap, which also changes rows: `editor.wrappingStrategy` `advanced`, `editor.wordBreak`, the break characters as settings, rectangle selection by rows | Fold and unfold work on every language with a grammar |
| P17 Brackets | Bracket matching and pair colorization | Colors match VS Code on the same file |
| P18 Sticky scroll | Scope headers pinned while scrolling | Works in TypeScript and Rust |
| P19 Icon themes | Load VS Code icon themes | My icon theme shows in tabs and the explorer stub |

### M3 · Workbench

| Phase | Scope | Done when |
| --- | --- | --- |
| P20 Layout | Activity bar, side bar, bottom panel, status bar, resizing, toggling; the notice of a failed auto-save | Layout survives restarts |
| P21 Explorer | File tree, new, rename, delete, move, file watching; `files.autoSaveWorkspaceFilesOnly`, and backups per workspace instead of `Backups/main` | Outside changes show up within a second |
| P22 Tabs and groups | Tabs, preview tabs, editor groups, split editors; several unsaved texts, and all their backups restored at the start | Same open, close and split behaviour as VS Code |
| P23 Command palette and quick open | `nucleo` fuzzy matching, recent files | Ctrl+P finds files in a 50k-file repo instantly |
| P24 Global search | ripgrep crates in-process, streamed results, replace across files | Searching a large repo never blocks the UI |
| P25 Notifications and zen mode | Notification toasts and center, zen mode | Both behave as in VS Code |
| P26 Native previews | Markdown preview and image preview in GPUI | README files preview side by side |

### M4 · WSL agent

| Phase | Scope | Done when |
| --- | --- | --- |
| P27 Protocol | Framed binary messages, versioned handshake, requests, streams, cancellation | Protocol tests pass over an in-memory pipe |
| P28 Agent skeleton | musl agent binary, deploy into the distro, start via `wsl.exe`, handshake, auto-upgrade | The app connects to a fresh distro with no manual steps |
| P29 Remote files and watching | `RemoteBackend` file operations; inotify watching with default excludes | Editing a WSL project feels the same as a local one |
| P30 Remote search | Search runs in the agent, results streamed to the app | Searching a WSL repo is as fast as running ripgrep in WSL |
| P31 WSL experience | Distro picker, open WSL folder, recent projects, path translation, status-bar indicator | Opening a WSL project takes two clicks |
| P32 CLI shim | `<app> .` inside WSL opens the folder in the Windows app | Works from any distro shell |
| P33 Environment | Resolve the login-shell environment once per connection | Tools from nvm, cargo and pyenv are found |
| P34 Resilience | Reconnect after `wsl --shutdown`, sleep and VM restarts; re-sync buffers | No edits lost in a scripted shutdown test |

### M5 · Native LSP

| Phase | Scope | Done when |
| --- | --- | --- |
| P35 LSP client core | Spawn servers via `Backend`, JSON-RPC, lifecycle, document sync, UTF-16 conversion | A server starts inside WSL and stays in sync while typing |
| P36 Diagnostics | Squiggles and the Problems panel | Type errors show live in a TypeScript project |
| P37 Completion and hover | Completion list, snippets in completions, hover | Completion appears in under 50 ms after the server answers |
| P38 Navigation | Go to definition, find references, rename | F12, Shift+F12 and F2 work across files |
| P39 Code actions and formatting | Quick fixes, refactors, format document, format on save | Format on save works with Prettier and rustfmt |
| P40 Inlay hints and semantic tokens | Inlay hints, semantic highlighting on top of tree-sitter | Matches VS Code in TypeScript and Rust |
| P41 Hierarchies | Call hierarchy and type hierarchy views | Both work in TypeScript and Rust |
| P42 Built-in server configs | TypeScript, Rust, Python, JSON, CSS and HTML servers set up without extensions | **Gate: I use it every day for work, with no extensions** |

### M6 · Terminal

| Phase | Scope | Done when |
| --- | --- | --- |
| P43 Terminal emulator | Emulator crate, GPUI rendering, local ConPTY | PowerShell and `htop` render correctly |
| P44 Remote PTY | PTY in the agent, login shell of the distro | A WSL terminal opens in under 300 ms |
| P45 Splits and shell integration | Multiple and split terminals, OSC 633, clickable paths | Failed commands are marked and paths open in the editor |
| P46 Port detection | Detect listening ports in WSL, notify, open in the browser | A Vite dev server opens with one click |

### M7 · Git

| Phase | Scope | Done when |
| --- | --- | --- |
| P47 Git status and gutter | `gix` status and diff against `HEAD`; diff gutter | Gutter updates as I type |
| P48 Source Control panel | Stage, unstage, discard, commit; Windows credential bridge | A full commit and push happens without leaving the editor |
| P49 Branch picker | Switch, create and delete branches from the status bar | Same flow as VS Code |
| P50 Diff editor | Side-by-side and inline diff views | Opening a changed file from the panel shows its diff |
| P51 Inline blame | Blame at the end of the current line, with hover details | Blame for a 5k-line file appears instantly |
| P52 Timeline and local history | File history from git plus local saved snapshots | I can restore an older save of a file |
| P53 Merge editor | 3-way merge for conflicts | A real rebase conflict is resolved in it |

### M8 · Extensions

| Phase | Scope | Done when |
| --- | --- | --- |
| P54 V8 runtime | Embed `deno_core`, isolate lifecycle, heap limits, lazy start | An isolate starts on demand and memory returns when it stops |
| P55 Declarative contributions | Read `.vsix` manifests: themes, grammars, snippets, keybindings, languages, without running code | Theme and snippet extensions work with V8 never started |
| P56 vscode API core | Activation events, commands, window messages, configuration, events, disposables | A hello-world extension runs unchanged |
| P57 Node compatibility | `fs`, `path`, `os`, `events`, `child_process` through Deno's Node-compat layer | `vscode-languageclient` starts a server from inside an extension |
| P58 Language API bridge | Extension providers (completion, hover, diagnostics, formatting) feed the existing LSP features | ESLint and Prettier extensions work |
| P59 Open VSX | Search, install, update, enable and disable from the app | Installing an extension takes one click |
| P60 Extension placement | `extensionKind`; runtime inside the agent for workspace extensions | Workspace extensions run in WSL, UI extensions on Windows |
| P61 Webviews | WebView2 panels, messaging, resource loading | GitLens and the Claude Code panel open and work |
| P62 Testing panel | `vscode.tests` API, test tree, run and see results | Vitest and cargo tests show in the panel |
| P63 Conformance | Run the covered parts of `vscode-api-tests`; check my own extension list | Every extension on my list works |

### M9 · More remotes

| Phase | Scope | Done when |
| --- | --- | --- |
| P64 SSH | SSH transport for the agent, host picker, key auth | A homelab project opens over SSH |
| P65 Dev containers | Read `devcontainer.json`, start the container, `docker exec` the agent | A dev container project opens from inside WSL |
| P66 Remote access recipe | Documented SSH-over-Tailscale setup in place of Microsoft tunnels | My homelab is reachable from outside the house |

### M10 · AI

Phases come with the AI design revision. Likely candidates are already listed under Other remotes and AI.

## Risks and open questions

The biggest risk is scope. This is a solo side project, while Zed has had a funded team on a similar editor for more than four years. The plan answers that by making the editor usable early, with native LSP and WSL, before the long tail of extension compatibility.

### Risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| `vscode` API surface is huge | Extensions break in subtle ways | Implement only what my extensions use. Run upstream's `vscode-api-tests` for the covered parts. |
| Node compatibility in an embedded V8 | Extensions that need Node internals fail | Deno's Node-compat layer. Escape hatch: run a specific extension in a Bun child process. |
| GPUI is young and changes quickly | Breaking upgrades | Pin a commit. Upgrade deliberately, not continuously. Keep local patches few, each documented in its PATCHES.md, and offer them upstream. |
| Burnout or loss of momentum | Project stalls | Phase 5 ends with an editor I use daily. Every phase ends in something usable. |
| Language servers dominate memory | Footprint goal looks missed | Measure the editor and the language servers separately. Default server settings that limit memory. |
| WSL changes (networking modes, interop) | Agent connection breaks | Stdio transport as the fallback. Test against NAT and mirrored modes. |

### Open questions

- [ ] Name of the editor
- [ ] Confirm the five recommended additions (go to definition and references, rename, multi-cursor, status bar, snippets)
- [ ] List of extensions I actually use, to scope the `vscode` API work
- [ ] AI layer requirements
- [x] Memory and CPU targets: set in P04, see Baselines and targets
- [ ] Licence for the project (MIT/Apache-2.0 keeps borrowing from rscode simple)
- [x] `ropey` or a custom sum-tree for the buffer: `ropey`, decided in P06. With 99 MB of text it opens in 200 ms, an edit takes 6 µs and an undo 3 µs
- [x] How a file with mixed line endings is saved: they are kept, decided in P09. A file that is opened and saved has the same bytes
- [ ] `alacritty_terminal` or libghostty-vt for the terminal

## Tech stack

Everything is Rust, built on GPUI for the UI, tokio for I/O, tree-sitter for syntax, `gix` for git and `deno_core` for extensions. Crate choices are re-checked in P02 for maintenance status and licence, then pinned in `Cargo.lock` and upgraded on purpose, never automatically.

### Language and toolchain

| Need | Choice | Notes |
| --- | --- | --- |
| Language | Rust, stable channel, pinned in `rust-toolchain.toml` | Edition 2024 |
| Windows target | `x86_64-pc-windows-msvc` | MSVC Build Tools and Windows SDK |
| Agent target | `x86_64-unknown-linux-musl` (plus `aarch64` later) | Static binary, linked with `rust-lld` |
| Linker | `rust-lld` | Much faster links on Windows |
| Build cache | `sccache` | Optional, helps CI most |
| Licence and advisory checks | `cargo-deny` | Blocks licences outside the allow list in `deny.toml` (no GPL) and unknown sources; reports known vulnerabilities |

### UI and platform

| Need | Choice | Notes |
| --- | --- | --- |
| UI framework | **GPUI** (from the Zed repo, pinned git commit) | Apache-2.0; GPU rendering, text shaping (DirectWrite on Windows), input, focus, async executor; the Windows backend is patched in `vendor/gpui_platform_windows` (see its `PATCHES.md`) |
| Ready-made widgets | `gpui-component` | Lists, trees, inputs, popovers on GPUI; take what fits, write the rest |
| Windows APIs | `windows` / `windows-sys` | Dialogs, ConPTY, named pipes, Hyper-V sockets, taskbar |
| Webviews | `wry` (WebView2 on Windows) | Child webview inside the GPUI window; only created on demand |
| Markdown preview | `pulldown-cmark` | Rendered natively in GPUI |
| Images | `image` | Image preview and icons |
| Allocator | The system allocator | Measured with `mimalloc` 0.1.52 in P12: 14 MiB more idle memory with a source file (83 against 68) and with a 100 MB file (191 against 177), startup within the spread between runs (555 against 652 ms, 820 against 794 ms), and the same times for find and copy on 100 MB. No win, so not adopted |

### Core and concurrency

| Need | Choice | Notes |
| --- | --- | --- |
| Async runtime | `tokio` | Backend, agent, LSP, processes. GPUI's executor stays on the UI side |
| Channels | `flume` or `async-channel` | Between backend tasks and the UI |
| Errors | `anyhow` (apps), `thiserror` (libraries) |  |
| Logging and tracing | `tracing`, `tracing-subscriber`, `tracing-appender` | Rolling log files; no telemetry |
| Serialization | `serde`, `serde_json` |  |
| Settings files | `jsonc-parser` | JSON with comments and trailing commas, like VS Code |
| Agent protocol | `rmp-serde` (MessagePack) over length-prefixed frames | Tolerates added fields, which keeps app and agent versions compatible |
| App state storage | `redb` | Pure-Rust key-value store for window state, recent projects, local history index |
| Paths and folders | `dunce` | Clean Windows paths. State lives in `%LOCALAPPDATA%\<app>` (or `--user-data-dir`), read from the environment: `directories` would bring in `option-ext` (MPL-2.0), which `deny.toml` does not allow |

### Text and syntax

| Need | Choice | Notes |
| --- | --- | --- |
| Text buffer | `ropey` | Swap for a custom sum-tree only if profiling demands it |
| Unicode | `unicode-segmentation` | Cursor movement over graphemes. Widths follow VS Code's own rule: full-width characters take two columns |
| Encodings | `encoding_rs`, `chardetng` | Decode, encode, guess encodings like VS Code |
| Parsing | `tree-sitter` + per-language grammar crates | Highlighting, folding, brackets, sticky scroll |
| TextMate fallback | `onig` (Oniguruma) with a small TextMate engine | Later, for languages that only ship TextMate grammars |
| Fuzzy matching | `nucleo` | Quick open and command palette |
| Regex | `regress` | JavaScript's regular expressions, as VS Code's find uses them: the same syntax, groups and errors |

### Files, search and git

| Need | Choice | Notes |
| --- | --- | --- |
| File watching | `notify` | inotify in the agent, ReadDirectoryChangesW locally |
| Ignore rules and walking | `ignore` | `.gitignore`-aware, parallel |
| Text search | `grep-searcher`, `grep-regex` | ripgrep's engine as a library |
| Recycle bin | `trash` | Delete goes to the bin like VS Code |
| Git | `gix` (gitoxide) | Status, diff, blame, log, branches; git CLI for rare operations |
| Diffing | `imara-diff` | Fast line diffs for the gutter and diff editor |

### Language servers and terminal

| Need | Choice | Notes |
| --- | --- | --- |
| LSP types | `lsp-types` |  |
| LSP client | Own client on tokio, or `async-lsp` | JSON-RPC over stdio streams from `Backend` |
| Terminal emulation | `alacritty_terminal` | Fallback option: libghostty-vt, as rscode uses |
| PTY | `portable-pty` | ConPTY on Windows, Unix PTY in the agent |

### Extensions

| Need | Choice | Notes |
| --- | --- | --- |
| JavaScript engine | `deno_core` (V8) | One isolate per extension host thread, heap limits |
| Node compatibility | Deno's Node-compat extension crates | `fs`, `path`, `os`, `events`, `child_process` |
| VSIX packages | `zip` | Extensions are zip files |
| Marketplace | `reqwest` (rustls) against the Open VSX API |  |
| Versions | `semver` | Engine and dependency checks |

### Remotes

| Need | Choice | Notes |
| --- | --- | --- |
| WSL launch | `wsl.exe` through `std::process` / tokio | Stdio transport first |
| WSL fast transport | `windows` (AF\_HYPERV) on the app side, `tokio-vsock` in the agent | Later optimisation |
| SSH | `russh` | Pure Rust, key auth |
| Dev containers | `@devcontainers/cli` + `docker exec` | Or `bollard` for the Docker API |
| Git credentials | Git Credential Manager through WSL interop | No logins inside WSL |

### AI (candidates, decided in the AI revision)

| Need | Choice | Notes |
| --- | --- | --- |
| Model APIs | `reqwest` with server-sent events | Streaming responses |
| MCP | `rmcp` (official Rust MCP SDK) | Tool access for the agent |
| Agent Client Protocol | `agent-client-protocol` | Claude Code as the agent |
| Embeddings index | Local embedding model plus a small vector index | Chunks from tree-sitter |

### Testing, profiling and release

| Need | Choice | Notes |
| --- | --- | --- |
| Test runner | `cargo-nextest` |  |
| Snapshot tests | `insta` | Rendering, parsing and protocol outputs |
| Property tests | `proptest` | Buffer edits, undo, path translation |
| Benchmarks | `divan` or `criterion` | Plus `crates/bench`, the whole-app harness from P04 |
| Profiling | Tracy (`tracing-tracy`), `dhat` for heap, Windows Performance Analyzer |  |
| CI | GitHub Actions, `Swatinem/rust-cache` | Windows and Ubuntu runners |
| Installer and updates | Velopack | Installer, delta updates, Rust SDK |
| Code signing | Azure Trusted Signing | Avoids SmartScreen warnings |

## References

- [rscode on GitHub](https://github.com/rokartur/rscode) and [rscode.dev](https://www.rscode.dev/): Rust/GPUI port of VS Code; its `ARCHITECTURE.md` and `docs/` (extension host bridge, platform glue per OS) are the best second reference
- [VS Code (Code-OSS) source](https://github.com/microsoft/vscode): the behavioural reference, pinned to one tag
- [Zed / GPUI](https://github.com/zed-industries/zed): the UI framework (GPUI is Apache-2.0; Zed's editor is GPL-3, ideas only)
- [Open VSX](https://open-vsx.org/): the extension marketplace
- [deno\_core](https://github.com/denoland/deno_core): embedded V8 for the extension runtime
- [gitoxide (gix)](https://github.com/GitoxideLabs/gitoxide): pure-Rust git
- [tree-sitter](https://tree-sitter.github.io/): incremental parsing for syntax, folding and sticky scroll
