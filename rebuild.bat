@echo off
setlocal
pushd "%~dp0" || exit /b 1

set "build_only="
if /i "%~1"=="--build-only" set "build_only=1"

where cargo >nul 2>&1
if errorlevel 1 (
    echo Cargo was not found. Install Rust or reopen your terminal after installing it.
    goto :failed
)

powershell -NoProfile -Command "if (Get-NetTCPConnection -LocalAddress 127.0.0.1 -LocalPort 47890 -State Listen -ErrorAction SilentlyContinue) { exit 1 }"
if errorlevel 1 (
    echo AD-DM may still be running. Choose Quit from its icon beside the Windows clock.
    echo Then run this script again. The script will never stop your downloads.
    goto :failed
)

echo Building AD-DM from the current source...
cargo build --release --locked --manifest-path "fastdm-rs\Cargo.toml"
if errorlevel 1 goto :failed

set "app=fastdm-rs\target\release\ad-dm.exe"
if not exist "%app%" (
    echo The release executable was not found at "%app%".
    goto :failed
)

echo Build succeeded.
if not defined build_only start "" "%app%"
popd
exit /b 0

:failed
echo Build did not complete.
if not defined build_only pause
popd
exit /b 1
