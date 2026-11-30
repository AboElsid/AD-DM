param(
    [Parameter(Mandatory)] [string] $ApplicationPath,
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $OutputDirectory,
    [switch] $VerifyInstall
)

$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Use a stable application version' }
$application = (Get-Item -LiteralPath $ApplicationPath).FullName
$output = [System.IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Path $output -Force | Out-Null

$tools = Join-Path ([System.IO.Path]::GetTempPath()) 'addm-inno-build-tools'
New-Item -ItemType Directory -Path $tools -Force | Out-Null
$compilerDir = Join-Path $tools 'Inno-6.6.1'
$compiler = Join-Path $compilerDir 'ISCC.exe'
if (-not (Test-Path -LiteralPath $compiler -PathType Leaf)) {
    $name = 'innosetup-6.6.1.exe'
    gh release download is-6_6_1 --repo jrsoftware/issrc --pattern $name --dir $tools --skip-existing
    if ($LASTEXITCODE -ne 0) { throw 'Could not download Inno Setup' }
    $tool = Join-Path $tools $name
    $expected = 'd243ce440c02705530699554fb9612b9b2bd7a2a90629cdb7f41e66f5faeb91f'
    if ((Get-FileHash -LiteralPath $tool -Algorithm SHA256).Hash -ne $expected) {
        throw 'Inno Setup download failed SHA-256 verification'
    }
    $arguments = @('/PORTABLE=1', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/CURRENTUSER',
        '/NORESTART', '/NOCLOSEAPPLICATIONS', ('/DIR="' + $compilerDir + '"'))
    $process = Start-Process -FilePath $tool -ArgumentList $arguments -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "Could not prepare Inno Setup ($($process.ExitCode))" }
}

$script = Join-Path (Split-Path $PSScriptRoot -Parent) 'installer/AD-DM.iss'
& $compiler "/DAppRelease=$Version" "/DAppExe=$application" "/O$output" $script
if ($LASTEXITCODE -ne 0) { throw 'Could not build Setup.exe' }
$setup = Join-Path $output "AD-DM-Setup-v$Version.exe"
if (-not (Test-Path -LiteralPath $setup -PathType Leaf)) { throw 'Setup.exe was not produced' }

if ($VerifyInstall) {
    if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Run the install check on a disposable CI runner' }
    $testDir = Join-Path $env:RUNNER_TEMP ('addm-test-' + [guid]::NewGuid())
    $log = Join-Path $output 'setup-test.log'
    $arguments = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/CURRENTUSER', '/NOICONS',
        '/NORESTART', '/NOCLOSEAPPLICATIONS', ('/DIR="' + $testDir + '"'), ('/LOG="' + $log + '"'))
    $test = Start-Process -FilePath $setup -ArgumentList $arguments -WindowStyle Hidden -Wait -PassThru
    if ($test.ExitCode -ne 0) {
        if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 35 }
        throw "Test installation failed ($($test.ExitCode))"
    }
    $installed = Join-Path $testDir 'AD-DM.exe'
    if ((Get-FileHash -LiteralPath $installed).Hash -ne (Get-FileHash -LiteralPath $application).Hash) {
        throw 'Setup installed a different application executable'
    }
    Write-Host 'Verified that Setup installs the unchanged AD-DM.exe'
}
