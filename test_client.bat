@echo off
setlocal

set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "VSINSTALL="
if exist "%VSWHERE%" (
    for /f "usebackq tokens=*" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do (
        set "VSINSTALL=%%i"
    )
)

if not defined VSINSTALL (
    echo ERROR: Visual Studio Build Tools with C++ workload not found.
    exit /b 1
)

call "%VSINSTALL%\VC\Auxiliary\Build\vcvars64.bat" >nul
if errorlevel 1 exit /b 1

echo Running Astonia 3 Rust client unit tests...
cargo test --release --manifest-path "%~dp0Astonia_3_Client\render_rs\Cargo.toml" --lib -- --test-threads=1 %*
if errorlevel 1 exit /b 1
endlocal
