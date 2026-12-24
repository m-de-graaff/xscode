# P28 Agent Skeleton Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** the app connects to a WSL distro that has never seen it: it installs the agent there, starts it through `wsl.exe`, shakes hands with it, and replaces it after an update, with no manual steps.

**Architecture:** `app.exe` carries the agent, a static Linux program that its build script builds. A new module `backend::remote` has a `Host`, the command that runs another command on a system (`wsl.exe -d <distro> --cd ~ --exec`), and `connect`, which starts the agent with a small `sh` script, sends the program over standard input when it is missing, and gives P27's `Connection`. The agent answers one request so far, `agent/about`; P29 adds files.

**Tech stack:** Rust 1.100.1, edition 2024. No new crate in the graph: `tokio` 1.54.2 gets the features `process` and `time` (backend) and `io-std` (agent), and the app's build script uses `sha2` 0.11.3. WSL 2.7.11.

**Design source:** `docs/design/XSCode design document.md`: the P28 row ("musl agent binary, deploy into the distro, start via `wsl.exe`, handshake, auto-upgrade" / "The app connects to a fresh distro with no manual steps") and "The agent" under "WSL support".

**This plan is a hypothesis.** Its code was built and run against real WSL distros on this machine, but not in CI, and nothing in the window uses it yet. Where it turns out wrong, change it and note it under "Changes made while building".

## Decisions made while planning

| Question | Answer |
| --- | --- |
| **How this plan was made** | As P27: built and tested first in a scratch clone outside the repo, a test commit and an implementation commit per task, the blocks generated from those commits. |
| **How the app gets the agent** | It is in `app.exe` (`include_bytes!`), as the design wants one binary. It is 1.0 MB. `crates/app/build.rs` runs a second cargo for it, always as a stripped release, with a target folder of its own because the first cargo has locked the usual one. A clean build of it is part of the first build of `app`, and it runs again only when the agent's sources change. |
| **No Zig** | The agent and its crates are pure Rust, so `rust-lld` links them with the musl that comes with Rust's target. `cargo-zigbuild` and Zig are not on this machine and no longer needed. A crate that builds C code would change that. |
| **What an upgrade is** | The folder is `~/.xscode-server/<version>-<hash>`, with the hash of the program. The version alone is `0.0.0` in every build of today. So an app only meets its own agent, and an upgrade is an agent that is not there yet. The versions in the handshake stay as a second guard. |
| **Old agents** | A new installation removes the other folders in `~/.xscode-server`. An agent that still runs for another window goes on, as Linux keeps a deleted program that runs. Two builds used in turn install themselves each time, which costs about 0.3 s. |
| **Installing** | `sh` reads the program from standard input into a temporary file, checks its size, and renames it. No `\\wsl$`, no `/mnt/c`, which a distro can have turned off, and nothing to download. The folder is for the user only (`umask 077`). |
| **Is it there?** | The start script compares the size as well. After a crash of the VM a file can have its name and no content. It answers "not there" with exit code 97, so no text of a shell is interpreted. |
| **`--exec`, not `--`** | Without the login shell of the user, whose start files can print text or take seconds. The environment of the login shell is P33. |
| **`--cd ~`** | The folder of the app can be on a drive that the distro does not have, and `wsl.exe` then prints a warning. |
| **Time limit** | 60 s per step. Distros of this size started in 1 to 3 s here, but a cold VM on a busy machine takes longer. |
| **Who uses it** | `app --check-wsl <distro>`: connects, prints what the agent says and stops, without a window. It is the check of "Done when" with the real program. The window gets it with P29 and P31. |
| **One agent per distro** | One `connect` is one agent for now. Sharing it between windows needs windows on a distro: P31. |
| **ARM** | Only x86_64, as the app itself. The script says so on another processor. |

## VS Code tests ported

None. The part of VS Code that installs its server in WSL is in the Remote - WSL extension, whose source is not open.

## Global Constraints

- Rust `1.100.1`, edition 2024. Do not change the pins.
- `backend` and `agent` stay free of GPUI and build on Linux (`scripts/check-gpui-boundary.ps1`).
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass.
- No test that CI runs uses the network, a window or `wsl.exe`. Tests of the scripts run a real `sh` with a temporary home folder, on Linux only. A test that waits has a limit.
- The agent prints nothing on its standard output but the protocol.
- `wsl.exe` never opens a console window (`CREATE_NO_WINDOW`).
- Do not install anything in the user's own distros while testing. Use a distro of your own, and remove it.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. A new file's Step 1 gives only its tests; Step 3 gives the rest. `Cargo.lock` is in the blocks.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, with no co-author trailers of any kind.
- No benchmark: P28 does not end a milestone.
- Commands are PowerShell 7 from `D:\dev\xscode`. Open no visible console window.
- Ask the user before merging the PR. After it merges, delete its branch locally and on `origin`, and prune.

## Starting state (checked 2026-12-24)

| Need | State |
| --- | --- |
| `main` | At `79614be` (P27), clean but for this plan. Work on `feat/p28-agent-skeleton`. |
| `crates/agent` | Prints its version. CI's `linux` job runs it without arguments and checks that line, which stays so. |
| `backend::protocol` | P27's `Connection`, `Service`, `serve`. No program uses it. |
| Distros | `Ubuntu-24.04` (the default) and `docker-desktop`. The reference docs name `Ubuntu-26.04`, which is not here. |
| Linker | `cargo build` links here without the Visual Studio dev shell. |
| This plan | At the last commit: the agent's 12 Linux tests passed in an Alpine distro, and the connect tests ran 92 times, four at a time, without a failure. The tests of `app`, `agent` and `backend --lib` passed on Windows. `check-wsl-agent.ps1` passed with Alpine and with Ubuntu 24.04. Of seven deliberate mistakes in `remote.rs` five made a test fail. The two that did not: writing the program in place and not by a rename, which only a crash in the middle shows, and a limit of years, because the test's clock jumps. Clippy (whole workspace), `cargo fmt --check`, `cargo deny` and the boundary check were clean. The rest of the workspace's tests are in Task 4. **Not tried:** CI, where `rust-lld` now links the musl agent on Linux too. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/backend/src/remote.rs` (new) | `Host`, `Agent`, `connect`, `ConnectError`, the two scripts, the request `About` |
| `crates/agent/src/main.rs` | `--stdio`: serve the app. Without it: the line that CI checks |
| `crates/agent/tests/stdio.rs` (new) | The agent as a program, on every system |
| `crates/agent/tests/connect.rs` (new) | Install, start, upgrade and repair, on Linux |
| `crates/app/build.rs` | Builds the agent and gives its id |
| `crates/app/src/agent.rs` (new) | The agent in the app, and `--check-wsl` |
| `crates/app/src/main.rs` | The argument |
| `crates/backend/src/protocol/handshake.rs`, `protocol.rs` | `plain_text`, also for errors beside the protocol |
| `.cargo/config.toml` | `rust-lld` for musl |
| `scripts/test-linux.ps1` (new) | Runs Linux tests from Windows, in a distro |
| `scripts/check-wsl-agent.ps1` (new) | The "Done when", in a new distro |
| `README.md`, `docs/design/…`, `docs/reference/…` | What was built |

---

### Task 1: The agent talks to the app over its standard input and output

`agent --stdio` serves P27's protocol until the app closes its input, and answers `agent/about`. It ends with `process::exit`, because tokio reads standard input on a thread that cannot be stopped. The linker for musl and the script that runs Linux tests from Windows come along, for Task 2.

**Files:**
- Create: `crates/backend/src/remote.rs`, `scripts/test-linux.ps1`
- Modify: `crates/agent/Cargo.toml`, `crates/agent/src/main.rs`, `crates/backend/src/lib.rs`, `.cargo/config.toml`, `Cargo.lock`
- Test: `crates/agent/tests/stdio.rs`

**Interfaces:**
- Consumes: P27's `backend::protocol::{Connection, Request, Service, serve, ProtocolError}`.
- Produces: `agent --stdio`; `pub struct backend::remote::About {}` with `Reply = AboutReply { pub system: String, pub program: String }` and `Error = String`; `scripts/test-linux.ps1 -Distro <name> -Package <crates> [-Filter <text>]`.

- [ ] **Step 1: Make the branch and commit this plan**

```powershell
git switch -c feat/p28-agent-skeleton
git add docs/plans/2026-12-24-p28-agent-skeleton.md
git commit -m "docs: the plan of P28, the agent skeleton"
```

- [ ] **Step 2: Write the failing tests**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index 775c054..cec44fe 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -80,6 +80,10 @@ dependencies = [
 [[package]]
 name = "agent"
 version = "0.0.0"
+dependencies = [
+ "backend",
+ "tokio",
+]
 
 [[package]]
 name = "aho-corasick"
diff --git a/crates/agent/Cargo.toml b/crates/agent/Cargo.toml
index 209516e..e7d544a 100644
--- a/crates/agent/Cargo.toml
+++ b/crates/agent/Cargo.toml
@@ -6,6 +6,11 @@ rust-version.workspace = true
 publish.workspace = true
 
 [dependencies]
+backend.workspace = true
+tokio = { version = "1.54.2", features = ["io-std", "rt"] }
+
+[dev-dependencies]
+tokio = { version = "1.54.2", features = ["io-util", "macros", "process", "time"] }
 
 [lints]
 workspace = true
diff --git a/crates/agent/tests/stdio.rs b/crates/agent/tests/stdio.rs
new file mode 100644
index 0000000..f594c17
--- /dev/null
+++ b/crates/agent/tests/stdio.rs
@@ -0,0 +1,61 @@
+//! The agent as a program of its own, which talks over its standard input and output.
+
+use std::process::Stdio;
+use std::time::Duration;
+
+use backend::protocol::Connection;
+use backend::remote::About;
+use tokio::io::{AsyncReadExt, AsyncWriteExt};
+use tokio::process::{Child, Command};
+use tokio::time::timeout;
+
+fn agent() -> Child {
+    // `scripts/test-linux.ps1` runs this program on another system than the one that built it.
+    let program = std::env::var("CARGO_BIN_EXE_agent");
+    Command::new(program.unwrap_or_else(|_| env!("CARGO_BIN_EXE_agent").to_owned()))
+        .arg("--stdio")
+        .stdin(Stdio::piped())
+        .stdout(Stdio::piped())
+        .stderr(Stdio::piped())
+        .kill_on_drop(true)
+        .spawn()
+        .unwrap()
+}
+
+/// A test that waits for something that does not come fails.
+async fn soon<T>(future: impl Future<Output = T>) -> T {
+    timeout(Duration::from_secs(20), future)
+        .await
+        .expect("it takes too long")
+}
+
+#[tokio::test]
+async fn it_says_what_it_is_and_stops_with_the_app() {
+    let mut agent = agent();
+    let (read, write) = (agent.stdout.take().unwrap(), agent.stdin.take().unwrap());
+    let app = soon(Connection::connect(read, write, "app 1"))
+        .await
+        .unwrap();
+    assert_eq!(app.agent().version, env!("CARGO_PKG_VERSION"));
+
+    let about = soon(app.call(&About {})).await.unwrap();
+    let system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
+    assert_eq!(about.system, system);
+    assert!(about.program.contains("agent"), "{}", about.program);
+
+    drop(app);
+    assert!(soon(agent.wait()).await.unwrap().success());
+}
+
+#[tokio::test]
+async fn an_app_that_makes_no_sense_ends_it_with_an_error() {
+    let mut agent = agent();
+    // The input stays open: the agent does not wait for its end.
+    let mut write = agent.stdin.take().unwrap();
+    write.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
+    assert_eq!(soon(agent.wait()).await.unwrap().code(), Some(1));
+    let mut said = String::new();
+    let mut errors = agent.stderr.take().unwrap();
+    soon(errors.read_to_string(&mut said)).await.unwrap();
+    assert!(said.contains("GET / HTTP/1.1"), "{said}");
+}
```

- [ ] **Step 3: Run them, confirm they fail**

```powershell
cargo test -p agent
```

Expect: FAIL to compile: ``unresolved import `backend::remote` ``.

- [ ] **Step 4: Implement**

```diff
diff --git a/.cargo/config.toml b/.cargo/config.toml
index 257f908..76453b2 100644
--- a/.cargo/config.toml
+++ b/.cargo/config.toml
@@ -2,3 +2,8 @@
 # libraries and the Windows SDK from Build Tools 2022.
 [target.x86_64-pc-windows-msvc]
 linker = "rust-lld.exe"
+
+# The agent, also from Windows. rust-lld and the musl libc both come with the toolchain, so there is
+# no C compiler or Zig to install.
+[target.x86_64-unknown-linux-musl]
+linker = "rust-lld"
diff --git a/crates/agent/src/main.rs b/crates/agent/src/main.rs
index ec89394..46d3994 100644
--- a/crates/agent/src/main.rs
+++ b/crates/agent/src/main.rs
@@ -1,15 +1,61 @@
+//! The program that works next to the code, inside WSL and later on other systems. The app starts
+//! it with `--stdio` and talks to it over its standard input and output, so nothing else may be
+//! printed there.
+
+use backend::protocol::{ProtocolError, Service, serve};
+use backend::remote::{About, AboutReply};
+
+const VERSION: &str = env!("CARGO_PKG_VERSION");
+
+/// The system and the processor that this agent is built for.
+fn system() -> String {
+    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
+}
+
 /// One line that says which agent build is running, and where.
 fn banner() -> String {
-    format!(
-        "agent {} on {} {}",
-        env!("CARGO_PKG_VERSION"),
-        std::env::consts::OS,
-        std::env::consts::ARCH
-    )
+    format!("agent {VERSION} on {}", system())
+}
+
+fn service() -> Service {
+    Service::new().on_call(|_: About| async {
+        let program = std::env::current_exe().map_err(|err| err.to_string())?;
+        Ok(AboutReply {
+            system: system(),
+            program: program.to_string_lossy().into_owned(),
+        })
+    })
+}
+
+/// Answers the app until it lets go.
+fn stdio() -> Result<(), ProtocolError> {
+    // One thread is enough: work that takes long goes to the threads of `spawn_blocking`.
+    let runtime = tokio::runtime::Builder::new_current_thread().build()?;
+    runtime.block_on(serve(
+        tokio::io::stdin(),
+        tokio::io::stdout(),
+        VERSION,
+        &service(),
+    ))
 }
 
 fn main() {
-    println!("{}", banner());
+    if std::env::args_os()
+        .nth(1)
+        .is_none_or(|arg| arg != "--stdio")
+    {
+        println!("{}", banner());
+        return;
+    }
+    let code = match stdio() {
+        Ok(()) => 0,
+        Err(error) => {
+            eprintln!("{error}");
+            1
+        }
+    };
+    // A thread of tokio may still wait for input, and would hold up a normal end.
+    std::process::exit(code);
 }
 
 #[cfg(test)]
diff --git a/crates/backend/src/lib.rs b/crates/backend/src/lib.rs
index c95166b..6ecca19 100644
--- a/crates/backend/src/lib.rs
+++ b/crates/backend/src/lib.rs
@@ -5,6 +5,7 @@
 
 mod local;
 pub mod protocol;
+pub mod remote;
 mod watch;
 
 use std::path::{Path, PathBuf};
diff --git a/crates/backend/src/remote.rs b/crates/backend/src/remote.rs
new file mode 100644
index 0000000..528dd63
--- /dev/null
+++ b/crates/backend/src/remote.rs
@@ -0,0 +1,23 @@
+//! The agent on another system: what it can be asked.
+
+use serde::{Deserialize, Serialize};
+
+use crate::protocol::Request;
+
+/// Asks the agent what it is and where it runs.
+#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
+pub struct About {}
+
+#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
+pub struct AboutReply {
+    /// The system and the processor: `linux x86_64`.
+    pub system: String,
+    /// The path of the program of the agent.
+    pub program: String,
+}
+
+impl Request for About {
+    const METHOD: &'static str = "agent/about";
+    type Reply = AboutReply;
+    type Error = String;
+}
diff --git a/scripts/test-linux.ps1 b/scripts/test-linux.ps1
new file mode 100644
index 0000000..ca75831
--- /dev/null
+++ b/scripts/test-linux.ps1
@@ -0,0 +1,41 @@
+<#
+.SYNOPSIS
+Runs tests of the UI-free crates on Linux, in a WSL distro, from Windows.
+
+.DESCRIPTION
+Builds the tests here for x86_64-unknown-linux-musl and runs the programs in the distro, which needs
+no Rust. The tests work in the temporary folder of the distro.
+
+.EXAMPLE
+scripts/test-linux.ps1 -Distro Ubuntu-24.04 -Package agent
+#>
+param(
+    [Parameter(Mandatory)][string]$Distro,
+    [Parameter(Mandatory)][string[]]$Package,
+    # Only tests with this in their name.
+    [string]$Filter = ''
+)
+$ErrorActionPreference = 'Stop'
+$env:WSL_UTF8 = '1'
+
+$packages = $Package | ForEach-Object { '-p', $_ }
+$messages = cargo test --locked --no-run --target x86_64-unknown-linux-musl @packages --message-format json-render-diagnostics
+if ($LASTEXITCODE -ne 0) { throw 'cargo test --no-run failed' }
+$programs = $messages | ConvertFrom-Json | Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable }
+
+function Get-LinuxPath([string]$path) {
+    $linux = wsl.exe -d $Distro --exec wslpath -a ($path -replace '\\', '/')
+    if ($LASTEXITCODE -ne 0) { throw "wslpath failed for ${path}: $linux" }
+    $linux
+}
+
+# What cargo tells the tests of a package about its programs, whose paths are other ones in there.
+$variables = @($programs | Where-Object { -not $_.profile.test } |
+    ForEach-Object { "CARGO_BIN_EXE_$($_.target.name)=$(Get-LinuxPath $_.executable)" })
+$failed = 0
+foreach ($test in $programs | Where-Object { $_.profile.test }) {
+    "== $($test.target.name)"
+    wsl.exe -d $Distro --cd /tmp --exec env @variables (Get-LinuxPath $test.executable) $Filter
+    if ($LASTEXITCODE -ne 0) { $failed++ }
+}
+if ($failed) { throw "$failed of the test programs failed" }
```

- [ ] **Step 5: Run them, confirm they pass**

```powershell
cargo test -p agent
cargo clippy -p agent -p backend --all-targets -- -D warnings
```

Expect: 1 and 2 tests pass. Clippy is clean.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
git add -A
git commit -m "feat(agent): talk to the app over stdin and stdout"
```

### Task 2: The app starts, installs and upgrades the agent on another system

`connect` runs the start script. Exit code 97 means that the agent is not there: it is sent, and started again. Any other end becomes an error in the words of the system. The tests use `env HOME=<temporary folder>` as the host, so the scripts are the real ones.

**Files:**
- Modify: `crates/backend/src/remote.rs`, `crates/backend/src/protocol.rs`, `crates/backend/src/protocol/handshake.rs`, `crates/backend/Cargo.toml`, `crates/agent/Cargo.toml`, `Cargo.lock`
- Test: `crates/agent/tests/connect.rs`, in `remote.rs`

**Interfaces:**
- Consumes: Task 1's `agent --stdio`, `About`, `scripts/test-linux.ps1`.
- Produces, in `backend::remote`: `pub struct Agent<'a> { pub id: &'a str, pub bytes: &'a [u8] }`, `Host::new(program: &str, args: &[&str]) -> Host`, `Host::wsl(distro: &str) -> Host`, `pub async fn connect(host: &Host, agent: &Agent<'_>, version: &str) -> Result<Connection, ConnectError>`, `pub enum ConnectError { Launch(String, String), Install(String), Start(String), Protocol(ProtocolError), TimedOut }`; in `backend::protocol`: `pub(crate) fn plain_text(bytes: &[u8]) -> String`.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index cec44fe..9bf62aa 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -82,6 +82,7 @@ name = "agent"
 version = "0.0.0"
 dependencies = [
  "backend",
+ "tempfile",
  "tokio",
 ]
 
diff --git a/crates/agent/Cargo.toml b/crates/agent/Cargo.toml
index e7d544a..35f761c 100644
--- a/crates/agent/Cargo.toml
+++ b/crates/agent/Cargo.toml
@@ -10,7 +10,8 @@ backend.workspace = true
 tokio = { version = "1.54.2", features = ["io-std", "rt"] }
 
 [dev-dependencies]
-tokio = { version = "1.54.2", features = ["io-util", "macros", "process", "time"] }
+tempfile = "3.27.0"
+tokio = { version = "1.54.2", features = ["io-util", "macros", "process", "test-util", "time"] }
 
 [lints]
 workspace = true
diff --git a/crates/agent/tests/connect.rs b/crates/agent/tests/connect.rs
new file mode 100644
index 0000000..54628bd
--- /dev/null
+++ b/crates/agent/tests/connect.rs
@@ -0,0 +1,175 @@
+//! The app connects to a system where the agent was never installed, or another one. Here that
+//! system is this one, with another home folder.
+#![cfg(unix)]
+
+use std::fs;
+use std::os::unix::fs::{MetadataExt, PermissionsExt};
+use std::path::PathBuf;
+use std::time::{Duration, Instant};
+
+use backend::protocol::Connection;
+use backend::remote::{About, Agent, ConnectError, Host, connect};
+use tempfile::TempDir;
+
+struct System {
+    home: TempDir,
+    agent: Vec<u8>,
+}
+
+impl System {
+    fn new() -> Self {
+        // `scripts/test-linux.ps1` runs this program on another system than the one that built it.
+        let program = std::env::var("CARGO_BIN_EXE_agent")
+            .unwrap_or_else(|_| env!("CARGO_BIN_EXE_agent").to_owned());
+        System {
+            home: TempDir::new().unwrap(),
+            agent: fs::read(program).unwrap(),
+        }
+    }
+
+    fn host(&self) -> Host {
+        let home = format!("HOME={}", self.home.path().display());
+        Host::new("env", &[&home])
+    }
+
+    async fn connect(&self, id: &str) -> Result<Connection, ConnectError> {
+        let agent = Agent {
+            id,
+            bytes: &self.agent,
+        };
+        connect(&self.host(), &agent, "app 1").await
+    }
+
+    /// Where the agent `id` is installed.
+    fn program(&self, id: &str) -> PathBuf {
+        self.home
+            .path()
+            .join(".xscode-server")
+            .join(id)
+            .join("agent")
+    }
+
+    /// The names in the folder of the agents.
+    fn installed(&self) -> Vec<String> {
+        let entries = fs::read_dir(self.home.path().join(".xscode-server")).unwrap();
+        let mut names: Vec<_> = entries
+            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
+            .collect();
+        names.sort();
+        names
+    }
+}
+
+async fn program_of(app: &Connection) -> PathBuf {
+    app.call(&About {}).await.unwrap().program.into()
+}
+
+#[tokio::test]
+async fn a_new_system_gets_the_agent() {
+    let system = System::new();
+    let app = system.connect("1").await.unwrap();
+    let program = system.program("1");
+    assert_eq!(program_of(&app).await, program);
+    // Only the user can read, change or run it, and nothing else is left there.
+    let folder = program.parent().unwrap();
+    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
+    for path in [program.as_path(), folder] {
+        let mode = fs::metadata(path).unwrap().permissions().mode();
+        assert_eq!(mode & 0o777, 0o700, "{}", path.display());
+    }
+}
+
+#[tokio::test]
+async fn an_agent_that_is_there_is_not_installed_again() {
+    let system = System::new();
+    drop(system.connect("1").await.unwrap());
+    let before = fs::metadata(system.program("1")).unwrap().ino();
+    let app = system.connect("1").await.unwrap();
+    assert_eq!(program_of(&app).await, system.program("1"));
+    assert_eq!(fs::metadata(system.program("1")).unwrap().ino(), before);
+}
+
+#[tokio::test]
+async fn another_version_replaces_the_agent_and_leaves_a_running_one_alone() {
+    let system = System::new();
+    let old = system.connect("1").await.unwrap();
+    let new = system.connect("2").await.unwrap();
+    assert_eq!(program_of(&new).await, system.program("2"));
+    assert_eq!(system.installed(), ["2"]);
+    // The other window still works.
+    assert!(old.call(&About {}).await.is_ok());
+}
+
+#[tokio::test]
+async fn a_damaged_agent_is_installed_again() {
+    let system = System::new();
+    drop(system.connect("1").await.unwrap());
+    // As after a crash of the system: the name is there, and the content is not.
+    let empty = system.program("1").with_file_name("empty");
+    fs::write(&empty, "").unwrap();
+    fs::set_permissions(&empty, fs::Permissions::from_mode(0o700)).unwrap();
+    fs::rename(empty, system.program("1")).unwrap();
+    let app = system.connect("1").await.unwrap();
+    assert_eq!(program_of(&app).await, system.program("1"));
+}
+
+#[tokio::test]
+async fn two_windows_can_install_it_at_the_same_time() {
+    let system = System::new();
+    let (one, two) = tokio::join!(system.connect("1"), system.connect("1"));
+    // The second may have replaced the file of the first, whose agent still runs.
+    for app in [one.unwrap(), two.unwrap()] {
+        assert!(app.call(&About {}).await.is_ok());
+    }
+    let folder = system.program("1").with_file_name("");
+    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
+}
+
+#[tokio::test]
+async fn a_failed_installation_says_why() {
+    let system = System::new();
+    // A file where the folder has to be.
+    fs::write(system.home.path().join(".xscode-server"), "").unwrap();
+    let error = system.connect("1").await.err().unwrap();
+    assert!(matches!(error, ConnectError::Install(_)), "{error:?}");
+    assert!(error.to_string().contains(".xscode-server"), "{error}");
+}
+
+#[tokio::test]
+async fn an_agent_that_does_not_start_says_why() {
+    let mut system = System::new();
+    // Not a program of this system, and not a script either.
+    system.agent = b"\x7fELF".to_vec();
+    let error = system.connect("1").await.err().unwrap();
+    assert!(matches!(error, ConnectError::Start(_)), "{error:?}");
+    assert!(error.to_string().contains(".xscode-server/1"), "{error}");
+}
+
+#[tokio::test]
+async fn a_host_that_is_not_there_is_an_error() {
+    let system = System::new();
+    let agent = Agent {
+        id: "1",
+        bytes: &system.agent,
+    };
+    let error = connect(&Host::new("no-such-program", &[]), &agent, "app 1").await;
+    let error = error.err().unwrap();
+    assert!(matches!(error, ConnectError::Launch(..)), "{error:?}");
+    assert!(error.to_string().contains("no-such-program"), "{error}");
+}
+
+/// The clock of this test jumps ahead when there is nothing to do but wait.
+#[tokio::test(start_paused = true)]
+async fn a_host_that_says_nothing_is_given_up() {
+    let system = System::new();
+    let agent = Agent {
+        id: "1",
+        bytes: &system.agent,
+    };
+    let started = Instant::now();
+    // A shell that ignores the script that comes after this.
+    let host = Host::new("sh", &["-c", "exec sleep 1000"]);
+    let error = connect(&host, &agent, "app 1").await.err().unwrap();
+    assert_eq!(error, ConnectError::TimedOut);
+    assert!(started.elapsed() < Duration::from_secs(20));
+}
diff --git a/crates/backend/src/remote.rs b/crates/backend/src/remote.rs
index 528dd63..5173a2f 100644
--- a/crates/backend/src/remote.rs
+++ b/crates/backend/src/remote.rs
@@ -21,3 +21,30 @@ impl Request for About {
     type Reply = AboutReply;
     type Error = String;
 }
+
+#[cfg(test)]
+mod tests {
+    use super::Host;
+
+    #[test]
+    fn a_distro_runs_the_script_as_it_is() {
+        let command = Host::wsl("Ubuntu-24.04").command("exec \"$1\"", &["a b", "7"]);
+        let command = command.as_std();
+        assert_eq!(command.get_program(), "wsl.exe");
+        let args: Vec<_> = command.get_args().collect();
+        let expected = [
+            "-d",
+            "Ubuntu-24.04",
+            "--cd",
+            "~",
+            "--exec",
+            "/bin/sh",
+            "-c",
+            "exec \"$1\"",
+            "agent",
+            "a b",
+            "7",
+        ];
+        assert_eq!(args, expected);
+    }
+}
```

- [ ] **Step 2: Run them, confirm they fail**

```powershell
cargo test -p backend --lib
cargo check -p agent --tests --target x86_64-unknown-linux-musl
```

Expect: both FAIL to compile: ``unresolved import `super::Host` `` and ``unresolved imports `backend::remote::Agent`, `backend::remote::ConnectError`, …``.

- [ ] **Step 3: Implement**

```diff
diff --git a/crates/backend/Cargo.toml b/crates/backend/Cargo.toml
index 9b49818..834f814 100644
--- a/crates/backend/Cargo.toml
+++ b/crates/backend/Cargo.toml
@@ -16,9 +16,8 @@ notify = "9.0.0"
 rmp-serde = "1.3.1"
 serde = { version = "1.0.230", features = ["derive"] }
 thiserror = "2.0.21"
-tokio = { version = "1.54.2", features = ["io-util", "macros", "rt", "sync"] }
+tokio = { version = "1.54.2", features = ["io-util", "macros", "process", "rt", "sync", "time"] }
 trash = "5.4.2"
 
 [dev-dependencies]
 tempfile = "3.27.0"
-tokio = { version = "1.54.2", features = ["time"] }
diff --git a/crates/backend/src/protocol.rs b/crates/backend/src/protocol.rs
index 00b92a9..b5ef11f 100644
--- a/crates/backend/src/protocol.rs
+++ b/crates/backend/src/protocol.rs
@@ -21,6 +21,7 @@ use serde::Serialize;
 use serde::de::DeserializeOwned;
 
 pub use client::{Answers, Connection};
+pub(crate) use handshake::plain_text;
 pub use handshake::{Hello, PROTOCOL};
 pub use server::{Cancelled, Items, Service, serve};
 
diff --git a/crates/backend/src/protocol/handshake.rs b/crates/backend/src/protocol/handshake.rs
index 40015c1..787883d 100644
--- a/crates/backend/src/protocol/handshake.rs
+++ b/crates/backend/src/protocol/handshake.rs
@@ -73,7 +73,7 @@ async fn hear<R: AsyncRead + Unpin>(read: R) -> Result<(FrameReader<R>, Hello),
         let ended = read.read_buf(&mut space).await? == 0;
         if !MAGIC.starts_with(&magic) {
             magic.extend_from_slice(read.buffer());
-            return Err(ProtocolError::NotAnAgent(text(&magic)));
+            return Err(ProtocolError::NotAnAgent(plain_text(&magic)));
         }
         if ended {
             return Err(ProtocolError::Broken("It ended before it began.".into()));
@@ -89,9 +89,9 @@ async fn hear<R: AsyncRead + Unpin>(read: R) -> Result<(FrameReader<R>, Hello),
     }
 }
 
-/// What was said in place of a hello. `wsl.exe` writes its own errors in UTF-16, in the language of
+/// What was said in place of a hello, or beside it. `wsl.exe` writes its own errors in UTF-16, in the language of
 /// Windows, and the shell writes in UTF-8, so each line can be either.
-fn text(mut bytes: &[u8]) -> String {
+pub(crate) fn plain_text(mut bytes: &[u8]) -> String {
     let mut text = String::new();
     while !bytes.is_empty() {
         let (units, _) = bytes.as_chunks::<2>();
diff --git a/crates/backend/src/remote.rs b/crates/backend/src/remote.rs
index 5173a2f..5e520b5 100644
--- a/crates/backend/src/remote.rs
+++ b/crates/backend/src/remote.rs
@@ -1,8 +1,229 @@
-//! The agent on another system: what it can be asked.
+//! The agent on another system: how the app starts it there, puts it there first when it is
+//! missing, and what it can be asked. A [`Host`] is a way to run a command on that system:
+//! `wsl.exe` now, `ssh` and `docker exec` later.
+//!
+//! The app carries the agent as an [`Agent`], whose id is another one for every build. It is
+//! installed at `~/.xscode-server/<id>/agent`, so an app never meets the agent of another build.
+//! An upgrade is an agent with an id that is not there yet, and it removes the ones before it.
+
+use std::process::Stdio;
+use std::time::Duration;
 
 use serde::{Deserialize, Serialize};
+use tokio::io::{AsyncReadExt, AsyncWriteExt};
+use tokio::process::{Child, ChildStderr, Command};
+use tokio::task::JoinHandle;
+use tokio::time::timeout;
+
+use crate::protocol::{Connection, ProtocolError, Request, plain_text};
+
+/// How long a step may take. A distro that is not running starts first, which takes seconds.
+const LIMIT: Duration = Duration::from_secs(60);
+
+/// Starts the agent `$1` of `$2` bytes. The size tells a file that a crash of the system has left
+/// without its content.
+const START: &str = r#"
+agent=$HOME/.xscode-server/$1/agent
+[ -x "$agent" ] && [ "$(wc -c < "$agent")" -eq "$2" ] || exit 97
+exec "$agent" --stdio
+"#;
+
+/// The exit code of [`START`] when the agent is not there.
+const MISSING: i32 = 97;
 
-use crate::protocol::Request;
+/// Makes its input the agent `$1` of `$2` bytes. The name appears only once the file is whole.
+const INSTALL: &str = r#"
+set -e
+if [ "$(uname -m)" != x86_64 ]; then
+    echo "It is for x86_64, and this system is $(uname -m)." >&2
+    exit 1
+fi
+umask 077
+root=$HOME/.xscode-server
+mkdir -p "$root/$1"
+new=$root/$1/new.$$
+trap 'rm -f "$new"' EXIT
+cat > "$new"
+if [ "$(wc -c < "$new")" -ne "$2" ]; then
+    echo "Only a part of it arrived." >&2
+    exit 1
+fi
+chmod 700 "$new"
+mv -f "$new" "$root/$1/agent"
+for other in "$root"/*/; do
+    [ "$other" = "$root/$1/" ] || rm -rf "$other" || true
+done
+"#;
+
+/// The agent that this app carries.
+#[derive(Clone, Copy)]
+pub struct Agent<'a> {
+    /// The name of its folder: another one for every build.
+    pub id: &'a str,
+    /// The program, for Linux on x86_64.
+    pub bytes: &'a [u8],
+}
+
+/// A system to run the agent on, as the command that runs another command there.
+#[derive(Debug, Clone, PartialEq, Eq)]
+pub struct Host {
+    program: String,
+    args: Vec<String>,
+}
+
+impl Host {
+    /// `program` with `args` runs what comes after them on that system, without a shell, and passes
+    /// on its input, output and exit code.
+    pub fn new(program: &str, args: &[&str]) -> Self {
+        Host {
+            program: program.to_owned(),
+            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
+        }
+    }
+
+    /// A WSL distro, as its default user. `--cd ~`, because the folder of the app may be on a drive
+    /// that the distro does not have.
+    pub fn wsl(distro: &str) -> Self {
+        Host::new("wsl.exe", &["-d", distro, "--cd", "~", "--exec"])
+    }
+
+    /// Runs a script of `sh`, with `args` as `$1` and on.
+    fn command(&self, script: &str, args: &[&str]) -> Command {
+        let mut command = Command::new(&self.program);
+        command
+            .args(&self.args)
+            .args(["/bin/sh", "-c", script, "agent"])
+            .args(args)
+            .stdin(Stdio::piped())
+            .stdout(Stdio::piped())
+            .stderr(Stdio::piped())
+            .kill_on_drop(true);
+        #[cfg(windows)]
+        command.creation_flags(CREATE_NO_WINDOW);
+        command
+    }
+
+    fn spawn(&self, script: &str, args: &[&str]) -> Result<Child, ConnectError> {
+        self.command(script, args)
+            .spawn()
+            .map_err(|error| ConnectError::Launch(self.program.clone(), error.to_string()))
+    }
+}
+
+/// A program of the console, such as `wsl.exe`, opens no console window.
+#[cfg(windows)]
+const CREATE_NO_WINDOW: u32 = 0x0800_0000;
+
+/// Why there is no agent to talk to.
+#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
+pub enum ConnectError {
+    /// The program of the host, and why it does not run. Without WSL there is no `wsl.exe`.
+    #[error("{0} could not be started. {1}")]
+    Launch(String, String),
+    /// In the words of the host.
+    #[error("The agent could not be installed. {0}")]
+    Install(String),
+    /// In the words of the host: there is no such distro, or the agent does not run on it.
+    #[error("The agent did not start. {0}")]
+    Start(String),
+    #[error(transparent)]
+    Protocol(ProtocolError),
+    #[error("There was no answer within a minute.")]
+    TimedOut,
+}
+
+/// Starts the agent on `host` and shakes hands with it. An agent that is not there is installed
+/// first. `version` is that of the app. Call this in a tokio runtime, with its I/O and time on,
+/// which has to run as long as the connection is used.
+pub async fn connect(
+    host: &Host,
+    agent: &Agent<'_>,
+    version: &str,
+) -> Result<Connection, ConnectError> {
+    if let Some(connection) = start(host, agent, version).await? {
+        return Ok(connection);
+    }
+    timeout(LIMIT, install(host, agent))
+        .await
+        .map_err(|_| ConnectError::TimedOut)??;
+    start(host, agent, version)
+        .await?
+        .ok_or_else(|| ConnectError::Install("It is not there afterwards.".into()))
+}
+
+/// `None` when the agent is not installed.
+async fn start(
+    host: &Host,
+    agent: &Agent<'_>,
+    version: &str,
+) -> Result<Option<Connection>, ConnectError> {
+    let mut child = host.spawn(START, &[agent.id, &agent.bytes.len().to_string()])?;
+    let (read, write) = (child.stdout.take(), child.stdin.take());
+    let (read, write) = (read.expect("it is piped"), write.expect("it is piped"));
+    let errors = read_errors(child.stderr.take().expect("it is piped"));
+    let shake = Connection::connect(read, write, version);
+    let error = match timeout(LIMIT, shake).await {
+        Ok(Ok(connection)) => {
+            // It ends when the connection does, as that closes its input.
+            tokio::spawn(async move { child.wait().await });
+            return Ok(Some(connection));
+        }
+        Ok(Err(error)) => error,
+        Err(_) => return Err(ConnectError::TimedOut),
+    };
+    if matches!(error, ProtocolError::Version { .. }) {
+        return Err(ConnectError::Protocol(error));
+    }
+    // It has stopped, or it said something else than an agent does.
+    let ended = timeout(Duration::from_secs(5), child.wait()).await;
+    if matches!(ended, Ok(Ok(status)) if status.code() == Some(MISSING)) {
+        return Ok(None);
+    }
+    drop(child);
+    let said = plain_text(&errors.await.unwrap_or_default());
+    Err(match error {
+        ProtocolError::NotAnAgent(text) => {
+            ConnectError::Start(format!("{text}\n{said}").trim().to_owned())
+        }
+        _ if !said.is_empty() => ConnectError::Start(said),
+        error => ConnectError::Protocol(error),
+    })
+}
+
+/// Reads what the host says on the side, all of it, so that it never waits to say more. Gives the
+/// start.
+fn read_errors(mut errors: ChildStderr) -> JoinHandle<Vec<u8>> {
+    tokio::spawn(async move {
+        let mut start = Vec::new();
+        let mut buffer = [0; 1024];
+        while let Ok(size @ 1..) = errors.read(&mut buffer).await {
+            if start.len() < 4096 {
+                start.extend_from_slice(&buffer[..size]);
+            }
+        }
+        start
+    })
+}
+
+async fn install(host: &Host, agent: &Agent<'_>) -> Result<(), ConnectError> {
+    let mut child = host.spawn(INSTALL, &[agent.id, &agent.bytes.len().to_string()])?;
+    let mut write = child.stdin.take().expect("it is piped");
+    // When this fails the script has stopped, and its own words say more.
+    let _ = write.write_all(agent.bytes).await;
+    let _ = write.shutdown().await;
+    drop(write);
+    let output = child.wait_with_output().await;
+    let output = output.map_err(|error| ConnectError::Install(error.to_string()))?;
+    if output.status.success() {
+        return Ok(());
+    }
+    let said = plain_text(&[output.stdout, output.stderr].concat());
+    Err(ConnectError::Install(if said.is_empty() {
+        output.status.to_string()
+    } else {
+        said
+    }))
+}
 
 /// Asks the agent what it is and where it runs.
 #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
```

- [ ] **Step 4: Run them, confirm they pass**

The Linux tests need a distro. Make one from Alpine (3.6 MB) and keep it until Task 4:

```powershell
$env:WSL_UTF8 = '1'
$tar = "$env:TEMP\alpine.tar.gz"
Invoke-WebRequest https://dl-cdn.alpinelinux.org/alpine/v3.25/releases/x86_64/alpine-minirootfs-3.25.1-x86_64.tar.gz -OutFile $tar
(Get-FileHash $tar).Hash -eq 'b1382140c8e6c1b83d2aa7a1e2f1ea96d049110e9e75f79ea64af63ec0fa5a53'
wsl.exe --import xscode-p28 "$env:TEMP\xscode-p28" $tar --version 2
cargo test -p backend --lib
scripts/test-linux.ps1 -Distro xscode-p28 -Package agent
cargo clippy -p agent -p backend --all-targets -- -D warnings
cargo clippy -p agent -p backend --all-targets --target x86_64-unknown-linux-musl -- -D warnings
```

Expect: `True` for the hash; 16 tests of `backend` pass; in the distro 1, 9 and 2 tests pass. Clippy is clean for both systems.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
git add -A
git commit -m "feat(backend): start, install and upgrade the agent"
```

### Task 3: The app carries the agent, and can check a distro

The build script builds the agent and names it after its content. `--check-wsl <distro>` uses it, without a window. `app` is a program without a console in release builds, so its text is only seen through a pipe, as the script of Task 4 reads it.

**Files:**
- Create: `crates/app/src/agent.rs`
- Modify: `crates/app/build.rs`, `crates/app/src/main.rs`, `crates/app/Cargo.toml`, `Cargo.lock`
- Test: in `agent.rs` and `main.rs`

**Interfaces:**
- Consumes: Task 2's `Agent`, `Host::wsl`, `connect`; Task 1's `About`.
- Produces: `pub const AGENT: Agent` and `pub fn check_wsl(distro: &str) -> i32` in `app`'s module `agent`; the argument `--check-wsl <distro>`, which prints `agent <version> on linux x86_64, <path>` and gives exit code 0, or an error on stderr and 1.

- [ ] **Step 1: Write the failing tests**

```diff
diff --git a/crates/app/src/agent.rs b/crates/app/src/agent.rs
new file mode 100644
index 0000000..043693a
--- /dev/null
+++ b/crates/app/src/agent.rs
@@ -0,0 +1,14 @@
+#[cfg(test)]
+mod tests {
+    use super::AGENT;
+
+    #[test]
+    fn the_app_carries_a_program_for_linux() {
+        assert_eq!(&AGENT.bytes[..4], b"\x7fELF");
+        // 64 bits, and x86_64 as its machine.
+        assert_eq!((AGENT.bytes[4], AGENT.bytes[18]), (2, 62));
+        let version = format!("{}-", env!("CARGO_PKG_VERSION"));
+        let hash = AGENT.id.strip_prefix(&version).unwrap();
+        assert_eq!(hash.len(), 12, "{hash}");
+    }
+}
diff --git a/crates/app/src/main.rs b/crates/app/src/main.rs
index af50d4d..78b66e1 100644
--- a/crates/app/src/main.rs
+++ b/crates/app/src/main.rs
@@ -1,6 +1,8 @@
 // Release builds are GUI programs: no console window.
 #![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
 
+mod agent;
+
 use std::ffi::OsString;
 use std::path::PathBuf;
 use std::sync::Arc;
@@ -77,6 +79,13 @@ mod tests {
         assert_eq!(parse(&["--user-data-dir"]).user_data_dir, None);
     }
 
+    #[test]
+    fn check_wsl_takes_the_distro() {
+        let args = parse(&["--check-wsl", "Ubuntu-24.04"]);
+        assert_eq!(args.check_wsl.as_deref(), Some("Ubuntu-24.04"));
+        assert_eq!(args.file, None);
+    }
+
     #[test]
     fn unknown_flags_are_not_files() {
         assert_eq!(parse(&["--wait"]).file, None);
```

- [ ] **Step 2: Run them, confirm they fail**

```powershell
cargo test -p app
```

Expect: FAIL to compile: ``unresolved import `super::AGENT` `` and ``no field `check_wsl` on type `Args` ``.

- [ ] **Step 3: Implement**

```diff
diff --git a/Cargo.lock b/Cargo.lock
index 9bf62aa..3897317 100644
--- a/Cargo.lock
+++ b/Cargo.lock
@@ -210,6 +210,8 @@ dependencies = [
  "backend",
  "embed-resource",
  "resvg",
+ "sha2",
+ "tokio",
  "ui",
 ]
 
diff --git a/crates/app/Cargo.toml b/crates/app/Cargo.toml
index b908d82..5c2b526 100644
--- a/crates/app/Cargo.toml
+++ b/crates/app/Cargo.toml
@@ -7,12 +7,14 @@ publish.workspace = true
 
 [dependencies]
 backend.workspace = true
+tokio = { version = "1.54.2", features = ["rt"] }
 ui.workspace = true
 
 [build-dependencies]
-# Both are in GPUI's tree already.
+# All are in GPUI's tree already.
 embed-resource = "3.0.12"
 resvg = { version = "0.49.0", default-features = false }
+sha2 = "0.11.3"
 
 [lints]
 workspace = true
diff --git a/crates/app/build.rs b/crates/app/build.rs
index a78e079..0ce6464 100644
--- a/crates/app/build.rs
+++ b/crates/app/build.rs
@@ -1,9 +1,11 @@
-//! Puts the app's icons in app.exe, drawn from the SVG files in `icons`.
+//! Puts the app's icons in app.exe, drawn from the SVG files in `icons`, and the agent for Linux.
 
 use std::path::{Path, PathBuf};
+use std::process::Command;
 use std::{env, fs};
 
 use resvg::{tiny_skia, usvg};
+use sha2::{Digest, Sha256};
 
 /// What Windows asks for at 100 % to 200 % scaling, and 256 for large icons in Explorer.
 const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];
@@ -19,6 +21,7 @@ fn main() {
         return;
     }
     let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
+    agent(&out);
     let mut script = String::new();
     for (id, name) in ICONS {
         let ico = ico(Path::new("icons")
@@ -36,6 +39,58 @@ fn main() {
         .expect("compile the icons into a resource");
 }
 
+const AGENT_TARGET: &str = "x86_64-unknown-linux-musl";
+
+/// Builds the agent, for `src/agent.rs` to put in the app. Always as a release, which is small, also
+/// in a debug build of the app.
+fn agent(out: &Path) {
+    // A folder of its own: the cargo that runs this has locked the usual one.
+    let target = out.join("agent-target");
+    let mut cargo = Command::new(env::var_os("CARGO").expect("cargo sets CARGO"));
+    cargo
+        .args(["build", "--release", "--locked", "--package", "agent"])
+        .args(["--target", AGENT_TARGET])
+        .arg("--target-dir")
+        .arg(&target)
+        .env("CARGO_PROFILE_RELEASE_STRIP", "symbols")
+        // These are for the app: flags for Windows, and Clippy in place of the compiler.
+        .env_remove("CARGO_ENCODED_RUSTFLAGS")
+        .env_remove("RUSTC_WORKSPACE_WRAPPER");
+    let status = cargo.status().expect("run cargo");
+    assert!(status.success(), "the agent does not build: {status}");
+
+    let built = target.join(AGENT_TARGET).join("release");
+    let program = fs::read(built.join("agent")).expect("read the agent");
+    fs::write(out.join("agent"), &program).expect("write the agent");
+    // Another build is another agent, also while the version stays the same.
+    let hash = Sha256::digest(&program);
+    let hash: String = hash[..6].iter().map(|byte| format!("{byte:02x}")).collect();
+    let version = env::var("CARGO_PKG_VERSION").expect("cargo sets CARGO_PKG_VERSION");
+    println!("cargo::rustc-env=AGENT_ID={version}-{hash}");
+
+    // What it was made of: the files that the compiler names, and what cargo itself reads.
+    let sources =
+        fs::read_to_string(built.join("agent.d")).expect("read what the agent is made of");
+    let (_, sources) = sources.split_once(": ").expect("a list after the program");
+    // A space in a path has a backslash before it.
+    for source in sources.trim_end().replace("\\ ", "\0").split(' ') {
+        let source = PathBuf::from(source.replace('\0', " "));
+        println!("cargo::rerun-if-changed={}", source.display());
+        let manifest = source.ancestors().map(|folder| folder.join("Cargo.toml"));
+        if let Some(manifest) = manifest.into_iter().find(|file| file.exists()) {
+            println!("cargo::rerun-if-changed={}", manifest.display());
+        }
+    }
+    for file in [
+        "Cargo.toml",
+        "Cargo.lock",
+        "rust-toolchain.toml",
+        ".cargo/config.toml",
+    ] {
+        println!("cargo::rerun-if-changed=../../{file}");
+    }
+}
+
 /// An .ico file with the drawing in every size, as PNG images.
 fn ico(svg: &Path) -> Vec<u8> {
     let data = fs::read(svg).expect("read the SVG");
diff --git a/crates/app/src/agent.rs b/crates/app/src/agent.rs
index 043693a..e5d56fb 100644
--- a/crates/app/src/agent.rs
+++ b/crates/app/src/agent.rs
@@ -1,3 +1,42 @@
+//! The agent that this app carries for the systems it connects to. `build.rs` builds it.
+
+use backend::remote::{About, Agent, Host, connect};
+
+pub const AGENT: Agent = Agent {
+    id: env!("AGENT_ID"),
+    bytes: include_bytes!(concat!(env!("OUT_DIR"), "/agent")),
+};
+
+/// Connects to the agent in a distro and prints what it says about itself, or why there is none.
+/// Gives the exit code.
+pub fn check_wsl(distro: &str) -> i32 {
+    match about(distro) {
+        Ok(about) => {
+            println!("{about}");
+            0
+        }
+        Err(error) => {
+            eprintln!("{error}");
+            1
+        }
+    }
+}
+
+fn about(distro: &str) -> Result<String, Box<dyn std::error::Error>> {
+    let runtime = tokio::runtime::Builder::new_current_thread()
+        .enable_all()
+        .build()?;
+    runtime.block_on(async {
+        let agent = connect(&Host::wsl(distro), &AGENT, env!("CARGO_PKG_VERSION")).await?;
+        let about = agent.call(&About {}).await?;
+        let version = &agent.agent().version;
+        Ok(format!(
+            "agent {version} on {}, {}",
+            about.system, about.program
+        ))
+    })
+}
+
 #[cfg(test)]
 mod tests {
     use super::AGENT;
diff --git a/crates/app/src/main.rs b/crates/app/src/main.rs
index 78b66e1..d1596a3 100644
--- a/crates/app/src/main.rs
+++ b/crates/app/src/main.rs
@@ -11,10 +11,14 @@ use std::sync::Arc;
 struct Args {
     user_data_dir: Option<PathBuf>,
     file: Option<PathBuf>,
+    check_wsl: Option<String>,
 }
 
 fn main() {
     let args = parse_args(std::env::args_os().skip(1));
+    if let Some(distro) = args.check_wsl {
+        std::process::exit(agent::check_wsl(&distro));
+    }
     // A folder on the command line opens as the workspace, as `code <folder>` does.
     let path = args.file.and_then(absolute);
     let (folder, file) = match path {
@@ -37,13 +41,18 @@ fn absolute(path: PathBuf) -> Option<PathBuf> {
 }
 
 /// `--user-data-dir <dir>` keeps state in `<dir>` instead of `%LOCALAPPDATA%\xscode`, as in
-/// VS Code. The first argument that is not a flag is the file or folder to show.
+/// VS Code. `--check-wsl <distro>` connects to the agent in that distro, says so and stops, without a
+/// window: for `scripts/check-wsl-agent.ps1`. The first argument that is not a flag is the file or folder to show.
 fn parse_args(args: impl IntoIterator<Item = OsString>) -> Args {
     let mut parsed = Args::default();
     let mut args = args.into_iter();
     while let Some(arg) = args.next() {
         if arg == "--user-data-dir" {
             parsed.user_data_dir = args.next().map(PathBuf::from);
+        } else if arg == "--check-wsl" {
+            parsed.check_wsl = args
+                .next()
+                .map(|distro| distro.to_string_lossy().into_owned());
         } else if parsed.file.is_none() && !arg.to_string_lossy().starts_with('-') {
             parsed.file = Some(PathBuf::from(arg));
         }
```

- [ ] **Step 4: Run them, confirm they pass**

```powershell
cargo test --locked -p app
cargo build -p app
target/debug/app.exe --check-wsl xscode-p28
```

Expect: 6 tests pass. The last line prints `agent 0.0.0 on linux x86_64, /root/.xscode-server/0.0.0-<12 digits>/agent`. A second `cargo build -p app` compiles nothing.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
git add -A
git commit -m "feat(app): carry the agent and check it in a distro"
```

### Task 4: A new distro, the documents and the pull request

**Files:**
- Create: `scripts/check-wsl-agent.ps1`
- Modify: `README.md`, `docs/design/XSCode design document.md`, `docs/reference/dev-environment.md`, `docs/reference/benchmarks.md`

**Interfaces:**
- Consumes: `app --check-wsl` of Task 3.
- Produces: `scripts/check-wsl-agent.ps1 [-App <app.exe>] [-RootFs <tar>]`, exit code 0 when all holds.

- [ ] **Step 1: Write the check of a new distro**

```diff
diff --git a/scripts/check-wsl-agent.ps1 b/scripts/check-wsl-agent.ps1
new file mode 100644
index 0000000..1695cff
--- /dev/null
+++ b/scripts/check-wsl-agent.ps1
@@ -0,0 +1,84 @@
+<#
+.SYNOPSIS
+Checks that the app connects to a WSL distro that has never seen it, and upgrades its agent there.
+
+.DESCRIPTION
+Makes a new distro, xscode-check, from a root file system, and removes it at the end. No other distro
+is touched, and no window opens. Prints OK or FAIL per check, and exits 1 when one failed.
+Build the app first: cargo build -p app.
+
+.EXAMPLE
+scripts/check-wsl-agent.ps1
+scripts/check-wsl-agent.ps1 -RootFs D:\ubuntu-base-24.04-base-amd64.tar.gz
+#>
+param(
+    [string]$App = "$PSScriptRoot/../target/debug/app.exe",
+    # The .tar or .tar.gz of a distro. Alpine is downloaded when this is empty.
+    [string]$RootFs = ''
+)
+$ErrorActionPreference = 'Stop'
+$env:WSL_UTF8 = '1'
+$distro = 'xscode-check'
+$App = (Resolve-Path $App).Path
+
+if ((wsl.exe --list --quiet) -contains $distro) {
+    throw "There is a distro $distro already. If an earlier check left it: wsl --unregister $distro"
+}
+$folder = Join-Path ([IO.Path]::GetTempPath()) "xscode-check-$PID"
+New-Item -ItemType Directory $folder | Out-Null
+
+$script:failed = 0
+function Test-That([string]$what, [bool]$holds, $found) {
+    if ($holds) { "OK: $what" } else { $script:failed++; "FAIL: $what. Found: $found" }
+}
+function Connect-Agent([string]$to = $distro) {
+    $time = [Diagnostics.Stopwatch]::StartNew()
+    $said = (& $App --check-wsl $to 2>&1) -join "`n"
+    [pscustomobject]@{ Said = $said; Code = $LASTEXITCODE; Ms = $time.ElapsedMilliseconds }
+}
+function Invoke-Distro([string]$command) { (wsl.exe -d $distro --exec sh -c $command) -join "`n" }
+
+try {
+    if (-not $RootFs) {
+        $RootFs = Join-Path $folder 'alpine.tar.gz'
+        $url = 'https://dl-cdn.alpinelinux.org/alpine/v3.25/releases/x86_64/alpine-minirootfs-3.25.1-x86_64.tar.gz'
+        Invoke-WebRequest $url -OutFile $RootFs
+        $hash = (Get-FileHash $RootFs -Algorithm SHA256).Hash
+        if ($hash -ne 'b1382140c8e6c1b83d2aa7a1e2f1ea96d049110e9e75f79ea64af63ec0fa5a53') {
+            throw "The download is not the Alpine that was expected: $hash"
+        }
+    }
+    wsl.exe --import $distro (Join-Path $folder 'distro') $RootFs --version 2 | Out-Null
+    if ($LASTEXITCODE -ne 0) { throw 'wsl --import failed' }
+
+    $expected = '^agent \S+ on linux x86_64, (/root/\.xscode-server/[^/]+)/agent$'
+    $first = Connect-Agent
+    Test-That "a new distro connects ($($first.Ms) ms)" ($first.Code -eq 0 -and $first.Said -match $expected) $first.Said
+    if ($first.Said -notmatch $expected) { return }
+    $current = $Matches[1]
+
+    $inode = Invoke-Distro "stat -c %i $current/agent"
+    $second = Connect-Agent
+    $after = Invoke-Distro "stat -c %i $current/agent"
+    Test-That "it connects again without installing ($($second.Ms) ms)" ($second.Code -eq 0 -and $inode -eq $after) "$($second.Said) $inode $after"
+
+    Invoke-Distro "mv $current /root/.xscode-server/0.0.0-old" | Out-Null
+    $upgrade = Connect-Agent
+    $names = Invoke-Distro 'ls /root/.xscode-server'
+    Test-That "an older agent is replaced ($($upgrade.Ms) ms)" ($upgrade.Code -eq 0 -and $names -eq (Split-Path $current -Leaf)) "$($upgrade.Said) $names"
+
+    Invoke-Distro ": > $current/agent" | Out-Null
+    $repair = Connect-Agent
+    Test-That 'a damaged agent is installed again' ($repair.Code -eq 0) $repair.Said
+
+    Start-Sleep -Milliseconds 500
+    $running = Invoke-Distro 'readlink /proc/[0-9]*/exe | grep xscode-server'
+    Test-That 'no agent stays behind' (-not $running) $running
+
+    $missing = Connect-Agent 'xscode-no-such-distro'
+    Test-That 'a distro that is not there is an error' ($missing.Code -eq 1 -and $missing.Said -match 'WSL_E_DISTRO_NOT_FOUND') $missing.Said
+} finally {
+    if ((wsl.exe --list --quiet) -contains $distro) { wsl.exe --unregister $distro | Out-Null }
+    Remove-Item -Recurse -Force $folder
+}
+if ($script:failed) { exit 1 }
```

- [ ] **Step 2: Run it, also with Ubuntu**

```powershell
wsl.exe --unregister xscode-p28
scripts/check-wsl-agent.ps1
$name = 'ubuntu-base-24.04.5-base-amd64.tar.gz'
Invoke-WebRequest "https://cdimage.ubuntu.com/ubuntu-base/releases/24.04/release/$name" -OutFile "$env:TEMP\$name"
(Get-FileHash "$env:TEMP\$name").Hash -eq 'e77b6f10c2590cef872b33ee9f635a0e3fd1f57fb074c0e52b5c7f56147a0c86'
scripts/check-wsl-agent.ps1 -RootFs "$env:TEMP\$name"
wsl.exe --list
```

Expect: `True`, and twice these six lines, in about 10 s each. The list has no `xscode` distro any more.

```text
OK: a new distro connects (2393 ms)
OK: it connects again without installing (160 ms)
OK: an older agent is replaced (454 ms)
OK: a damaged agent is installed again
OK: no agent stays behind
OK: a distro that is not there is an error
```

- [ ] **Step 3: Commit**

```powershell
git add -A
git commit -m "test(scripts): the agent in a new WSL distro"
```

- [ ] **Step 4: Say what was built**

````diff
diff --git a/README.md b/README.md
index 87e3fa9..66e4b8f 100644
--- a/README.md
+++ b/README.md
@@ -62,12 +62,13 @@ cd xscode
 cargo run --release -p app -- README.md
 ```
 
-The first build takes a few minutes. Leave out the file name to open an empty window.
+The first build takes a few minutes. It also builds the agent for Linux, which needs nothing more. Leave out the file name to open an empty window.
 
 | Argument | What it does |
 | --- | --- |
 | `<file>` | Opens this file, or a new one with this name |
 | `--user-data-dir <dir>` | Keeps the app's state and settings in `<dir>` instead of `%LOCALAPPDATA%\xscode` |
+| `--check-wsl <distro>` | Installs and starts the agent in a WSL distro, prints what it says, and stops, without a window |
 
 If linking fails with `could not open 'msvcrt.lib'`, see the fix in
 [the development environment guide](docs/reference/dev-environment.md#linking-fails-with-could-not-open-msvcrtlib).
@@ -133,13 +134,13 @@ flowchart LR
 | [`buffer`](crates/buffer) | Text in a rope, edits, undo and redo | Working |
 | [`encoding`](crates/encoding) | Bytes of a file to text and back, and guessing the encoding | Working |
 | [`markdown`](crates/markdown) | Markdown and its HTML to the blocks of a preview | Working |
-| [`backend`](crates/backend) | Reading and writing files; later everything that touches a project, local or remote | Local files, and the protocol for remote ones |
+| [`backend`](crates/backend) | Reading and writing files; later everything that touches a project, local or remote | Local files; starts the agent in WSL and talks to it |
 | [`settings`](crates/settings) | `settings.json`, `keybindings.json` and VS Code's default keys | Working |
 | [`state`](crates/state) | What is kept between runs, such as the window's place | Working |
 | [`syntax`](crates/syntax) | tree-sitter parsing and highlighting, and TextMate scopes for each token | Rust, TypeScript, JavaScript, JSON |
 | [`theme`](crates/theme) | VS Code color themes from the built-in set, `.vsix` files and extension folders, and their token colors | Working |
 | [`bench`](crates/bench) | Measures startup, memory and CPU of XSCode and VS Code | Working |
-| [`agent`](crates/agent) | The Linux program that will run inside WSL | Builds and prints its version |
+| [`agent`](crates/agent) | The Linux program that runs inside WSL. The app carries it and installs it | Says what it is; files are next |
 | `workbench`, `search`, `git`, `lsp`, `terminal`, `fuzzy`, `exthost`, `ai` | See the [design document](docs/design/XSCode%20design%20document.md#crates) | Empty |
 
 [`vendor/gpui_platform_windows`](vendor/gpui_platform_windows) is GPUI's Windows backend with two
@@ -155,7 +156,7 @@ has the details.
 | M1 | Foundation: editing, files, settings, find and replace, auto-save | Done: 9 of 9 phases |
 | M2 | Syntax highlighting, folding, VS Code color and icon themes | Done |
 | M3 | Workbench: explorer, tabs, splits, command palette, search | Done |
-| M4 | WSL agent | In progress: 1 of 8 phases done |
+| M4 | WSL agent | In progress: 2 of 8 phases done |
 | M5 | Language servers, after which it should be usable every day | |
 | M6 | Terminal | |
 | M7 | Git | |
diff --git a/docs/design/XSCode design document.md b/docs/design/XSCode design document.md
index 5e5e5bd..edd6bcc 100644
--- a/docs/design/XSCode design document.md	
+++ b/docs/design/XSCode design document.md	
@@ -171,8 +171,9 @@ WSL is the primary way of working, not an add-on: the code lives in the distro,
 ### The agent
 
 - One static Linux binary (`x86_64-unknown-linux-musl`, a few MB), built from the same crates as the app: `search`, `git`, `lsp` process handling, PTY, file watching, `exthost`.
-- Installed by the app on first connect to `~/.<app>-server/<version>/` and replaced automatically when the app updates. Old versions are cleaned up.
-- Started with `wsl.exe -d <distro> -- <agent>`. One agent per distro, shared by all windows on that distro.
+- Installed by the app on first connect to `~/.xscode-server/<version>-<hash>/agent` and replaced automatically when the app updates. Old versions are cleaned up.
+- Started with `wsl.exe -d <distro> --cd ~ --exec /bin/sh -c <script>`. One agent per distro, shared by all windows on that distro.
+- **The agent, as built in P28** (`crates/backend/src/remote.rs`, `crates/agent`): `app.exe` carries the agent, about 1 MB, which its build script builds. The hash is that of the program, so an app only ever meets the agent it carries, and an upgrade is an agent that is not there yet. The script starts the agent or says that it is missing or has the wrong size; the app then sends it over standard input, and it gets its name only when it is whole. A new distro takes one to three seconds, and one that has the agent 0.1 to 0.2 s. Errors of `wsl.exe` and the shell are shown in their own words. Sharing one agent between windows comes with the windows on a distro (P31).
 - Transport: stdio through `wsl.exe` first. Later, Hyper-V sockets (AF\_VSOCK), a direct host-to-VM socket that doesn't depend on WSL networking mode.
 
 ### Features that make it feel local
@@ -285,7 +286,7 @@ The app is built and run natively on Windows from a Dev Drive. The agent is cros
 
 - **Repo location:** a Windows Dev Drive (ReFS, Defender in performance mode), for example `D:\dev\<app>`. Defender scanning `target\` is the main cause of slow Rust builds on Windows.
 - **App toolchain:** `rustup` with the MSVC toolchain, Visual Studio Build Tools ("Desktop development with C++", which includes the Windows SDK), `rust-lld` as the linker. Optional: `sccache`, `cargo-nextest`.
-- **Agent:** `cargo zigbuild --target x86_64-unknown-linux-musl` from Windows, giving one static binary. A "deploy agent" command copies it into WSL and restarts it. Add a second clone inside WSL only when agent work needs Linux-native testing (inotify, PTY). Never build across `/mnt/d`.
+- **Agent:** built with the app, by `crates/app/build.rs`, for `x86_64-unknown-linux-musl`, giving one static binary. `rust-lld` links it, with the musl that comes with Rust, so there is no Zig or C compiler to install. The app puts it into WSL when it connects. `scripts/test-linux.ps1` runs Linux tests in a distro from Windows. Add a second clone inside WSL only when agent work needs Linux-native testing (inotify, PTY). Never build across `/mnt/d`.
 - **Debugging and profiling:** Visual Studio or RemedyBG for breakpoints, PIX or RenderDoc for GPU frames, Windows Performance Analyzer for memory and CPU.
 - **Editing until it is usable:** regular VS Code on Windows, opening the Dev Drive folder directly (not through Remote-WSL).
 - **Dogfooding:** once the WSL agent works, the agent's own code is opened in WSL through the editor itself.
@@ -532,7 +533,7 @@ Everything is Rust, built on GPUI for the UI, tokio for I/O, tree-sitter for syn
 | --- | --- | --- |
 | Language | Rust, stable channel, pinned in `rust-toolchain.toml` | Edition 2024 |
 | Windows target | `x86_64-pc-windows-msvc` | MSVC Build Tools and Windows SDK |
-| Agent target | `x86_64-unknown-linux-musl` (plus `aarch64` later) | Static binary, built with `cargo-zigbuild` |
+| Agent target | `x86_64-unknown-linux-musl` (plus `aarch64` later) | Static binary, linked with `rust-lld` |
 | Linker | `rust-lld` | Much faster links on Windows |
 | Build cache | `sccache` | Optional, helps CI most |
 | Licence and advisory checks | `cargo-deny` | Blocks licences outside the allow list in `deny.toml` (no GPL) and unknown sources; reports known vulnerabilities |
diff --git a/docs/reference/benchmarks.md b/docs/reference/benchmarks.md
index d3573f5..6564493 100644
--- a/docs/reference/benchmarks.md
+++ b/docs/reference/benchmarks.md
@@ -43,7 +43,7 @@ checks or telemetry, no workspace trust prompt), so they differ only in extensio
 ```powershell
 pwsh -NoProfile -File scripts/bench-vscode.ps1
 cargo build --release -p app -p bench
-cargo zigbuild -p bench --target x86_64-unknown-linux-musl --release
+cargo build -p bench --target x86_64-unknown-linux-musl --release
 wsl -d Ubuntu-26.04 --exec bash -lc "mkdir -p ~/.cache/xscode-bench && cp /mnt/d/repos/xscode/target/x86_64-unknown-linux-musl/release/bench ~/.cache/xscode-bench/bench"
 ```
 
diff --git a/docs/reference/dev-environment.md b/docs/reference/dev-environment.md
index 97dce90..6184eb8 100644
--- a/docs/reference/dev-environment.md
+++ b/docs/reference/dev-environment.md
@@ -9,17 +9,13 @@ How to set up this Windows machine to build the app and the agent.
 | Visual Studio Build Tools 2022 | 17.14, MSVC 14.44, Windows SDK 10.0.26100 | MSVC libraries, Windows SDK, `fxc.exe` for GPUI's shaders |
 | rustup | 1.29 | Installs the toolchain pinned in `rust-toolchain.toml` |
 | Rust | 1.100.1 | Pinned; GPUI needs the latest stable Rust |
-| Zig | 0.17.1 | Linker for the Linux agent |
-| `cargo-zigbuild` | 0.25.0 | Cross-compiles the agent to static musl from Windows |
 | `cargo-deny` | 0.22.2 | Licence, source and advisory checks (`deny.toml`); same version as CI |
 
 Install on a new machine:
 
 ```powershell
 winget install --id Rustlang.Rustup -e --source winget
-winget install --id zig.zig -e --source winget
 rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy --target x86_64-pc-windows-msvc,x86_64-unknown-linux-musl
-cargo install --locked cargo-zigbuild --version 0.25.0
 cargo install --locked cargo-deny --version 0.22.2
 ```
 
@@ -58,12 +54,15 @@ Enter-VsDevShell -VsInstallPath 'C:\Program Files (x86)\Microsoft Visual Studio\
 
 ```powershell
 cargo run -p app                                      # the GPUI window
-cargo zigbuild -p agent --target x86_64-unknown-linux-musl
-wsl -d Ubuntu-26.04 -- /mnt/d/repos/xscode/target/x86_64-unknown-linux-musl/debug/agent
+cargo build -p agent --target x86_64-unknown-linux-musl   # the agent alone
+scripts/test-linux.ps1 -Distro Ubuntu-24.04 -Package agent   # its Linux tests, in a distro
+scripts/check-wsl-agent.ps1                           # install and upgrade it in a new distro
 ```
 
-Always pass `-d Ubuntu-26.04`: the default distro is `docker-desktop`. Never build from `/mnt/d`
-inside WSL.
+`app` builds the agent too, as a release, and carries it. Rust's own `rust-lld` and musl link it, so
+it needs no Zig or C compiler. A crate that builds C code would, so the agent has none. Name the
+distro with `-d` or `-Distro`; the default one may be `docker-desktop`. Never build from `/mnt/d` inside
+WSL.
 
 Benchmarks (startup, idle memory and CPU, against VS Code) are in `docs/reference/benchmarks.md`.
 
````

- [ ] **Step 5: Commit**

```powershell
git add -A
git commit -m "docs: the agent in WSL"
```

- [ ] **Step 6: Run what CI runs**

```powershell
cargo fmt --all --check
pwsh -NoProfile -File scripts/check-gpui-boundary.ps1
cargo deny check bans licenses sources
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --no-fail-fast
```

Expect: all clean. One test already failed on `main` on this machine, as P26's plan says: `backend --test watch excluded_paths_are_not_reported`.

- [ ] **Step 7: Open the pull request, and ask before merging**

```powershell
git push -u origin feat/p28-agent-skeleton
gh pr create --title "feat(backend): P28, the agent in WSL" --body-file <a file outside the repo>
```

The body says what connecting does, that the window does not use it yet, and how it was tested. Wait for `fmt`, `linux`, `windows` and `deny`. Two of them are new ground: `linux` links the musl agent with `rust-lld` and runs `tests/connect.rs` with Ubuntu's `sh`; `windows` builds the agent inside the build of `app`. Then ask the user whether to merge. After the merge (`gh pr merge --squash --delete-branch`), run `git fetch --prune` and delete the local branch.

---

## Done when

- `scripts/check-wsl-agent.ps1` passes: a distro that has never seen the app connects with one command, connects again without installing, gets a new agent in place of an old one, and has no agent left running.
- A distro that does not exist gives the error of `wsl.exe` in its own words.
- The Linux tests pass in a distro and in CI's `linux` job.
- Clippy, `cargo fmt --check`, `cargo deny check bans licenses sources` and `scripts/check-gpui-boundary.ps1` are clean.

## Not in this phase

- `RemoteBackend`, file requests, paths that are not Unicode, and a tokio runtime that lives as long as the window: P29. `connect` needs a runtime, and `--check-wsl` makes one for itself.
- A distro picker, opening a WSL folder, progress and errors in the window, and one agent for all windows on a distro: P31.
- The environment of the login shell: P33. Reconnecting, and `wsl --shutdown`: P34.
- A log of what the agent says on its standard error. After the handshake it is read and dropped.
- `ssh` and `docker exec` as a `Host`: P64 and P65. ARM.

## Self-review

1. **Spec coverage.** musl agent binary: Task 1 (linker) and Task 3 (build). Deploy into the distro: Task 2. Start via `wsl.exe`: Task 2 (`Host::wsl`), run for real in Tasks 3 and 4. Handshake: Task 1. Auto-upgrade: Task 2, checked in Task 4. "The app connects to a fresh distro with no manual steps": Task 4.
2. **Placeholders.** None in the code: every step has its command or its block. The body of the pull request is written when it is opened.
3. **Names.** The blocks are the commits' own code, so the names agree. `remote.rs` starts in Task 1 with `About` alone and gets the rest in Task 2.
4. **Order.** Each block applies to the tree after the block before it. Task 1's `test-linux.ps1` is first used in Task 2, and Task 2's distro in Task 3.

## Changes made while building

- A code review after Task 2 led to these fixes, each with a test that failed before it. The blocks above show the code without them:
  - **The agent could hang when nobody read its output any more.** Dropping tokio's runtime waits for the thread that reads standard input, before `process::exit` is reached. `stdio` now calls `shutdown_background`.
  - **`connect` could wait without a limit for the errors of the host**, when a program that the host leaves behind keeps them open, as `ssh` can. It waits one second now, and shows what was said until then.
  - **Two builds that connected to one distro at the same moment could remove each other's agent.** `INSTALL` takes a lock on `~/.xscode-server` with `flock` (a system without it goes on without a lock), and `connect` tries up to three times. Exit code 127 of the start script leads to another try too, and its words are kept: a shell says it of an agent that was just removed, but BusyBox also of a damaged one.
- **Task 4:** "no agent stays behind" checked nothing on Alpine, because BusyBox's `readlink` takes one file. The script uses `ls -l` now, which was seen to find a running agent.
- A second review, before the pull request was ready, led to these:
  - **`--check-wsl` could hang in place of its error**, for the same reason as the agent. It has the same fix, and a test that failed before it.
  - **`check-wsl-agent.ps1` ended with exit code 0 when the first connect failed**, as `return` skipped the last line.
  - The README says how to see the text of `--check-wsl` in a release build.
- CI runs Ubuntu 26.04, whose `mkdir` says "Already exists" without the folder. `INSTALL` names the folder itself.
- The distro `xscode-p28` was removed at the end of Task 4 and not at its start, for the tests of these fixes.
