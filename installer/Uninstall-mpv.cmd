@echo off
powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File "%~dp0Install.ps1" -Player mpv -Uninstall
set "RESULT=%ERRORLEVEL%"
pause
exit /b %RESULT%
