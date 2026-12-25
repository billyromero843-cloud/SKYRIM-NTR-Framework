@echo off
setlocal
set "root=%~1"
if not defined root set "root=%~dp0samples"
"%~dp0packcheck.exe" "%root%" --json
set "result=%errorlevel%"
if /I not "%~2"=="--ci" pause
exit /b %result%
