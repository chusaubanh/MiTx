@echo off
chcp 65001 >nul
setlocal
set PYTHONIOENCODING=utf-8

echo ======================================================================
echo    KHỞI ĐỘNG BỘ CÀI ĐẶT & THIẾT LẬP TRANSCRIBLE (SPEAKER & SPEC)
echo ======================================================================
echo.

:: Tự động tìm Python trong các môi trường Conda phổ biến
if exist "%USERPROFILE%\miniconda3\envs\speechlocal\python.exe" (
    set PYTHON="%USERPROFILE%\miniconda3\envs\speechlocal\python.exe"
) else if exist "%USERPROFILE%\miniconda3\envs\transcrible\python.exe" (
    set PYTHON="%USERPROFILE%\miniconda3\envs\transcrible\python.exe"
) else if exist "%USERPROFILE%\anaconda3\envs\speechlocal\python.exe" (
    set PYTHON="%USERPROFILE%\anaconda3\envs\speechlocal\python.exe"
) else if exist "%USERPROFILE%\anaconda3\envs\transcrible\python.exe" (
    set PYTHON="%USERPROFILE%\anaconda3\envs\transcrible\python.exe"
) else if exist "C:\Users\ADMIN\miniconda3\envs\speechlocal\python.exe" (
    set PYTHON="C:\Users\ADMIN\miniconda3\envs\speechlocal\python.exe"
) else (
    set PYTHON=python
)

%PYTHON% "%~dp0setup.py" %*

echo.
echo Nhấn phím bất kỳ để đóng cửa sổ này...
pause >nul
endlocal
