@echo off
setlocal
title Colab no T3 Code
if /i "%~1"=="--legacy" goto legacy
if /i "%~1"=="C" goto legacy
if /i "%~1"=="--console" goto legacy
set "GUI=%~dp0Colab-T3-GUI.ps1"
if not exist "%GUI%" goto legacy
pwsh.exe -NoProfile -ExecutionPolicy Bypass -File "%GUI%" -ScriptPath "%~dp0colab-t3.sh"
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

