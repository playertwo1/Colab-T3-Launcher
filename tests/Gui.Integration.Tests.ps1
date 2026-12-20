$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Import-Module (Join-Path $root 'Colab-T3-GUI.Core.psm1') -Force

function Assert-True([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw "FAIL: $Message" }
}

$status = @{
    state='ready'; session_registered=$true; session_listed=$true
    requested_gpu='L4'; actual_gpu='NVIDIA L4'; vram_total_mib=23034
    ollama_processor='gemma4:26b abc 16 GiB 100% GPU'
    windows_api_accessible=$true; profile='Gemma 4 26B Q4 / L4'
    last_read='2026-12-19T12:34:56-03:00'; phase='status atualizado'
    usage=@{status='not_queried';balance=$null;hourly_rate=$null;active_assignments=$null}
}
$view = @{Info='';Phase=''}
Update-ColabGuiState -View $view -Line ($status | ConvertTo-Json -Compress -Depth 8)
Assert-True ($view.Info -match 'NVIDIA L4' -and $view.Info -match '23034 MiB') 'status JSON expõe GPU real e VRAM'
Assert-True ($view.Info -match '100% GPU' -and $view.Info -match 'Última leitura: 2026-12-19') 'GUI expõe divisão Ollama e horário'
Assert-True ($view.Info -match 'não consultado automaticamente') 'GUI não apresenta saldo fictício nem consulta usage'
Assert-True ($view.Phase -eq 'Fase: status atualizado') 'fase do status refletida na tela'

$failed = $status.Clone()
$failed.state='unknown'; $failed.session_listed=$null; $failed.windows_api_accessible=$null
$failed.phase='consulta de sessoes falhou'
Update-ColabGuiState -View $view -Line ($failed | ConvertTo-Json -Compress -Depth 8)
Assert-True ($view.Info -match 'desconhecida \(consulta falhou\)' -and $view.Info -match 'não verificada') 'falha da lista não vira sessão parada nem API reprovada'

$phases = @(
    'Fase: diagnóstico de alocação | GPU solicitada: L4',
    'GPU alocada: NVIDIA L4 | VRAM: 23034 MiB | VRAM mínima: 21500 MiB',
    'Fase: download | iniciando ollama pull gemma4',
    'Baixando gemma4 no disco da VM...',
    'Fase: primeira resposta | aguardando texto útil do modelo',
    'Resposta da VM: OK',
    'PRONTO: resposta da VM + API Windows | gemma4 | http://127.0.0.1:18100/v1'
)
foreach ($line in $phases) {
    Update-ColabGuiState -View $view -Line $line
    Assert-True ($view.Phase -ne 'Fase: aguardando ação') "fase ao vivo processada: $line"
}
Assert-True ($view.Phase -match 'pronto: resposta final e API Windows acessível') 'PRONTO indica resposta final e API local'
Assert-True ($view.Info -match 'GPU pedida: L4 \| GPU real: NVIDIA L4 \| VRAM: 23034 MiB') 'telemetria de inicialização atualiza os campos da GUI ao vivo'
Update-ColabGuiState -View $view -Line 'gemma4:26b abc 16 GiB 100% GPU'
Assert-True ($view.Info -match 'Ollama CPU/GPU: gemma4:26b abc 16 GiB 100% GPU') 'divisão Ollama da inicialização atualiza ao vivo'
Assert-True ((Get-ColabPhaseFromLine 'Falha de alocação: VRAM insuficiente') -match 'falha') 'falha exibida como fase'

$gui = Get-Content -Raw (Join-Path $root 'Colab-T3-GUI.ps1')
Assert-True ($gui.Contains('StandardOutput.ReadLineAsync') -and $gui.Contains('StandardError.ReadLineAsync')) 'GUI lê stdout/stderr incrementalmente'
Assert-True (-not $gui.Contains('ReadToEndAsync')) 'GUI não espera o processo terminar para renderizar fases'
Assert-True ($gui.Contains("@('--status-json')")) 'Atualizar chama endpoint JSON sem usage/login deliberado'
Assert-True ($gui.Contains('refreshAfterStart')) 'GUI atualiza status/horário após o start terminar'

Write-Output 'PASS: parser/status/fases da GUI PowerShell com dados e falhas simulados.'
