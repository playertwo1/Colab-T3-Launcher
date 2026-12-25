param([string]$ConfigDirectory, [switch]$AtivarMcp, [switch]$McpAdc)
$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSVersion.Major -lt 7) {
    $pwsh = (Get-Command pwsh.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1).Source
    if (!$pwsh) {
        foreach ($candidate in @("$env:ProgramFiles\PowerShell\7\pwsh.exe", "$env:LOCALAPPDATA\Microsoft\WindowsApps\pwsh.exe")) {
            if (Test-Path -LiteralPath $candidate) { $pwsh = $candidate; break }
        }
    }
    if (!$pwsh) { throw 'Nao encontrei o PowerShell 7 no Windows (pwsh.exe).' }
    $pwArgs = @('-NoProfile', '-File', $PSCommandPath)
    if ($ConfigDirectory) { $pwArgs += @('-ConfigDirectory', $ConfigDirectory) }
    if ($AtivarMcp) { $pwArgs += '-AtivarMcp' }
    if ($McpAdc) { $pwArgs += '-McpAdc' }
    & $pwsh @pwArgs
    exit $LASTEXITCODE
}
if (!$ConfigDirectory) {
    $cfg = & opencode debug paths config
    if ($LASTEXITCODE -ne 0 -or !$cfg) { throw 'Nao encontrei o OpenCode CLI no Windows.' }
    $ConfigDirectory = ($cfg | Select-Object -Last 1).Trim()
}
New-Item -ItemType Directory -Force -Path $ConfigDirectory | Out-Null
$json = Join-Path $ConfigDirectory 'opencode.json'
$jsonc = Join-Path $ConfigDirectory 'opencode.jsonc'
if (Test-Path -LiteralPath $jsonc) {
    try {
        $overlay = Get-Content -Raw -LiteralPath $jsonc | ConvertFrom-Json -AsHashtable -ErrorAction Stop
    } catch {
        throw 'Nao consegui ler opencode.jsonc com seguranca. Nao alterei nada; consulte o README.'
    }
    if ($overlay -isnot [System.Collections.IDictionary] -or
        ($overlay.Contains('provider') -and $overlay.provider -isnot [System.Collections.IDictionary]) -or
        ($overlay.Contains('providers') -and $overlay.providers -isnot [System.Collections.IDictionary]) -or
        ($overlay.provider -and ($overlay.provider.Contains('ollama') -or $overlay.provider.Contains('colab-gemma'))) -or
        ($overlay.providers -and ($overlay.providers.Contains('ollama') -or $overlay.providers.Contains('colab-gemma')))) {
        throw 'opencode.jsonc pode sobrescrever a configuracao do Colab. Nao alterei nada; consulte o README.'
    }
}
$ollama = [ordered]@{
    npm='@ai-sdk/openai-compatible'
    name='Ollama (Colab)'
    options=[ordered]@{baseURL='http://127.0.0.1:18100/v1';apiKey='ollama'}
    models=[ordered]@{
        'gemma4:26b-a4b-it-q4_K_M'=@{name='Gemma 4 26B Q4 / L4 (32K)';limit=@{context=32768;output=8192}}
        'gemma4:26b-a4b-it-q8_0'=@{name='Gemma 4 26B Q8 (Colab A100)'}
        'qwen3-coder-next:q4_K_M'=@{name='Qwen3-Coder-Next 80B (Colab H100)'}
        'gemma4:12b-it-q4_K_M'=@{name='Gemma 4 12B Q4 (Colab G4)'}
        'qwen3-coder:30b-a3b-q4_K_M'=@{name='Qwen3-Coder 30B Q4 (Colab L4)'}
        'glm-5.3-flash-uncensored-2.51bpw'=@{name='GLM-5.3-Flash Uncensored (Colab G4 / Maya)';limit=@{context=131072;output=8192}}
        'muse-glimmer-1.5:30b-q4_K'=@{name='Muse Glimmer 1.5 30B Q4 / L4 (256K experimental)';limit=@{context=262144;output=8192}}
    }
}
$existing = Test-Path -LiteralPath $json
$data = [ordered]@{}
if ($existing) {
    $data = Get-Content -Raw -LiteralPath $json | ConvertFrom-Json -AsHashtable
    if ($null -eq $data) { $data = [ordered]@{} }
    if ($data -isnot [System.Collections.IDictionary]) { throw 'Formato existente inesperado. Nao alterei o arquivo.' }
}
if ($data.providers -and ($data.providers.Contains('ollama') -or $data.providers.Contains('colab-gemma'))) {
    throw 'Ha um provedor Ollama/Colab no formato providers. Preservei seu arquivo; veja README para adicionar manualmente.'
}
if (!$data.Contains('provider')) { $data.provider = [ordered]@{} }
if ($data.provider -isnot [System.Collections.IDictionary]) { throw 'provider nao e um objeto. Nao alterei o arquivo.' }
if ($data.provider.Contains('ollama')) {
    $previous = $data.provider.ollama
    if ($previous.options.baseURL -ne $ollama.options.baseURL -or $previous.npm -ne $ollama.npm) {
        throw 'Ja existe outro Ollama configurado; nao alterei. Veja README.'
    }
    if (!$previous.Contains('models')) { $previous.models = [ordered]@{} }
    foreach ($id in $ollama.models.Keys) {
        if (!$previous.models.Contains($id)) { $previous.models[$id] = $ollama.models[$id] }
    }
} else { $data.provider.ollama = $ollama }
foreach ($id in $ollama.models.Keys) {
    $entry = $data.provider.ollama.models[$id]
    if ($entry -is [System.Collections.IDictionary] -and !$entry.Contains('limit')) {
        $context = if ($id -eq 'qwen3-coder-next:q4_K_M') { 8192 } else { 4096 }
        if ($ollama.models[$id].Contains('limit')) { $entry.limit = $ollama.models[$id].limit }
        else { $entry.limit = @{context=$context;output=1024} }
    }
}
if ($AtivarMcp) {
    if ($overlay -and $overlay.mcp -and
        ($overlay.mcp.Contains('colab-t3') -or ($overlay.mcp.servers -and $overlay.mcp.servers.Contains('colab-t3')))) {
        throw 'O opencode.jsonc já define colab-t3. Preservei a configuração.'
    }
    $uv = (Get-Command uv.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    if (!$data.Contains('mcp')) { $data.mcp = [ordered]@{} }
    if ($data.mcp -isnot [System.Collections.IDictionary]) { throw 'mcp deve ser um objeto.' }
    $auth = if ($McpAdc) { 'adc' } else { 'oauth2' }
    $server = @{
        type='local'; command=@($uv,'run',(Join-Path $PSScriptRoot 'colab_mcp.py'))
        environment=@{COLAB_T3_MCP_AUTH=$auth}
    }
    $version = & opencode --version
    if ($version -match '\bv?2\.') {
        if (!$data.mcp.Contains('servers')) { $data.mcp.servers = [ordered]@{} }
        if ($data.mcp.servers -isnot [System.Collections.IDictionary]) { throw 'mcp.servers deve ser um objeto.' }
        $data.mcp.servers['colab-t3'] = $server
    } else {
        $server.enabled = $true
        $server.timeout = 230000
        $data.mcp['colab-t3'] = $server
    }
}
if ($existing) {
    $backup = "$json.bak-$(Get-Date -Format yyyyMMdd-HHmmss-fff)"
    Copy-Item -LiteralPath $json -Destination $backup
    Write-Host "Backup: $backup"
}
$tmp = "$json.colab-$([guid]::NewGuid().ToString('N')).tmp"
[IO.File]::WriteAllText($tmp, (($data | ConvertTo-Json -Depth 100) + [Environment]::NewLine))
[IO.File]::Move($tmp, $json, $true)
Write-Host "OpenCode configurado em: $json"
Write-Host 'No T3, atualize o status do OpenCode e deixe Server URL vazio.'

