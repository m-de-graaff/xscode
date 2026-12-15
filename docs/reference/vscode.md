# VS Code reference

VS Code is the reference for how features look and behave. It is not our code base. We read its
source and watch the running product; we do not build it.

| | |
| --- | --- |
| Tag | `1.150.0` |
| Commit | `c1c08d4bc39acf595a956a93846b9cd257d466af` |
| Checkout | `.opensrc/vscode` (gitignored, shallow, source only) |
| Licence | MIT, see `LICENSE.txt` in the checkout |

Cite upstream files relative to the checkout, for example
`src/vs/editor/common/model/pieceTreeTextBuffer/pieceTreeBase.ts`. They always mean this tag.
Code or tests ported from upstream keep its MIT notice.

## Get the source

```powershell
git clone --depth 1 --branch 1.150.0 https://github.com/microsoft/vscode.git .opensrc/vscode
git -C .opensrc/vscode rev-parse HEAD   # must print the commit above
```

The checkout is read-only reference material. Do not run `pnpm install` in it unless you are
building it (see below).

## Watching the behaviour

Stock VS Code 1.150.0 is built from exactly this commit, so it is the running reference. Stock
VS Code updates itself, and once it has moved past this tag, what it does may no longer match the
source. In that case, run the pinned release next to it from the portable zip, which does not
update itself:

- Zip: https://update.code.visualstudio.com/1.150.0/win32-x64-archive/stable
- Unpack it anywhere outside the repo and create an empty `data` folder next to `Code.exe`. That
  keeps its settings and extensions separate from the installed VS Code.

For measurements (P04), use the release build, never a development build. Record the version
from `code --version` with every measurement.

## Building from source (only when needed)

Build only when you need something the release cannot give you: stepping through VS Code's
internals in a debugger, adding logging to its sources, or running its own tests. It costs about
6 GB and hundreds of thousands of small files, which Sophos scans one by one: the first attempt
took over 6 hours and was stopped before it finished.

Needs Node.js 24.x (at least 24.22.3), pnpm 11 or newer (it switches to the pinned 12.16.0),
Python 3.13, and Visual Studio Build Tools 2022 with the Spectre-mitigated runtime, ATL and MFC
libraries. All of these are installed on this machine. Then, from the checkout:

```powershell
$env:PNPM_CONFIG_FROZEN_LOCKFILE = 'true'
pnpm install
pnpm run compile
.\scripts\code.bat D:\path\to\project
```

Ask IT for an antivirus exclusion for the checkout and the pnpm store first. When done, restore
the checkout to source only with `git -C .opensrc/vscode status --ignored` and delete what it
lists.

## Moving to a newer tag

Move deliberately, never automatically. With `1.151.0` as the example:

```powershell
cd .opensrc\vscode
git fetch --depth 1 origin tag 1.151.0
git diff --stat 1.150.0 1.151.0 -- src/vs/editor
git switch --detach 1.151.0
```

Then update the table in this file and the pin in the design document, and review the diff for
the modules we have already ported.

## Cargo

The checkout contains Rust code of its own (`cli/Cargo.toml`). The workspace added in P03 must
list `.opensrc` under `exclude`.
