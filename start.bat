@echo off
setlocal
cd /d "%~dp0"
if not exist "%~dp0dist\WallDrop.exe" (
  echo WallDrop desktop build is missing.
  echo Build it with npm run build, or download the Windows release.
  echo https://github.com/Manh2k5QH/WallDrop/releases
  pause
  exit /b 1
)
start "" "%~dp0dist\WallDrop.exe"
exit /b 0
