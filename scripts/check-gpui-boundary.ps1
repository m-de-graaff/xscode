<#
.SYNOPSIS
Fails when the GPUI rule in the design document is broken.

.DESCRIPTION
Two checks:
1. No crate except ui lists gpui or gpui_platform as a direct dependency.
2. No UI-free crate has gpui or gpui_platform anywhere in its dependency tree (including its own
   dev-dependencies, since its tests run on Linux), for any target.
   These crates are built and tested on Linux and may run in the agent.
Prints OK and exits 0, or one FAIL line per problem and exits 1.
#>
$ErrorActionPreference = 'Stop'
$gpuiCrates = @('gpui', 'gpui_platform')
# Keep in step with the Global Constraints of the P03 plan and the CI linux job.
$uiFree = @('agent', 'ai', 'backend', 'bench', 'buffer', 'editor', 'encoding', 'exthost',
    'fuzzy', 'git', 'lsp', 'markdown', 'search', 'settings', 'state', 'syntax', 'terminal', 'theme')

$json = cargo metadata --format-version 1 --no-deps --locked
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
$packages = ($json | ConvertFrom-Json).packages

$problems = @()
foreach ($package in $packages) {
    if ($package.name -eq 'ui') { continue }
    $direct = @($package.dependencies | Where-Object { $_.name -in $gpuiCrates } | ForEach-Object { $_.name })
    if ($direct.Count -gt 0) {
        $problems += "$($package.name) depends on $($direct -join ', ') directly; only ui may"
    }
}

foreach ($name in $uiFree) {
    if ($name -notin $packages.name) {
        $problems += "$name is not a workspace member"
        continue
    }
    $tree = cargo tree --locked -p $name -e normal,build,dev --target all --prefix none --format '{p}'
    if ($LASTEXITCODE -ne 0) { throw "cargo tree failed for $name" }
    # cargo tree marks a repeated entry with " (*)"; drop it so each crate is named once.
    $found = @($tree | Where-Object { $_ -match '^(gpui|gpui_platform) v' } |
        ForEach-Object { $_ -replace ' \(\*\)$', '' } | Sort-Object -Unique)
    if ($found.Count -gt 0) {
        $problems += "$name is UI-free but pulls in $($found -join ', ')"
    }
}

if ($problems.Count -gt 0) {
    $problems | ForEach-Object { "FAIL: $_" }
    exit 1
}
"OK: only ui depends on GPUI, and the $($uiFree.Count) UI-free crates do not pull it in"
