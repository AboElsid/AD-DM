param([Parameter(Mandatory)] [string] $OutputDirectory)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$manifest = Get-Content -LiteralPath (Join-Path $root 'fastdm-rs/Cargo.toml') -Raw
$version = [regex]::Match($manifest, '(?m)^version = "(\d+\.\d+\.\d+)"\r?$').Groups[1].Value
if (-not $version) { throw 'Expected a stable version in fastdm-rs/Cargo.toml' }

$artifact = Join-Path $root 'fastdm-rs/target/release/ad-dm.exe'
$OutputDirectory = [System.IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null

function Get-ReleaseAsset([string] $Repository, [string] $Pattern) {
    $json = gh api "repos/$Repository/releases/latest"
    if ($LASTEXITCODE -ne 0) { throw "Could not read release from $Repository" }
    $release = $json | ConvertFrom-Json
    $assets = @($release.assets | Where-Object { $_.name -like $Pattern })
    if ($assets.Count -ne 1 -or $assets[0].digest -notmatch '^sha256:[0-9a-f]{64}$') {
        throw "Could not find one verified runtime asset in $Repository"
    }
    $asset = $assets[0]
    gh release download $release.tag_name --repo $Repository --pattern $asset.name --dir $OutputDirectory --skip-existing | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Could not download $($asset.name)" }
    $path = Join-Path $OutputDirectory $asset.name
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $asset.digest.Substring(7)) {
        throw "SHA-256 verification failed for $($asset.name)"
    }
    [pscustomobject]@{
        Path = $path
        Release = "https://github.com/$Repository/releases/tag/$($release.tag_name)"
        Source = "https://github.com/$Repository/tree/$($release.tag_name)"
    }
}

$ytdlp = Get-ReleaseAsset 'yt-dlp/yt-dlp' 'yt-dlp.exe'
$ffmpeg = Get-ReleaseAsset 'GyanD/codexffmpeg' 'ffmpeg-*-essentials_build.7z'
$qjs = Get-ReleaseAsset 'quickjs-ng/quickjs' 'qjs-windows-x86_64.exe'
$ffmpegPayload = $ffmpeg.Path
$sevenZip = Get-Command 7z.exe -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
if (-not $sevenZip) {
    $candidate = Join-Path $env:ProgramFiles '7-Zip/7z.exe'
    if (Test-Path -LiteralPath $candidate -PathType Leaf) { $sevenZip = $candidate }
}
if ($sevenZip) {
    $work = Join-Path $OutputDirectory ("ffmpeg-pack-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $work | Out-Null
    $archiveRoot = [System.IO.Path]::GetFileNameWithoutExtension($ffmpeg.Path)
    $compact = Join-Path $work 'ffmpeg-runtime.7z'
    tar.exe -xf $ffmpeg.Path -C $work "$archiveRoot/bin/ffmpeg.exe" "$archiveRoot/bin/ffprobe.exe" "$archiveRoot/LICENSE"
    if ($LASTEXITCODE -ne 0) { throw 'Could not extract the verified FFmpeg tools' }
    Push-Location (Join-Path $work $archiveRoot)
    try {
        & $sevenZip a -t7z -mx=9 '-m0=LZMA2:d=128m' -ms=on -mmt=2 -bso0 -bsp0 $compact 'bin/ffmpeg.exe' 'bin/ffprobe.exe' 'LICENSE'
        if ($LASTEXITCODE -ne 0) { throw 'Could not compress the embedded FFmpeg tools' }
    } finally { Pop-Location }
    if ((Get-Item -LiteralPath $compact).Length -lt (Get-Item -LiteralPath $ffmpeg.Path).Length) {
        $ffmpegPayload = $compact
    }
}
$notices = Join-Path $OutputDirectory 'embedded-tool-notices.txt'
@"
AD-DM bundles unchanged third-party tools. The tools are invoked as separate processes.

yt-dlp release and source: $($ytdlp.Release)
License and component notices: $($ytdlp.Source)#license

FFmpeg Windows distribution: $($ffmpeg.Release)
Build information and FFmpeg source links: https://www.gyan.dev/ffmpeg/builds/
FFmpeg source: https://github.com/FFmpeg/FFmpeg
The FFmpeg distribution license is written alongside the bundled executables.

QuickJS-NG release: $($qjs.Release)
QuickJS-NG source and license: $($qjs.Source)
"@ | Set-Content -LiteralPath $notices -Encoding utf8

$variables = @{
    ADDM_BUNDLED_YTDLP = $ytdlp.Path
    ADDM_BUNDLED_FFMPEG = $ffmpegPayload
    ADDM_BUNDLED_QJS = $qjs.Path
    ADDM_BUNDLED_NOTICES = $notices
}
$previous = @{}
try {
    foreach ($key in $variables.Keys) {
        $previous[$key] = [Environment]::GetEnvironmentVariable($key)
        [Environment]::SetEnvironmentVariable($key, $variables[$key])
    }
    cargo build --release --locked --manifest-path (Join-Path $root 'fastdm-rs/Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw 'Embedded release build failed' }
} finally {
    foreach ($key in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($key, $previous[$key])
    }
}

$executable = Get-Item -LiteralPath $artifact
if ($executable.Length -lt 45MB -or $executable.Length -gt 100MB) {
    throw 'The executable does not fit the established embedded updater size range'
}
Copy-Item -LiteralPath $artifact -Destination (Join-Path $OutputDirectory 'AD-DM.exe')
