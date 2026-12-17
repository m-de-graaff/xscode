# Records what VS Code's find and replace does with the cases in cases.js, into
# crates/editor/tests/corpus. It starts the VS Code given, with its own empty user data and
# extension folders, and without other extensions. The window opens and closes by itself.
param(
    [string]$Code = 'D:\bench\vscode-1.150.0\Code.exe'
)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$out = Join-Path $here '..\..\crates\editor\tests\corpus' | Resolve-Path
$scratch = Join-Path ([IO.Path]::GetTempPath()) "xscode-find-corpus-$PID"
New-Item -ItemType Directory -Force "$scratch\user", "$scratch\extensions" | Out-Null
$env:XS_CORPUS = $out
try {
    $arguments = @(
        "--user-data-dir=$scratch\user", "--extensions-dir=$scratch\extensions",
        '--disable-extensions', '--skip-welcome', '--skip-release-notes',
        '--disable-workspace-trust', '--new-window',
        "--extensionDevelopmentPath=$here", "--extensionTestsPath=$here\run.js"
    )
    $process = Start-Process -FilePath $Code -ArgumentList $arguments -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "VS Code exited with $($process.ExitCode)" }
} finally {
    Remove-Item -Recurse -Force $scratch -ErrorAction SilentlyContinue
}
$cases = Get-Content "$out\find-vscode.json" | Select-String '^  \{'
$errors = $cases | Select-String '"error"'
"$($cases.Count) cases, $($errors.Count) errors"
