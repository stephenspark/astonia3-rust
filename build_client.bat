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

echo Building pure Rust Astonia 3 client (moac.exe)...
cargo build --release --manifest-path "%~dp0Astonia_3_Client\render_rs\Cargo.toml"
if errorlevel 1 exit /b 1

copy /Y "%~dp0Astonia_3_Client\render_rs\target\release\moac.exe" "%~dp0Astonia_3_Client\moac\moac.exe" >nul
if errorlevel 1 exit /b 1

echo.
echo Build complete: %~dp0Astonia_3_Client\moac\moac.exe
endlocal
