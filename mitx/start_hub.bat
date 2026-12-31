@echo off

chcp 65001 >nul
setlocal

set "HUB_ROOT=%~dp0"
set "BIN=%HUB_ROOT%target\release\transcrible-hub.exe"
set "DATA_DIR=%HUB_ROOT%.."

if not exist "%BIN%" (
    echo [Transcrible Hub · Rust] Chua thay binary, dang build release...
    pushd "%HUB_ROOT%"
    cargo build --release
    if errorlevel 1 (
        popd
        exit /b 1
    )
    popd
)

if "%~1"=="--fixtures" (
    set "DATA_DIR=%HUB_ROOT%tests\fixtures"
    echo [Transcrible Hub · Rust] Che do du lieu mau (fixtures)
) else if "%~1"=="--stdio" (
    "%BIN%" --stdio --data-dir "%DATA_DIR%"
    exit /b %ERRORLEVEL%
) else (
    echo [Transcrible Hub · Rust] Che do du lieu that (%DATA_DIR%)
)

"%BIN%" --port 8765 --data-dir "%DATA_DIR%"
