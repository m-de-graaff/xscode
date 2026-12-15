# P01 Reference Build Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

> **Amended 2026-12-15: P01 is source only.** Tasks 1 and 2 were done as written. Task 3 was
> stopped at step 2: `pnpm install` was still running after 6 hours, because Sophos scans each of
> the 200,000+ files it writes. Building is not needed to copy behaviour: the source is read from
> the checkout, and stock VS Code 1.150.0 runs the same commit. The install output was deleted.
> Steps 6 to 8 were done with a source-only version of `docs/reference/vscode.md`, which also
> covers building on demand. The design document's P01 row was changed to match.

**Goal:** Code-OSS 1.150.0 runs from source next to stock VS Code, from a pinned checkout that later phases can cite.

**Architecture:** A shallow clone of the `1.150.0` tag lives in `.opensrc\vscode` inside this repo and is gitignored. It is built with upstream's own commands; we add no wrapper scripts. The only tracked output is the pin and its instructions in `docs/reference/vscode.md`, plus a one-line update to the design document.

**Tech stack:** VS Code 1.150.0, Electron 43.8.13, Node.js 24, pnpm 12.16.0, Python 3.13, Visual Studio Build Tools 2022 (MSVC v143)

**Design source:** `docs/design/XSCode design document.md`, phase P01 and "Ground rules".

## Global Constraints

- Pinned tag: `1.150.0`. Pinned commit: `c1c08d4bc39acf595a956a93846b9cd257d466af`.
- Checkout path: `D:\repos\xscode\.opensrc\vscode`. `.opensrc` is gitignored; nothing under it is ever committed.
- The checkout is read-only reference material. Do not edit its sources.
- Node.js must be 24.x, at least 24.22.3 (the tag's `.nvmrc`).
- Use pnpm, never npm, inside the checkout. Any pnpm 11 or newer downloads and switches to the pinned 12.16.0 by itself.
- Stock VS Code keeps auto-updating. Do not change its settings.
- Nothing is pushed. The repo has no remote until P03.
- All commands are PowerShell 7, run from `D:\repos\xscode` unless a step says otherwise.

## Starting state (checked 2026-12-14)

| Need | State |
| --- | --- |
| Git, long paths | Git 2.56.1, `core.longpaths=true`, Windows long paths on |
| Node.js | 24.24.0, OK |
| pnpm | 11.10.0, OK (switches to 12.16.0) |
| Disk | `D:` is ReFS with 48 GB free |
| Stock VS Code | 1.150.0, same commit as the pin |
| C++ toolchain | node-gyp picks Build Tools 2022 (17.14, MSVC 14.44.35207, SDK 26100) |
| Spectre-mitigated libraries | **Missing.** `node-pty` and other native modules request them |
| Python | **Missing.** `python` is only the Microsoft Store stub |
| Git repo | `D:\repos\xscode` is not a repository yet |

**Why Python:** VS Code contains native C++ modules (terminal PTY, SQLite, file watching). `node-gyp` compiles them, and its project generator, `gyp`, is a Python program. Python is needed only to build the reference. Our editor does not use it.

**Why not Visual Studio 2026 Professional:** it is installed, but without the registered C++ tools component, so node-gyp skips it. Adding components there would not help unless the whole C++ workload were added too.

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `.gitignore` | Create | Keeps `.opensrc` out of the repo |
| `docs/reference/vscode.md` | Create | The pin, and how to build, launch and bump it |
| `docs/design/XSCode design document.md:38` | Modify | Turns the example tag into the actual pin |

---

### Task 1: Repository and pinned checkout

**Files:**
- Create: `.gitignore`
- Create (ignored): `.opensrc/vscode/`

**Interfaces:**
- Consumes: nothing
- Produces: a git repo on branch `p01-reference-build`; the checkout at `.opensrc\vscode`, detached at the pinned commit

- [ ] **Step 1: Confirm there is no repo or checkout yet**

```powershell
git rev-parse --show-toplevel
Test-Path .opensrc\vscode
```

Expect: `fatal: not a git repository`, then `False`. If a repo exists, skip `git init` in step 3.

- [ ] **Step 2: Create `.gitignore`**

```gitignore
# Third-party source checkouts used as reference (see docs/reference/)
/.opensrc/
```

- [ ] **Step 3: Create the repo, commit the existing docs on `main`, and branch**

```powershell
git init -b main
git add .gitignore docs
git status --short
```

Expect exactly three added files: `.gitignore`, the design document and this plan. Then:

```powershell
git commit -m "Add design document and P01 plan"
git switch -c p01-reference-build
```

- [ ] **Step 4: Clone the pinned tag**

```powershell
git clone --depth 1 --branch 1.150.0 https://github.com/microsoft/vscode.git .opensrc/vscode
```

Expect: exit code 0 and a "detached HEAD" notice. That notice is correct for a tag.

- [ ] **Step 5: Verify the pin and the ignore rule**

```powershell
git -C .opensrc/vscode rev-parse HEAD
git check-ignore .opensrc/vscode
git status --short
```

Expect: `c1c08d4bc39acf595a956a93846b9cd257d466af`, then `.opensrc/vscode`, then no output. If the commit differs, stop: the tag was moved and the pin has to be decided again.

Nothing new to commit: `.gitignore` is already in.

---

### Task 2: Build prerequisites

**Files:** none in the repo. This task changes the machine.

**Interfaces:**
- Consumes: nothing
- Produces: `python` 3.13 on the user `PATH`; Spectre-mitigated libraries in `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools`

- [ ] **Step 1: Run the prerequisite check and watch it fail**

```powershell
$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')
$bt = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools'
"node:    $(node --version)"
"pnpm:    $(pnpm --version)"
"python:  $(python --version 2>&1)"
Get-ChildItem "$bt\VC\Tools\MSVC" -Directory | ForEach-Object {
  "spectre $($_.Name): $(Test-Path "$($_.FullName)\lib\spectre\x64")"
}
```

Expect: node `v24.24.0` or newer 24.x, pnpm 11 or newer, `Python was not found`, and `spectre 14.44.35207: False`.

- [ ] **Step 2: Install Python 3.13 for the current user**

```powershell
winget install --id Python.Python.3.13 -e --source winget --scope user --override "/passive InstallAllUsers=0 PrependPath=1 Include_launcher=0"
```

Expect: `Successfully installed`. `PrependPath=1` puts Python ahead of the Microsoft Store stub.

- [ ] **Step 3: Add the Spectre-mitigated libraries to Build Tools 2022**

This raises a UAC prompt, so a person has to be at the machine. Close Visual Studio first.

```powershell
$setup = 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\setup.exe'
$arguments = 'modify --installPath "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools"' +
  ' --add Microsoft.VisualStudio.Component.VC.Runtimes.x86.x64.Spectre' +
  ' --add Microsoft.VisualStudio.Component.VC.ATL.Spectre' +
  ' --add Microsoft.VisualStudio.Component.VC.ATLMFC.Spectre' +
  ' --passive --norestart'
$process = Start-Process -FilePath $setup -ArgumentList $arguments -Verb RunAs -Wait -PassThru
$process.ExitCode
```

Expect: `0`, or `3010` (success, reboot needed: reboot before Task 3). For any other code, open Visual Studio Installer, choose **Modify** on "Visual Studio Build Tools 2022", and on the **Individual components** tab select the Spectre-mitigated libraries, ATL and MFC for x64/x86 (Latest MSVC).

- [ ] **Step 4: Run the check from step 1 again**

Expect: `Python 3.13.x`, and `True` for the highest MSVC version listed. The installer may have added a newer MSVC folder; that is fine.

Nothing to commit: the prerequisites are recorded in Task 3.

---

### Task 3: Build, launch side by side, and record the reference

**Files:**
- Create: `docs/reference/vscode.md`
- Modify: `docs/design/XSCode design document.md:38`

**Interfaces:**
- Consumes: `.opensrc\vscode` at the pinned commit (Task 1); Python and Spectre libraries (Task 2)
- Produces: a runnable Code-OSS at `.opensrc\vscode\.build\electron\Code - OSS.exe`, started with `.opensrc\vscode\scripts\code.bat`; `docs/reference/vscode.md`, which later phases cite for the pin

- [ ] **Step 1: Confirm nothing is built yet**

```powershell
Test-Path .opensrc\vscode\node_modules, .opensrc\vscode\out, '.opensrc\vscode\.build\electron\Code - OSS.exe'
```

Expect: `False` three times.

- [ ] **Step 2: Install dependencies and compile the native modules**

Open a new terminal, or refresh `PATH` as below, so the new Python is found.

```powershell
$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')
$env:GITHUB_TOKEN = gh auth token
$env:PNPM_CONFIG_FROZEN_LOCKFILE = 'true'
Push-Location .opensrc\vscode
pnpm --version
pnpm install
"exit: $LASTEXITCODE"
Pop-Location
```

Expect: `12.16.0`, then a long install ending in `exit: 0`. Allow at least 30 minutes; run it in the background if your tool has a command timeout. `GITHUB_TOKEN` only avoids GitHub's anonymous download limit. The frozen-lockfile variable keeps the nested installs on the pinned dependency versions.

If it fails, match the message:

| Message | Fix |
| --- | --- |
| `Spectre-mitigated libraries are required` (MSB8040) | Task 2 step 3 did not land in Build Tools 2022. Repeat it, then open a new terminal |
| `Could not find any Python installation` | Open a new terminal; `python --version` must print 3.13 |
| `Please use Node.js v24.22.3 or newer` | Put Node 24 first on `PATH` |
| `Invalid C/C++ Compiler Toolchain` | Run `$env:vs2022_install = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools'` and retry |
| `No module named 'distutils'` | Run `python -m pip install setuptools` and retry |
| Anything else in a native build | Delete `$env:LOCALAPPDATA\node-gyp`, run `git -C .opensrc/vscode clean -xfd`, and retry once. If it fails again, debug it; do not keep retrying |

- [ ] **Step 3: Compile**

```powershell
Push-Location .opensrc\vscode
pnpm run compile
"exit: $LASTEXITCODE"
Pop-Location
Test-Path .opensrc\vscode\out\main.js
```

Expect: no TypeScript errors, `exit: 0`, then `True`.

- [ ] **Step 4: Launch Code-OSS and stock VS Code on the same folder**

```powershell
Start-Process -FilePath .\.opensrc\vscode\scripts\code.bat -ArgumentList 'D:\repos\xscode'
code -n D:\repos\xscode
```

The first Code-OSS launch downloads Electron and the built-in debug extensions, so its window can take a few minutes. It also opens a console window; closing that console closes Code-OSS.

- [ ] **Step 5: Verify both run side by side**

```powershell
Get-Process 'Code - OSS', 'Code' -ErrorAction SilentlyContinue |
  Where-Object MainWindowHandle -ne 0 |
  Select-Object ProcessName, MainWindowTitle, Path
Get-Content .opensrc\vscode\.build\electron\version
Test-Path "$env:APPDATA\code-oss-dev", "$HOME\.vscode-oss-dev"
```

Expect:
- One `Code - OSS` row whose path is under `D:\repos\xscode\.opensrc\vscode\.build\electron`, and one `Code` row under `C:\Program Files\Microsoft VS Code`
- Electron `43.8.13` (possibly with a leading `v`)
- `True` twice: Code-OSS keeps its own settings and extensions, separate from stock

Then check by hand in the Code-OSS window:
- **Help > About** shows version 1.150.0
- `docs/design/XSCode design document.md` opens, and typing and undo work
- **Terminal > New Terminal** gives a working prompt. This proves the native `node-pty` module was built for the right Electron version

- [ ] **Step 6: Write `docs/reference/vscode.md`**

````markdown
# VS Code reference build

VS Code (Code-OSS) is the reference for how features look and behave. It is not our code base.

| | |
| --- | --- |
| Tag | `1.150.0` |
| Commit | `c1c08d4bc39acf595a956a93846b9cd257d466af` |
| Checkout | `.opensrc/vscode` (gitignored, shallow) |
| Electron | 43.8.13 |
| Licence | MIT, see `LICENSE.txt` in the checkout |

Cite upstream files relative to the checkout, for example
`src/vs/editor/common/model/pieceTreeTextBuffer/pieceTreeBase.ts`. They always mean this tag.
Code or tests ported from upstream keep its MIT notice.

## Prerequisites

- Node.js 24.x, at least 24.22.3
- pnpm 11 or newer; it switches to the pinned 12.16.0 by itself
- Python 3.13, used only by `node-gyp` to compile VS Code's native modules
- Visual Studio Build Tools 2022 with the C++ tools, Windows SDK 26100, and the
  Spectre-mitigated runtime, ATL and MFC libraries for x64/x86

## Build

Run in PowerShell from the repo root:

```powershell
git clone --depth 1 --branch 1.150.0 https://github.com/microsoft/vscode.git .opensrc/vscode
cd .opensrc\vscode
$env:PNPM_CONFIG_FROZEN_LOCKFILE = 'true'
pnpm install
pnpm run compile
```

If GitHub rate-limits a download, set `$env:GITHUB_TOKEN = gh auth token` and retry.

## Run

```powershell
.\.opensrc\vscode\scripts\code.bat D:\path\to\project
```

It runs next to stock VS Code. Settings live in `%APPDATA%\code-oss-dev` and extensions in
`%USERPROFILE%\.vscode-oss-dev`, so the two never share state.

## Comparing with stock VS Code

Stock VS Code updates itself and drifts from this tag. For behaviour, the reference build decides.
For measurements, use stock VS Code, because a development build is slower and uses more memory.
Record the version from `code --version` with every measurement.

## Moving to a newer tag

Move deliberately, never automatically. With `1.151.0` as the example:

```powershell
cd .opensrc\vscode
git fetch --depth 1 origin tag 1.151.0
git diff --stat 1.150.0 1.151.0 -- src/vs/editor
git switch --detach 1.151.0
Get-Content .nvmrc
$env:PNPM_CONFIG_FROZEN_LOCKFILE = 'true'
pnpm install
pnpm run compile
```

Then update the table and commands in this file and the pin in the design document, and review the
diff for the modules we have already ported.

## Cargo

The checkout contains Rust code of its own (`cli/Cargo.toml`). The workspace added in P03 must list
`.opensrc` under `exclude`.
````

- [ ] **Step 7: Record the pin in the design document**

In `docs/design/XSCode design document.md`, line 38, replace:

```markdown
- **Reference, not source.** Pin one VS Code tag (for example 1.150.0) and build Code-OSS to run side by side. Each module names the upstream files it follows in its header.
```

with:

```markdown
- **Reference, not source.** VS Code is pinned to tag 1.150.0, and Code-OSS is built from it to run side by side (see `docs/reference/vscode.md`). Each module names the upstream files it follows in its header.
```

- [ ] **Step 8: Check the diff and commit**

```powershell
git add docs/reference/vscode.md "docs/design/XSCode design document.md"
git status --short
git commit -m "Document the pinned VS Code reference build"
```

Expect: one added and one modified file, and nothing from `.opensrc`.

- [ ] **Step 9: Merge the phase to `main`**

Only after step 5 passed completely:

```powershell
git switch main
git merge --ff-only p01-reference-build
git branch -d p01-reference-build
```

---

## Done when

Code-OSS runs from source next to stock VS Code (Task 3 step 5), and `docs/reference/vscode.md` on `main` is enough to repeat it on a clean machine.

## Not in this phase

- Dev Drive setup, Rust, `rust-lld` and `cargo-zigbuild` (P02)
- Cargo workspace, CI and a git remote (P03)
- Measuring VS Code (P04)
- Cloning rscode, the second reference
