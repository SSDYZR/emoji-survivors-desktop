@echo off
rem Emoji Survivors (Rust desktop) - double-click launcher.
rem If the exe exists: launch instantly (no build). Otherwise build once
rem with the portable toolchain inside this folder (.rustup / .cargo).
rem Force rebuild: run "build.cmd rebuild" from a terminal.
setlocal
set "EXE=%~dp0target\release\EmojiSurvivors-rust.exe"

if "%~1"=="rebuild" goto build
if exist "%EXE%" goto run

:build
echo First run: building (about 1-2 minutes, one time only) ...
set "RUSTUP_HOME=%~dp0.rustup"
set "CARGO_HOME=%~dp0.cargo"
set "PATH=%CARGO_HOME%\bin;%PATH%"
cd /d "%~dp0"
cargo build --release
if errorlevel 1 (
  echo.
  echo Build FAILED - please send the error above to AI.
  pause
  exit /b 1
)

:run
start "" "%EXE%"
exit /b 0
