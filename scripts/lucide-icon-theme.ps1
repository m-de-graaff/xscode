# Writes XSCode's own icon theme, made of Lucide's file and folder icons, each in a color for its
# kind of file: crates/theme/icon-themes/lucide/ (a VS Code icon theme extension) and
# crates/theme/src/lucide.rs (its files, built into the app). Change the tables below and run it
# again; to move to a new Lucide, change $version and $integrity.
#
#   pwsh scripts/lucide-icon-theme.ps1

$ErrorActionPreference = 'Stop'
$version = '1.94.0'
$integrity = 'sha512-g/BZwgqPboPZwtf7CUJgHCK//zBBzVB4xbFRSBEgY6vad5fFY+YkgIWvRtsxQHnW8QM1WlAkrL/wD48xk8QmuQ=='
$root = Join-Path $PSScriptRoot '..\crates\theme'
$out = Join-Path $root 'icon-themes\lucide'

# Seti's colors, which VS Code's default icon theme uses.
$colors = @{
    blue = '#519aba'; yellow = '#cbcb41'; orange = '#e37933'; red = '#cc3e44'; green = '#8dc149'
    purple = '#a074c4'; pink = '#f55385'; grey = '#6d8086'; folder = '#dcb67a'
    # Plain files: VS Code's `icon.foreground`, dark and light.
    plain = '#c5c5c5'; plainlight = '#616161'
}

# Language id (VS Code's own languages, see crates/syntax/src/language_ids/built_in.rs) to icon
# and color.
$languages = [ordered]@{
    'typescript' = 'file-code blue'; 'typescriptreact' = 'file-code blue'
    'javascript' = 'file-code yellow'; 'javascriptreact' = 'file-code yellow'
    'rust' = 'file-code orange'
    'python' = 'file-code blue'; 'go' = 'file-code blue'; 'dart' = 'file-code blue'
    'lua' = 'file-code blue'; 'perl' = 'file-code blue'; 'raku' = 'file-code blue'
    'r' = 'file-code blue'; 'julia' = 'file-code purple'; 'coffeescript' = 'file-code yellow'
    'clojure' = 'file-code green'; 'java' = 'file-code red'; 'groovy' = 'file-code blue'
    'csharp' = 'file-code purple'; 'fsharp' = 'file-code blue'; 'vb' = 'file-code blue'
    'c' = 'file-code blue'; 'cpp' = 'file-code purple'; 'cuda-cpp' = 'file-code green'
    'objective-c' = 'file-code blue'; 'objective-cpp' = 'file-code purple'
    'php' = 'file-code purple'; 'ruby' = 'file-code red'; 'swift' = 'file-code orange'
    'hlsl' = 'file-code purple'; 'shaderlab' = 'file-code purple'
    'html' = 'file-code orange'; 'handlebars' = 'file-code orange'; 'razor' = 'file-code orange'
    'pug' = 'file-code red'; 'xml' = 'file-code orange'; 'xsl' = 'file-code orange'
    'css' = 'file-code blue'; 'scss' = 'file-code pink'; 'less' = 'file-code blue'
    'json' = 'file-braces yellow'; 'jsonc' = 'file-braces yellow'; 'jsonl' = 'file-braces yellow'
    'snippets' = 'file-braces yellow'
    'markdown' = 'file-text blue'; 'restructuredtext' = 'file-text blue'
    'latex' = 'file-text green'; 'tex' = 'file-text green'; 'bibtex' = 'file-text green'
    'plaintext' = 'file-text plain'; 'log' = 'file-text grey'
    'yaml' = 'file-cog purple'; 'dockercompose' = 'file-box blue'; 'dockerfile' = 'file-box blue'
    'properties' = 'file-cog grey'; 'ini' = 'file-cog grey'; 'ignore' = 'file-cog grey'
    'makefile' = 'file-cog orange'; 'dotenv' = 'file-key yellow'
    'shellscript' = 'file-terminal green'; 'bat' = 'file-terminal green'
    'powershell' = 'file-terminal blue'
    'sql' = 'file-database pink'; 'diff' = 'file-diff green'
    'git-commit' = 'file-diff orange'; 'git-rebase' = 'file-diff orange'
}

# File extensions (without the dot) for kinds of files that are no language.
$extensions = [ordered]@{
    'png' = 'file-image purple'; 'jpg' = 'file-image purple'; 'jpeg' = 'file-image purple'
    'gif' = 'file-image purple'; 'bmp' = 'file-image purple'; 'ico' = 'file-image purple'
    'webp' = 'file-image purple'; 'avif' = 'file-image purple'; 'svg' = 'file-image purple'
    'zip' = 'file-archive grey'; 'tar' = 'file-archive grey'; 'gz' = 'file-archive grey'
    'tgz' = 'file-archive grey'; '7z' = 'file-archive grey'; 'rar' = 'file-archive grey'
    'xz' = 'file-archive grey'; 'bz2' = 'file-archive grey'; 'vsix' = 'file-archive grey'
    'mp3' = 'file-music pink'; 'wav' = 'file-music pink'; 'ogg' = 'file-music pink'
    'flac' = 'file-music pink'; 'mp4' = 'file-video-camera pink'
    'mov' = 'file-video-camera pink'; 'webm' = 'file-video-camera pink'
    'mkv' = 'file-video-camera pink'
    'pdf' = 'file-text red'
    'ttf' = 'file-type red'; 'otf' = 'file-type red'; 'woff' = 'file-type red'
    'woff2' = 'file-type red'
    'csv' = 'file-spreadsheet green'; 'tsv' = 'file-spreadsheet green'
    'xlsx' = 'file-spreadsheet green'
    'toml' = 'file-cog grey'; 'lock' = 'file-lock grey'
    'pem' = 'file-key yellow'; 'key' = 'file-key yellow'; 'crt' = 'file-key yellow'
}

$fileNames = [ordered]@{
    'license' = 'file-badge yellow'; 'license.md' = 'file-badge yellow'
    'license.txt' = 'file-badge yellow'; 'licence' = 'file-badge yellow'
    'package-lock.json' = 'file-lock grey'; 'yarn.lock' = 'file-lock grey'
    'pnpm-lock.yaml' = 'file-lock grey'; 'bun.lock' = 'file-lock grey'
}

# Folder names: the same icon open or closed, as Lucide has no open variant of these.
$folderNames = [ordered]@{
    '.git' = 'folder-git-2'; 'src' = 'folder-code'; 'source' = 'folder-code'; 'lib' = 'folder-code'
    '.github' = 'folder-cog'; '.vscode' = 'folder-cog'; '.config' = 'folder-cog'
    'config' = 'folder-cog'; 'scripts' = 'folder-cog'; 'node_modules' = 'folder-archive'
    'dist' = 'folder-output'; 'out' = 'folder-output'; 'build' = 'folder-output'
    'target' = 'folder-output'; 'test' = 'folder-check'; 'tests' = 'folder-check'
    '__tests__' = 'folder-check'; 'spec' = 'folder-check'; 'docs' = 'folder-pen'
    'doc' = 'folder-pen'
}

# Download Lucide, as npm would, and check it.
$tarball = Join-Path ([System.IO.Path]::GetTempPath()) "lucide-static-$version.tgz"
$unpacked = Join-Path ([System.IO.Path]::GetTempPath()) "lucide-static-$version"
Invoke-WebRequest -Uri "https://registry.npmjs.org/lucide-static/-/lucide-static-$version.tgz" -OutFile $tarball
$hash = [Convert]::ToBase64String([System.Security.Cryptography.SHA512]::HashData([System.IO.File]::ReadAllBytes($tarball)))
if ("sha512-$hash" -ne $integrity) { throw "lucide-static $version is not the one expected" }
if (Test-Path $unpacked) { Remove-Item -Recurse -Force $unpacked }
New-Item -ItemType Directory $unpacked | Out-Null
tar -xzf $tarball -C $unpacked
$icons = Join-Path $unpacked 'package\icons'

if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force (Join-Path $out 'icons') | Out-Null
$files = [System.Collections.Generic.List[string]]::new()
$definitions = [ordered]@{}

# Writes `icons/<icon>-<color>.svg` once, and returns the id of its definition.
function Get-Icon([string] $spec) {
    $icon, $color = $spec.Split(' ')
    $id = "_$($icon)_$color"
    if (-not $definitions.Contains($id)) {
        $svg = [System.IO.File]::ReadAllText((Join-Path $icons "$icon.svg"))
        if (-not $svg.Contains('stroke="currentColor"')) { throw "$icon has no stroke to color" }
        $svg = $svg.Replace('stroke="currentColor"', "stroke=""$($colors[$color])""").Replace("`r`n", "`n")
        $name = "icons/$icon-$color.svg"
        [System.IO.File]::WriteAllText((Join-Path $out $name), $svg)
        $files.Add($name)
        $definitions[$id] = [ordered]@{ iconPath = "./$name" }
    }
    return $id
}

function Get-Map($table) {
    $map = [ordered]@{}
    foreach ($key in $table.Keys) { $map[$key] = Get-Icon $table[$key] }
    return $map
}

$theme = [ordered]@{}
$theme['file'] = Get-Icon 'file plain'
$theme['folder'] = Get-Icon 'folder folder'
$theme['folderExpanded'] = Get-Icon 'folder-open folder'
$theme['rootFolder'] = Get-Icon 'folder-root folder'
$theme['rootFolderExpanded'] = Get-Icon 'folder-open folder'
$folders = [ordered]@{}
foreach ($key in $folderNames.Keys) { $folders[$key] = Get-Icon "$($folderNames[$key]) folder" }
$theme['folderNames'] = $folders
$theme['folderNamesExpanded'] = $folders
$theme['languageIds'] = Get-Map $languages
$theme['fileExtensions'] = Get-Map $extensions
$theme['fileNames'] = Get-Map $fileNames
# Light themes: plain files in a darker grey. The light `file` rule is as specific as a top-level
# `languageIds` rule and comes later in VS Code's CSS, so it would win over every language: the
# file maps are repeated here, each a step more specific than its top-level rule, as Seti does.
$lightLanguages = Get-Map $languages
$lightLanguages['plaintext'] = Get-Icon 'file-text plainlight'
$theme['light'] = [ordered]@{
    file = Get-Icon 'file plainlight'
    languageIds = $lightLanguages
    fileExtensions = $theme['fileExtensions']
    fileNames = $theme['fileNames']
}
$theme['hidesExplorerArrows'] = $false
$document = [ordered]@{ iconDefinitions = $definitions }
foreach ($key in $theme.Keys) { $document[$key] = $theme[$key] }

$manifest = [ordered]@{
    name = 'xscode-lucide-icons'
    displayName = 'XSCode Icons'
    version = $version
    license = 'ISC'
    contributes = [ordered]@{
        iconThemes = @([ordered]@{ id = 'xscode-lucide'; label = 'XSCode Icons (Lucide)'; path = './lucide-icon-theme.json' })
    }
}

function Write-Json($value, [string] $name) {
    $json = ($value | ConvertTo-Json -Depth 10).Replace("`r`n", "`n") + "`n"
    [System.IO.File]::WriteAllText((Join-Path $out $name), $json)
    $files.Insert(0, $name)
}
Write-Json $document 'lucide-icon-theme.json'
Write-Json $manifest 'package.json'
$license = [System.IO.File]::ReadAllText((Join-Path $unpacked 'package\LICENSE')).Replace("`r`n", "`n")
[System.IO.File]::WriteAllText((Join-Path $out 'LICENSE'), $license)
Remove-Item -Recurse -Force $unpacked, $tarball

$rows = $files | Sort-Object | ForEach-Object { "    (""$_"", include_bytes!(""../icon-themes/lucide/$_"")),"}
$rust = @"
//! Generated by ``scripts/lucide-icon-theme.ps1``: the files of XSCode's icon theme, made of
//! Lucide's icons (ISC, ``icon-themes/lucide/LICENSE``). Do not edit.

#[rustfmt::skip]
pub(crate) const FILES: &[(&str, &[u8])] = &[
$($rows -join "`n")
];

"@
[System.IO.File]::WriteAllText((Join-Path $root 'src\lucide.rs'), $rust.Replace("`r`n", "`n"))
Write-Host "$($definitions.Count) icons"
