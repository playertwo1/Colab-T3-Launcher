param([Parameter(Mandatory=$true)][string]$ScriptPath)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'Colab-T3-GUI.Core.psm1') -Force
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()

$profiles = @(
    [pscustomobject]@{Name='Gemma 4 26B Q4 / L4'; Gpu='L4'; Model='gemma4:26b-a4b-it-q4_K_M'; Vram='21.5 GB+'},
    [pscustomobject]@{Name='Gemma 4 26B Q8 / A100'; Gpu='A100'; Model='gemma4:26b-a4b-it-q8_0'; Vram='35 GB+'},
    [pscustomobject]@{Name='Qwen3-Coder-Next 80B Q4 / H100'; Gpu='H100'; Model='qwen3-coder-next:q4_K_M'; Vram='70 GB+'},
    [pscustomobject]@{Name='Gemma 4 12B Q4 / G4'; Gpu='G4'; Model='gemma4:12b-it-q4_K_M'; Vram='13 GB+'}
)
$form = [Windows.Forms.Form]::new(); $form.Text='Colab no T3 Code'; $form.Size=[Drawing.Size]::new(790,690); $form.MinimumSize=[Drawing.Size]::new(740,620); $form.StartPosition='CenterScreen'
$form.Font=[Drawing.Font]::new('Segoe UI',10); $form.BackColor=[Drawing.Color]::FromArgb(248,249,251)
$title=[Windows.Forms.Label]::new(); $title.Text='Colab no T3 Code'; $title.Font=[Drawing.Font]::new('Segoe UI',18,[Drawing.FontStyle]::Bold); $title.Location='20,14'; $title.Size='500,38'; $form.Controls.Add($title)
$combo=[Windows.Forms.ComboBox]::new(); $combo.DropDownStyle='DropDownList'; $combo.Location='22,67'; $combo.Size='480,32'; foreach($p in $profiles){[void]$combo.Items.Add($p.Name)}; $combo.SelectedIndex=0; $form.Controls.Add($combo)
$start=[Windows.Forms.Button]::new(); $start.Text='Iniciar'; $start.Location='520,66'; $start.Size='95,34'; $form.Controls.Add($start)
$stop=[Windows.Forms.Button]::new(); $stop.Text='Parar VM'; $stop.Location='620,66'; $stop.Size='100,34'; $form.Controls.Add($stop)
$refresh=[Windows.Forms.Button]::new(); $refresh.Text='Atualizar'; $refresh.Location='520,108'; $refresh.Size='95,32'; $form.Controls.Add($refresh)
$configure=[Windows.Forms.Button]::new(); $configure.Text='Configurar OpenCode'; $configure.Location='620,108'; $configure.Size='150,32'; $form.Controls.Add($configure)
$info=[Windows.Forms.Label]::new(); $info.Location='22,112'; $info.Size='480,150'; $info.BorderStyle='FixedSingle'; $info.Padding='8'; $info.Text="Estado: desconhecido`r`nGPU pedida: — | GPU real: indisponível`r`nVRAM: indisponível | Ollama CPU/GPU: indisponível`r`nConsumo Colab: não consultado automaticamente`r`nÚltima leitura: —"; $form.Controls.Add($info)
$phase=[Windows.Forms.Label]::new(); $phase.Text='Fase: aguardando ação'; $phase.Location='22,272'; $phase.Size='740,28'; $phase.Font=[Drawing.Font]::new('Segoe UI',11,[Drawing.FontStyle]::Bold); $form.Controls.Add($phase)
$log=[Windows.Forms.TextBox]::new(); $log.Location='22,306'; $log.Size='740,330'; $log.Multiline=$true; $log.ReadOnly=$true; $log.ScrollBars='Vertical'; $log.WordWrap=$false; $log.Font=[Drawing.Font]::new('Consolas',9); $form.Controls.Add($log)
$script:busy=$false; $script:process=$null; $script:refreshAfterStart=$false; $script:queue=[Collections.Concurrent.ConcurrentQueue[string]]::new(); $script:view=@{Info=$info.Text;Phase=$phase.Text}
$writeLog={param([string]$s) if($s){$log.AppendText("$s`r`n"); Update-ColabGuiState -View $script:view -Line $s; $info.Text=$script:view.Info; $phase.Text=$script:view.Phase }}.GetNewClosure()
$run={param([string[]]$argsList,[string]$label)
 if($script:busy){return}; $script:busy=$true; $start.Enabled=$false; $stop.Enabled=$false; $refresh.Enabled=$false; $configure.Enabled=$false; $phase.Text="Fase: $label"; & $writeLog "`r`n[$(Get-Date -Format 'HH:mm:ss')] $label"
 try {
   $wsl=(Get-Command wsl.exe -ErrorAction Stop).Source; $psi=[Diagnostics.ProcessStartInfo]::new(); $psi.FileName=$wsl; $psi.UseShellExecute=$false; $psi.RedirectStandardInput=$true; $psi.RedirectStandardOutput=$true; $psi.RedirectStandardError=$true; $psi.CreateNoWindow=$true
   foreach($arg in @('-d','Ubuntu','--cd',(Split-Path -Parent $ScriptPath),'--','bash',$ScriptPath)+$argsList){[void]$psi.ArgumentList.Add([string]$arg)}
   $script:process=[Diagnostics.Process]::new(); $script:process.StartInfo=$psi
   $outHandler=[Diagnostics.DataReceivedEventHandler]{param($sender,$eventArgs) if($null -ne $eventArgs.Data){$script:queue.Enqueue($eventArgs.Data)}}
   $errHandler=[Diagnostics.DataReceivedEventHandler]{param($sender,$eventArgs) if($null -ne $eventArgs.Data){$script:queue.Enqueue("ERRO: $($eventArgs.Data)")}}
   $script:process.add_OutputDataReceived($outHandler); $script:process.add_ErrorDataReceived($errHandler); [void]$script:process.Start(); $script:process.BeginOutputReadLine(); $script:process.BeginErrorReadLine()
   if($argsList -notcontains '--status-json'){$script:process.StandardInput.Write($labelInput); $script:process.StandardInput.Close()}
   $timer=[Windows.Forms.Timer]::new(); $timer.Interval=100
   $timer.Add_Tick({$line=''; while($script:queue.TryDequeue([ref]$line)){& $writeLog $line; $line=''}; if($script:process -and $script:process.HasExited){while($script:queue.TryDequeue([ref]$line)){& $writeLog $line; $line=''}; $timer.Stop(); if($script:process.ExitCode -ne 0 -and $phase.Text -notlike 'Fase: falha*'){$phase.Text='Fase: comando terminou com erro'}; $script:process.Dispose(); $script:process=$null; $script:busy=$false; $start.Enabled=$true; $stop.Enabled=$true; $refresh.Enabled=$true; $configure.Enabled=$true; $timer.Dispose(); if($script:refreshAfterStart){$script:refreshAfterStart=$false; & $run -argsList ([string[]]@('--status-json')) -label 'atualizando status após inicialização'} }}); $timer.Start()
 } catch { & $writeLog $_.Exception.Message; $script:busy=$false; $start.Enabled=$true; $stop.Enabled=$true; $refresh.Enabled=$true; $configure.Enabled=$true; $phase.Text='Fase: falha ao iniciar WSL' }
}.GetNewClosure()
$start.Add_Click({$script:labelInput="i`n$($combo.SelectedIndex+1)`ns`ns`n"; $script:refreshAfterStart=$true; & $run -argsList ([string[]]@()) -label 'inicializando Colab'})
$stop.Add_Click({$script:labelInput="p`ns`n"; & $run -argsList ([string[]]@()) -label 'parando e confirmando sessão'})
$refresh.Add_Click({$script:labelInput=''; & $run -argsList ([string[]]@('--status-json')) -label 'consultando status'})
$configure.Add_Click({Start-Process pwsh.exe -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',(Join-Path $PSScriptRoot 'configurar-opencode.ps1'))})
$form.Add_FormClosing({if($script:busy){$answer=[Windows.Forms.MessageBox]::Show('Uma operação está em andamento. Fechar não garante que a VM pare. Fechar mesmo assim?','Colab no T3',[Windows.Forms.MessageBoxButtons]::YesNo,[Windows.Forms.MessageBoxIcon]::Warning); if($answer -ne [Windows.Forms.DialogResult]::Yes){$_.Cancel=$true}}})
[void]$form.ShowDialog()
