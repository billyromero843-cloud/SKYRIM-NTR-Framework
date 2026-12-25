@echo off
for /f "usebackq delims=" %%D in (`powershell -NoProfile -Command "[Environment]::GetFolderPath('MyDocuments')"`) do set "docs=%%D"
node "%~dp0watch.cjs" "%~dp0..\..\..\..\..\SkyrimSE" "%docs%\My Games\Skyrim Special Edition\Logs\Script\Papyrus.0.log"
pause
