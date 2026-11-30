param(
    [Parameter(Mandatory)] [string] $Repository,
    [Parameter(Mandatory)] [string] $TargetTag,
    [Parameter(Mandatory)] [string] $OutputDirectory
)

$ErrorActionPreference = 'Stop'
if ($TargetTag -notmatch '^v\d+\.\d+\.\d+$') { throw 'Expected a stable target tag' }
$target = [version] $TargetTag.Substring(1)
$firstDeltaClient = [version] '4.0.3'
if ($target -le $firstDeltaClient) { return }
$root = Split-Path $PSScriptRoot -Parent
$application = Join-Path $OutputDirectory 'AD-DM.exe'

$json = gh api "repos/$Repository/releases?per_page=30"
if ($LASTEXITCODE -ne 0) { throw 'Could not read previous AD-DM releases' }
$sources = @($json | ConvertFrom-Json | Where-Object {
    -not $_.draft -and -not $_.prerelease -and $_.tag_name -match '^v\d+\.\d+\.\d+$' -and
        [version] $_.tag_name.Substring(1) -ge $firstDeltaClient -and [version] $_.tag_name.Substring(1) -lt $target
} | Sort-Object { [version] $_.tag_name.Substring(1) } -Descending | Select-Object -First 2)

foreach ($release in $sources) {
    $asset = $release.assets | Where-Object name -eq 'AD-DM.exe'
    if ($asset.digest -notmatch '^sha256:[0-9a-f]{64}$' -or $asset.size -lt 1 -or $asset.size -gt 100MB) {
        Write-Warning "Skipping $($release.tag_name), which has no verified update executable"
        continue
    }
    $sourceDirectory = Join-Path $OutputDirectory "delta-source-$($release.tag_name)"
    gh release download $release.tag_name --repo $Repository --pattern 'AD-DM.exe' --dir $sourceDirectory --skip-existing
    if ($LASTEXITCODE -ne 0) { throw "Could not download $($release.tag_name)" }
    $source = Join-Path $sourceDirectory 'AD-DM.exe'
    if ((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash -ne $asset.digest.Substring(7)) {
        throw "Source executable digest mismatch for $($release.tag_name)"
    }
    cargo run --release --locked --manifest-path (Join-Path $root 'fastdm-rs/Cargo.toml') --example create_update_delta -- $source $application $release.tag_name $OutputDirectory
    if ($LASTEXITCODE -ne 0) { throw "Could not create a verified delta for $($release.tag_name)" }
}
