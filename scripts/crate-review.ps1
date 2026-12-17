<#
.SYNOPSIS
Checks crates on crates.io for maintenance and licence, as a Markdown table.

.DESCRIPTION
For each crate: the newest stable version, when it was released, its licence and recent
downloads. Flags crates with no release in 12 months, no stable release, or a copyleft
licence. Flagged rows get the verdict REVIEW; the others get keep.

-OutFile replaces the whole file with the bare table. Write to a temporary file and paste
the table into docs/reference/crates.md; never point -OutFile at that document, or its
written decisions are lost.
#>
param(
    # Every crate named in the Tech stack section of the design document.
    [string[]]$Crates = @(
        'gpui', 'gpui_platform', 'gpui-component', 'windows', 'windows-sys', 'wry',
        'pulldown-cmark', 'image', 'mimalloc',
        'tokio', 'flume', 'async-channel', 'anyhow', 'thiserror',
        'tracing', 'tracing-subscriber', 'tracing-appender', 'serde', 'serde_json',
        'jsonc-parser', 'rmp-serde', 'redb', 'dunce', 'directories',
        'ropey', 'unicode-segmentation', 'unicode-width', 'encoding_rs', 'chardetng',
        'tree-sitter', 'onig', 'nucleo', 'regex', 'fancy-regex', 'regress',
        'notify', 'ignore', 'grep-searcher', 'grep-regex', 'trash', 'gix', 'imara-diff',
        'lsp-types', 'async-lsp', 'alacritty_terminal', 'portable-pty',
        'deno_core', 'zip', 'reqwest', 'semver',
        'tokio-vsock', 'russh', 'bollard',
        'rmcp', 'agent-client-protocol',
        'insta', 'proptest', 'divan', 'criterion', 'tracing-tracy', 'dhat', 'velopack',
        'cargo-nextest', 'cargo-deny', 'cargo-zigbuild', 'sccache'
    ),
    # Write the table here instead of to the console.
    [string]$OutFile
)

$ErrorActionPreference = 'Stop'
$headers = @{ 'User-Agent' = 'crate-review script (local, one request per second)' }
$cutoff = (Get-Date).AddMonths(-12)

$rows = foreach ($name in $Crates) {
    # crates.io allows one request per second.
    Start-Sleep -Milliseconds 1100
    try {
        $data = Invoke-RestMethod "https://crates.io/api/v1/crates/$name" -Headers $headers
    } catch {
        # Only a 404 means the crate does not exist; anything else (rate limit, network,
        # server error) must not be mistaken for that.
        $status = $_.Exception.Response.StatusCode
        $problem = if ($status -and [int]$status -eq 404) { 'not on crates.io' } elseif ($status) { "request failed: $([int]$status)" } else { "request failed: $($_.Exception.Message)" }
        [pscustomobject]@{ Crate = $name; Version = '-'; Released = '-'; Licence = '-'; Downloads = '-'; Flags = $problem; Verdict = 'REVIEW' }
        continue
    }
    $crate = $data.crate
    $flags = @()
    $version = $data.versions | Where-Object { $_.num -eq $crate.max_stable_version } | Select-Object -First 1
    if (-not $version) {
        $flags += 'no stable release'
        $version = $data.versions | Where-Object { -not $_.yanked } | Select-Object -First 1
    }
    if (-not $version) {
        [pscustomobject]@{ Crate = $name; Version = '-'; Released = '-'; Licence = '-'; Downloads = $crate.recent_downloads; Flags = 'all versions yanked'; Verdict = 'REVIEW' }
        continue
    }
    $released = [datetime]$version.created_at
    if ($released -lt $cutoff) { $flags += 'no release in 12 months' }
    if ($version.license -match 'GPL') { $flags += 'copyleft licence' }
    [pscustomobject]@{
        Crate     = $name
        Version   = $version.num
        Released  = $released.ToString('yyyy-MM-dd')
        Licence   = $version.license
        Downloads = $crate.recent_downloads
        Flags     = $flags -join ', '
        Verdict   = if ($flags) { 'REVIEW' } else { 'keep' }
    }
}

$lines = @(
    '| Crate | Version | Released | Licence | Downloads (90 days) | Flags | Verdict |'
    '| --- | --- | --- | --- | ---: | --- | --- |'
)
$lines += $rows | ForEach-Object {
    "| ``$($_.Crate)`` | $($_.Version) | $($_.Released) | $($_.Licence) | $($_.Downloads) | $($_.Flags) | $($_.Verdict) |"
}

if ($OutFile) {
    Set-Content -Path $OutFile -Value $lines -Encoding utf8
    "Wrote $($rows.Count) crates to $OutFile"
} else {
    $lines
}
