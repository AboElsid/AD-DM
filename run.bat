@echo off
cd /d "%~dp0"
if exist "fastdm-rs\target\release\ad-dm.exe" (
    start "" "fastdm-rs\target\release\ad-dm.exe"
) else (
    start "" "AD-DM.exe"
)
