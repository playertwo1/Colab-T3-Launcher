<#
Publica o EXE autocontido, compila o instalador e grava os SHA-256 em artefatos\.
Uso: powershell -ExecutionPolicy Bypass -File packaging\gerar-instalador.ps1 [-Versao 0.1.0]
#>
param([string]$Versao)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
$projeto = Join-Path $raiz 'src\CentralColab.App\CentralColab.App.csproj'
if (-not $Versao) { $Versao = ([xml](Get-Content -Raw -Encoding UTF8 $projeto)).SelectSingleNode('//Version').InnerText }
if ($Versao -notmatch '^\d+\.\d+\.\d+$') { throw "Versao invalida: $Versao" }

$iscc = @(
    (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
    (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe')
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 nao encontrado. Instale com: winget install JRSoftware.InnoSetup' }

$saida = Join-Path $raiz 'artefatos'
$publicado = Join-Path $saida "app-$Versao"
if (Test-Path $publicado) { Remove-Item -Recurse -Force $publicado }
New-Item -ItemType Directory -Force $publicado | Out-Null

dotnet publish $projeto -c Release -r win-x64 --self-contained true -m:1 -nologo -v q `
    -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:DebugType=none "-p:Version=$Versao" -o $publicado
if ($LASTEXITCODE -ne 0) { throw 'dotnet publish falhou.' }
if (-not (Test-Path (Join-Path $publicado 'CentralColab.exe'))) { throw 'O EXE nao foi gerado.' }
if (-not (Test-Path (Join-Path $publicado 'launcher\colab-t3.sh'))) { throw 'A pasta launcher nao foi publicada.' }

& $iscc /Qp "/DVersao=$Versao" "/DOrigem=$publicado" "/DSaida=$saida" (Join-Path $PSScriptRoot 'CentralColab.iss')
if ($LASTEXITCODE -ne 0) { throw 'O Inno Setup falhou.' }

$instalador = Join-Path $saida "CentralColab-$Versao-x64.exe"
$linhas = foreach ($arquivo in @($instalador, (Join-Path $publicado 'CentralColab.exe'))) {
    '{0}  {1}' -f (Get-FileHash -Algorithm SHA256 $arquivo).Hash.ToLowerInvariant(), $arquivo.Substring($saida.Length + 1).Replace('\', '/')
}
# Fim de linha LF: sha256sum -c nao aceita CRLF.
[IO.File]::WriteAllText((Join-Path $saida "SHA256-$Versao.txt"), (($linhas -join "`n") + "`n"))
$linhas
