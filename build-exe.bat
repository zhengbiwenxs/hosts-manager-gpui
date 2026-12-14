@echo off
cargo build --release
if errorlevel 1 exit /b 1
echo.
echo 构建完成: target\release\hosts-manager.exe
pause
