@echo off
title Taccvis installer
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1"
if errorlevel 1 echo. & echo Something went wrong - send me the text above.
echo.
pause
