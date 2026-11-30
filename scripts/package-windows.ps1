param([Parameter(Mandatory)] [string] $OutputDirectory)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$manifest = Get-Content -LiteralPath (Join-Path $root 'fastdm-rs/Cargo.toml') -Raw
$version = [regex]::Match($manifest, '(?m)^version = "(\d+\.\d+\.\d+)"\r?$').Groups[1].Value
if (-not $version) { throw 'Expected a stable version in fastdm-rs/Cargo.toml' }

$artifact = Join-Path $root 'fastdm-rs/target/release/ad-dm.exe'
if (-not (Test-Path -LiteralPath $artifact -PathType Leaf)) { throw 'Build the release executable first' }
$bundle = Join-Path $OutputDirectory "AD-DM-v$version-Windows-x64"
$runtime = Join-Path $bundle 'runtime'
New-Item -ItemType Directory -Path $runtime -ErrorAction Stop | Out-Null
Copy-Item -LiteralPath $artifact -Destination (Join-Path $bundle 'AD-DM.exe')
Copy-Item -LiteralPath $artifact -Destination (Join-Path $OutputDirectory 'AD-DM.exe')
Copy-Item -LiteralPath (Join-Path $root 'extension') -Destination $bundle -Recurse
Copy-Item -LiteralPath (Join-Path $root 'README.md') -Destination $bundle

function Get-ReleaseAsset([string] $Repository, [string] $Pattern) {
    $json = gh api "repos/$Repository/releases/latest"
    if ($LASTEXITCODE -ne 0) { throw "Could not read release from $Repository" }
    $release = $json | ConvertFrom-Json
    $assets = @($release.assets | Where-Object { $_.name -like $Pattern })
    if ($assets.Count -ne 1 -or $assets[0].digest -notmatch '^sha256:[0-9a-f]{64}$') {
        throw "Could not find one verified runtime asset in $Repository"
    }
    $asset = $assets[0]
    gh release download $release.tag_name --repo $Repository --pattern $asset.name --dir $OutputDirectory | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Could not download $($asset.name)" }
    $path = Join-Path $OutputDirectory $asset.name
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $asset.digest.Substring(7)) {
        throw "SHA-256 verification failed for $($asset.name)"
    }
    $path
}

$ytdlp = Get-ReleaseAsset 'yt-dlp/yt-dlp' 'yt-dlp.exe'
Copy-Item -LiteralPath $ytdlp -Destination $runtime
$ffmpeg = Get-ReleaseAsset 'GyanD/codexffmpeg' 'ffmpeg-*-essentials_build.zip'
$expanded = Join-Path $OutputDirectory 'ffmpeg'
Expand-Archive -LiteralPath $ffmpeg -DestinationPath $expanded
$ffmpegRoot = (Get-ChildItem -LiteralPath $expanded -Directory | Select-Object -First 1).FullName
foreach ($file in @('ffmpeg.exe', 'ffprobe.exe')) {
    Copy-Item -LiteralPath (Join-Path $ffmpegRoot "bin/$file") -Destination $runtime
}
Copy-Item -LiteralPath (Join-Path $ffmpegRoot 'LICENSE') -Destination (Join-Path $runtime 'LICENSE-FFmpeg.txt')
Compress-Archive -Path (Join-Path $bundle '*') -DestinationPath "$bundle.zip"
