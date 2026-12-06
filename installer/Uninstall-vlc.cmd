@echo off
powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File "%~dp0Install.ps1" -Player vlc -Uninstall
set "RESULT=%ERRORLEVEL%"
pause
exit /b %RESULT%
