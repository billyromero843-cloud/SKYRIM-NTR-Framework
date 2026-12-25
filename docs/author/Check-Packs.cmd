@echo off
setlocal
set "root=%~1"
if not defined root goto samples
if /I "%~2"=="--ci" (
    "%~dp0packcheck.exe" "%root%" --json
) else (
    "%~dp0packcheck.exe" "%root%"
)
set "result=%errorlevel%"
if /I not "%~2"=="--ci" pause
exit /b %result%
:samples
set "result=0"
for %%D in (samples stories) do (
    "%~dp0packcheck.exe" "%~dp0%%D"
    if errorlevel 1 set "result=1"
)
if /I not "%~2"=="--ci" pause
exit /b %result%
