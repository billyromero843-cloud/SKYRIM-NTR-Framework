@echo off
pushd "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File native/check-release.ps1
set "result=%errorlevel%"
popd
if "%result%"=="0" (echo PASS) else (echo FAIL %result%)
if /I not "%~1"=="--ci" pause
exit /b %result%
