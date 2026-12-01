@echo off
chcp 65001 >nul
cd /d "%~dp0"

echo ========================================
echo  PC Helm - 打包 NSIS 安装包
echo ========================================
echo.

echo [1/2] 关闭旧进程...
taskkill /IM pc-helm.exe /F >nul 2>&1
if %errorlevel% equ 0 (
    echo       已关闭正在运行的 pc-helm.exe
) else (
    echo       没有正在运行的旧进程
)

echo.
echo [2/2] 开始打包...
echo.
call npm run tauri build -- --bundles nsis
set BUILD_RC=%errorlevel%

echo.
if %BUILD_RC% neq 0 (
    echo 打包失败，错误码 %BUILD_RC%
    pause
    exit /b %BUILD_RC%
)

echo 打包完成！
echo 安装包：src-tauri\target\release\bundle\nsis\PC Helm_0.1.0_x64-setup.exe
echo.
pause
