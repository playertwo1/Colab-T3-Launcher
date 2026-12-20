@echo off
setlocal
title Colab no T3 Code
if /i "%~1"=="--legacy" goto legacy
if /i "%~1"=="C" goto legacy
if /i "%~1"=="--console" goto legacy
set "GUI=%~dp0Colab-T3-GUI.ps1"
if not exist "%GUI%" goto legacy
set "PS7="
call :tentar "%ProgramFiles%\PowerShell\7\pwsh.exe"
call :tentar "pwsh.exe"
call :tentar "%USERPROFILE%\.cache\codex-runtimes\codex-primary-runtime\dependencies\native\powershell\pwsh.exe"
if not defined PS7 (
    echo PowerShell 7 completo nao encontrado. A janela antiga precisa dele. Abrindo o menu legado...
    goto legacy
)
"%PS7%" -NoProfile -ExecutionPolicy Bypass -File "%GUI%" -ScriptPath "%~dp0colab-t3.sh"
set "COLAB_EXIT=%ERRORLEVEL%"
if "%COLAB_EXIT%"=="0" exit /b 0
echo A interface grafica nao abriu (codigo %COLAB_EXIT%). Abrindo o menu legado...
:legacy
echo Abrindo o menu do Colab no Ubuntu...
wsl.exe -d Ubuntu --cd "%~dp0." -- bash ./colab-t3.sh
set "COLAB_EXIT=%ERRORLEVEL%"
if not "%COLAB_EXIT%"=="0" (
    echo O lancador saiu com codigo %COLAB_EXIT%.
    pause
)
exit /b %COLAB_EXIT%

rem Aceita somente um PowerShell 7 que carregue os modulos usados pela janela.
:tentar
if defined PS7 exit /b 0
"%~1" -NoProfile -Command "try { $null = Join-Path a b -ErrorAction Stop; Add-Type -AssemblyName System.Windows.Forms -ErrorAction Stop } catch { exit 1 }" >nul 2>&1 && set "PS7=%~1"
exit /b 0
