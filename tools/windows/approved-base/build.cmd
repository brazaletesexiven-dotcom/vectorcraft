@echo off
setlocal
if not defined VC_BUILD_PROFILE set "VC_BUILD_PROFILE=release"
if not "%VC_BUILD_PROFILE%"=="release" if not "%VC_BUILD_PROFILE%"=="quick" exit /b 2
for %%I in ("%~dp0..\..\..") do set "VC_SOURCE_DIR=%%~fI"
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64
if errorlevel 1 exit /b %errorlevel%
if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=C:\proyectos\vectorcraft-local-build"
if not defined CRAFT_FONTS_DIR set "CRAFT_FONTS_DIR=C:\proyectos\craft-fonts-v027"
set "CARGO_BUILD_JOBS=2"
set "CARGO_PROFILE_RELEASE_DEBUG=0"
set "CRAFT_FONTS_REQUIRED=1"
set "VECTORCRAFT_PACKAGED=1"
set "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS=-C target-feature=+crt-static"
set "VC_IDENTITY_FILE=%CARGO_TARGET_DIR%\approved-build-identity.cmd"
if not exist "%CARGO_TARGET_DIR%" mkdir "%CARGO_TARGET_DIR%"
cd /d "%VC_SOURCE_DIR%"
node "%~dp0verify-base.cjs"
if errorlevel 1 exit /b %errorlevel%
call "%VC_IDENTITY_FILE%"
cargo build --profile %VC_BUILD_PROFILE% --locked --target x86_64-pc-windows-msvc -p vectorcraft -p vectorcraft-cli
if errorlevel 1 exit /b %errorlevel%
node "%~dp0build-receipt.cjs"
exit /b %errorlevel%
