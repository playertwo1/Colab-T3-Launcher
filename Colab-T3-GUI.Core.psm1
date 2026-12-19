function ConvertFrom-ColabStatusJson {
    param([Parameter(Mandatory)][string]$Line)
    try {
        $value = $Line | ConvertFrom-Json -AsHashtable -ErrorAction Stop
        if ($value -is [System.Collections.IDictionary] -and $value.Contains('state')) { return $value }
    } catch { }
    return $null
}

function Get-ColabPhaseFromLine {
    param([AllowEmptyString()][string]$Line)
    if ($Line -match '^Fase:\s*(.+)$') { return $Matches[1].Trim() }
    if ($Line -match '^GPU alocada:') { return 'GPU real e VRAM verificadas' }
    if ($Line -match '^Baixando\s') { return 'download do modelo' }
    if ($Line -match 'aguardando texto útil|Aguardando a primeira resposta') { return 'primeira resposta do modelo' }
    if ($Line -match '^Resposta da VM:') { return 'resposta de texto validada' }
    if ($Line -match '^PRONTO:') { return 'pronto: resposta final e API Windows acessível' }
    if ($Line -match 'Falha|Falhou|NAO CONFIRMADO|erro') { return 'falha ou confirmação necessária' }
    if ($Line -match 'confirmada fora da lista') { return 'parada confirmada' }
    return $null
}

function Format-ColabStatus {
    param([Parameter(Mandatory)][System.Collections.IDictionary]$Status)
    $listed = if ($null -eq $Status.session_listed) { 'desconhecida (consulta falhou)' } elseif ($Status.session_listed) { 'ativa' } else { 'parada confirmada' }
    $api = if ($null -eq $Status.windows_api_accessible) { 'não verificada' } elseif ($Status.windows_api_accessible) { 'acessível' } else { 'indisponível' }
    $gpu = if ($Status.actual_gpu) { $Status.actual_gpu } else { 'indisponível' }
    $vram = if ($Status.vram_total_mib) { "$($Status.vram_total_mib) MiB" } else { 'indisponível' }
    $processor = if ($Status.ollama_processor) { $Status.ollama_processor } else { 'indisponível' }
    $usage = if ($Status.usage -and $Status.usage.status -eq 'available') {
        "saldo $($Status.usage.balance); taxa $($Status.usage.hourly_rate); assignments $($Status.usage.active_assignments)"
    } else { 'não consultado automaticamente (colab usage acessível pelo CLI)' }
    $profile = if ($Status.profile) { $Status.profile } else { '—' }
    $requested = if ($Status.requested_gpu) { $Status.requested_gpu } else { '—' }
    $read = if ($Status.last_read -is [datetime]) { $Status.last_read.ToString('yyyy-MM-dd HH:mm:ss zzz') } elseif ($Status.last_read) { $Status.last_read } else { '—' }
    return "Estado: $($Status.state) | sessão $listed`r`nGPU pedida: $requested | GPU real: $gpu | VRAM total: $vram`r`nOllama CPU/GPU: $processor | API Windows: $api`r`nPerfil: $profile`r`nConsumo Colab: $usage`r`nÚltima leitura: $read"
}

function Update-ColabGuiState {
    param(
        [Parameter(Mandatory)][System.Collections.IDictionary]$View,
        [AllowEmptyString()][string]$Line
    )
    if ([string]::IsNullOrEmpty($Line)) { return }
    $status = ConvertFrom-ColabStatusJson -Line $Line
    if ($status) {
        $View.Info = Format-ColabStatus -Status $status
        $View.Phase = if ($status.phase) { "Fase: $($status.phase)" } else { "Fase: status $($status.state)" }
        return
    }
    if ($Line -match '^Fase: .*GPU solicitada:\s*([^|]+)') {
        $View.Info = [regex]::Replace($View.Info, '(?m)^GPU pedida:.*$', "GPU pedida: $($Matches[1].Trim()) | GPU real: indisponível | VRAM: indisponível")
    }
    if ($Line -match '^GPU alocada:\s*([^|]+)\s*\|\s*VRAM:\s*([0-9]+)\s*MiB') {
        $gpu = $Matches[1].Trim(); $vram = $Matches[2]
        $requested = if ($View.Info -match '(?m)^GPU pedida:\s*([^|]+)') { $Matches[1].Trim() } else { '—' }
        $View.Info = [regex]::Replace($View.Info, '(?m)^GPU pedida:.*$', "GPU pedida: $requested | GPU real: $gpu | VRAM: $vram MiB")
        $View.Info = [regex]::Replace($View.Info, '(?m)^Última leitura:.*$', "Última leitura: $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz')")
    }
    if ($Line -match '\b[0-9]+%\s+(?:CPU|GPU)\b') {
        $View.Info = [regex]::Replace($View.Info, '(?m)^Ollama CPU/GPU:.*$', "Ollama CPU/GPU: $($Line.Trim())")
        $View.Info = [regex]::Replace($View.Info, '(?m)^Última leitura:.*$', "Última leitura: $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz')")
    }
    $phase = Get-ColabPhaseFromLine -Line $Line
    if ($phase) { $View.Phase = "Fase: $phase" }
}

Export-ModuleMember -Function ConvertFrom-ColabStatusJson, Get-ColabPhaseFromLine, Format-ColabStatus, Update-ColabGuiState
