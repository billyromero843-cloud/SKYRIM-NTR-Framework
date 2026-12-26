@echo off
setlocal
where node.exe >nul 2>&1
if errorlevel 1 (
  echo Install Node.js 22 or newer from https://nodejs.org/ or use index.html offline.
  pause
  exit /b 1
)
node.exe "%~dp0bridge.cjs" --open
if errorlevel 1 pause
