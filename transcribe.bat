@echo off
setlocal
set PYTHONIOENCODING=utf-8

:: Tu dong tim Python trong cac moi truong Conda pho bien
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

%PYTHON% "%~dp0transcribe.py" %*
endlocal
