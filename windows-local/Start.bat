@echo off
rem Starts Xenode Ease.
setlocal
set "PY=%LOCALAPPDATA%\Programs\Python\Python315\pythonw.exe"
if not exist "%PY%" for %%P in (pythonw.exe) do set "PY=%%~$PATH:P"
if not defined PY (
    echo Python 3.15 was not found. Install it first.
    pause
    exit /b 1
)
start "" "%PY%" -B "%~dp0XenodeEase.pyw"
