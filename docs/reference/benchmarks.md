# Benchmarks

`crates/bench` measures an editor's startup time, idle memory and idle CPU, with the editor and
the language servers it starts counted separately. P04 used it to measure VS Code; later phases
re-run it against our app and compare with the targets in the design document (Baselines and
targets).

## What is measured

| Metric | Definition |
| --- | --- |
| Startup to window | Spawning the editor's exe to the first visible top-level window whose title contains the scenario's `title` and whose owner is in the editor's process tree |
| VS Code startup | VS Code's own `ellapsed` from `--prof-append-timers`: `code/didStartMain` to `code/didStartWorkbench` |
| Editor idle memory | After the window shows, wait 120 s, then sample every 5 s for 300 s. Mean of the editor processes' private memory: Windows tree plus, for WSL projects, the `vscode-server` processes |
| Editor peak | The largest single sample of the same sum |
| Language servers | The same, for processes that `crates/bench/src/classify.rs` marks as language servers |
| Idle CPU | CPU time spent in the 300 s window ÷ wall time, in % of one core |

Private memory is private bytes (commit charge) on Windows and PSS on Linux. Not counted: the
WSL VM itself (`vmmem`), which our agent will share, and processes that start and exit inside
the sampling window. Startup runs: 1 warm-up and 10 measured; idle runs: 3. The report shows
medians, and for startup the range.

## Layout

Everything machine-specific lives outside the repo, because the repo is public:

| Path | What |
| --- | --- |
| `D:\bench\vscode-1.150.0\` | VS Code 1.150.0 release zip; it never updates itself |
| `D:\bench\profiles\bare\` | User data and extensions: only the WSL extension, built-ins on |
| `D:\bench\profiles\daily\` | The everyday extensions plus the WSL extension |
| `D:\bench\p04.json` | Scenarios; the format is `crates/bench/scenarios.example.json` |
| `D:\bench\results\*.jsonl` | Results, one JSON record per line |
| `~/.vscode-server` in Ubuntu-26.04 | Belongs to the benchmarks. `extensions` is a symlink each WSL scenario points at `extensions-bare` or `extensions-daily` |
| `~/.cache/xscode-bench/bench` in Ubuntu-26.04 | The musl build of `bench`, which samples the WSL side |

Both profiles have the same `settings.json` (no restored windows or startup editor, no update
checks or telemetry, no workspace trust prompt), so they differ only in extensions.

## Set up

```powershell
pwsh -NoProfile -File scripts/bench-vscode.ps1
cargo build --release -p app -p bench
cargo zigbuild -p bench --target x86_64-unknown-linux-musl --release
wsl -d Ubuntu-26.04 --exec bash -lc "mkdir -p ~/.cache/xscode-bench && cp /mnt/d/repos/xscode/target/x86_64-unknown-linux-musl/release/bench ~/.cache/xscode-bench/bench"
```

On a machine without `~/.vscode-server`, create the two extension folders and the symlink before
the first WSL run:

```powershell
wsl -d Ubuntu-26.04 --exec bash -lc "mkdir -p ~/.vscode-server/extensions-bare ~/.vscode-server/extensions-daily && ln -sfn extensions-bare ~/.vscode-server/extensions"
```

After the first WSL start has installed the server, install the daily extensions that run on the
workspace side: those whose `package.json` has a `main` and no `extensionKind`, or lists
`workspace` first. On 2026-12-15 that was GitLens, EditorConfig, Container Tools and oxc:

```powershell
wsl -d Ubuntu-26.04 --exec bash -lc 'S=$(ls -d ~/.vscode-server/bin/*/bin/code-server | head -1); for id in eamodio.gitlens editorconfig.editorconfig ms-azuretools.vscode-containers oxc.oxc-vscode; do $S --extensions-dir ~/.vscode-server/extensions-daily --install-extension $id; done'
```

WSL scenarios open the project with `--remote wsl+Ubuntu-26.04 <folder> <file>`. Passing
`--folder-uri` and `--file-uri` together makes VS Code 1.150.0 exit with -1 before it opens a
window.

## Run

Close other programs, plug the laptop in, and leave the machine alone: a full run takes about
three hours.

```powershell
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p04.json --out D:\bench\results\<name>.jsonl
& $bench idle --config D:\bench\p04.json --out D:\bench\results\<name>.jsonl
& $bench report D:\bench\results\<name>.jsonl
```

`--scenario <name>` (repeatable) runs only some scenarios. Records are appended, so a rerun into
the same file adds to the medians: write reruns to a new file.

## Checking what is counted

```powershell
& $bench windows --title "Visual Studio Code"          # which windows exist, and their owners
& $bench sample --matches "profiles\daily" --table      # the Windows processes and their category
wsl -d Ubuntu-26.04 --exec /home/<user>/.cache/xscode-bench/bench sample --matches .vscode-server/ --table
```

A language server listed as `editor` needs a marker in `crates/bench/src/classify.rs`.

## Re-running in later phases

Phases that touch rendering, files or memory run `startup` and `idle` for the `xscode-app`
scenario with a source file as its last argument (since P07; now `D:\bench\p09.json`, which waits
until the title names the file), and, once our app opens folders, scenarios for the same three
projects. Compare the report with the targets. Re-measure VS Code only when the pinned tag moves.

The `xscode-app` scenario passes `--user-data-dir D:\bench\profiles\xscode\user-data`, so runs
never read or write the app's real state. Since P05 the window reopens where it was last closed
in that folder; the harness ends the app with `taskkill /F`, which saves nothing, so the placement
stays as it was first saved.

## Scrolling

```powershell
cargo run --release -p ui --example scroll
```

Scrolls 10,000 lines for 10 seconds and prints the time between frames. A frame is late when it
takes more than 1.5 screen refreshes; up to 1 % late counts as smooth. Keep the window in view:
Windows draws no frames for a hidden window.
