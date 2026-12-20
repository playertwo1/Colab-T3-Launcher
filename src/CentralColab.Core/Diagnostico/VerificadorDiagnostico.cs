using System.Text;
using CentralColab.Core.Processos;

namespace CentralColab.Core.Diagnostico;

public enum EstadoDiagnostico
{
    Ok,
    Ausente,
    ComProblema,
    Desconhecido
}

public sealed record ItemDiagnostico(
    string Nome,
    EstadoDiagnostico Estado,
    string Detalhe,
    string? ComoResolver = null,
    bool Opcional = false);

public interface IVerificadorDiagnostico
{
    Task<IReadOnlyList<ItemDiagnostico>> VerificarAsync(CancellationToken cancellationToken = default);
}

public sealed class VerificadorDiagnostico : IVerificadorDiagnostico
{
    private readonly IExecutorProcesso _executor;
    private readonly TimeSpan _timeoutPorSonda;
    private readonly string _distroUbuntu;

    public VerificadorDiagnostico(
        IExecutorProcesso executor,
        TimeSpan? timeoutPorSonda = null,
        string distroUbuntu = "Ubuntu")
    {
        ArgumentNullException.ThrowIfNull(executor);
        ArgumentException.ThrowIfNullOrWhiteSpace(distroUbuntu);

        _executor = executor;
        _timeoutPorSonda = timeoutPorSonda ?? TimeSpan.FromSeconds(10);
        _distroUbuntu = distroUbuntu;
    }

    public async Task<IReadOnlyList<ItemDiagnostico>> VerificarAsync(CancellationToken cancellationToken = default)
    {
        var itens = new List<ItemDiagnostico>(7)
        {
            await ExecutarSondaIsoladaAsync("WSL", () => VerificarWslAsync(cancellationToken)).ConfigureAwait(false),
            await ExecutarSondaIsoladaAsync("Ubuntu (WSL)", () => VerificarUbuntuAsync(cancellationToken)).ConfigureAwait(false),
            await ExecutarSondaIsoladaAsync("colab (Ubuntu)", () => VerificarColabUbuntuAsync(cancellationToken)).ConfigureAwait(false),
            await ExecutarSondaIsoladaAsync("Google Drive", () => VerificarGoogleDriveAsync(cancellationToken)).ConfigureAwait(false),
            await ExecutarSondaIsoladaAsync("Tailscale", () => VerificarTailscaleAsync(cancellationToken)).ConfigureAwait(false),
            await ExecutarSondaIsoladaAsync("OpenCode", () => VerificarOpenCodeAsync(cancellationToken)).ConfigureAwait(false),
            await ExecutarSondaIsoladaAsync("PowerShell 7", () => VerificarPowerShell7Async(cancellationToken), opcional: true).ConfigureAwait(false)
        };

        return itens;
    }

    private async Task<ItemDiagnostico> ExecutarSondaIsoladaAsync(
        string nome,
        Func<Task<ItemDiagnostico>> sonda,
        bool opcional = false)
    {
        try
        {
            return await sonda().ConfigureAwait(false);
        }
        catch (OperationCanceledException)
        {
            return new ItemDiagnostico(nome, EstadoDiagnostico.Desconhecido, "Verificação cancelada ou tempo esgotado.", "Tente verificar novamente.", opcional);
        }
        catch (Exception ex)
        {
            return new ItemDiagnostico(nome, EstadoDiagnostico.ComProblema, $"Erro inesperado na sonda: {ex.Message}", "Verifique o ambiente local.", opcional);
        }
    }

    private async Task<ItemDiagnostico> VerificarWslAsync(CancellationToken cancellationToken)
    {
        var res = await _executor.ExecutarAsync(new RequisicaoProcesso
        {
            Executavel = "wsl.exe",
            Argumentos = ["--status"],
            TempoLimite = _timeoutPorSonda,
            CodificacaoSaida = Encoding.Unicode
        }, cancellationToken).ConfigureAwait(false);

        return MapearResultadoBasico(
            "WSL",
            res,
            detalheOk: "WSL disponível.",
            comoResolverAusente: "Instale o WSL com 'wsl --install' em um terminal administrador.",
            comoResolverProblema: "Execute 'wsl --status' para diagnosticar o WSL.");
    }

    private async Task<ItemDiagnostico> VerificarUbuntuAsync(CancellationToken cancellationToken)
    {
        var res = await _executor.ExecutarAsync(new RequisicaoProcesso
        {
            Executavel = "wsl.exe",
            Argumentos = ["-l", "-q"],
            TempoLimite = _timeoutPorSonda,
            CodificacaoSaida = Encoding.Unicode
        }, cancellationToken).ConfigureAwait(false);

        if (res.Estado == EstadoExecucaoProcesso.ExecutavelAusente)
        {
            return new ItemDiagnostico("Ubuntu (WSL)", EstadoDiagnostico.Ausente, "wsl.exe não encontrado.", "Instale o WSL com 'wsl --install'.");
        }

        if (res.Estado == EstadoExecucaoProcesso.TempoEsgotado)
        {
            return new ItemDiagnostico("Ubuntu (WSL)", EstadoDiagnostico.Desconhecido, "Tempo esgotado ao listar distros WSL.", "Tente reiniciar o serviço WSL.");
        }

        if (!res.Sucesso)
        {
            return new ItemDiagnostico("Ubuntu (WSL)", EstadoDiagnostico.ComProblema, "Falha ao listar distros WSL.", "Execute 'wsl -l -v' para conferir.");
        }

        var encontrou = res.LinhasStdout
            .Select(l => l.Replace("\0", string.Empty, StringComparison.Ordinal).Trim())
            .Any(l => string.Equals(l, _distroUbuntu, StringComparison.OrdinalIgnoreCase));

        return encontrou
            ? new ItemDiagnostico("Ubuntu (WSL)", EstadoDiagnostico.Ok, $"Distro '{_distroUbuntu}' encontrada.")
            : new ItemDiagnostico("Ubuntu (WSL)", EstadoDiagnostico.Ausente, $"Distro '{_distroUbuntu}' não está instalada.", $"Instale com 'wsl --install -d {_distroUbuntu}'.");
    }

    private async Task<ItemDiagnostico> VerificarColabUbuntuAsync(CancellationToken cancellationToken)
    {
        var res = await _executor.ExecutarAsync(new RequisicaoProcesso
        {
            Executavel = "wsl.exe",
            Argumentos = ["-d", _distroUbuntu, "--", "bash", "-lc", "command -v colab"],
            TempoLimite = _timeoutPorSonda
        }, cancellationToken).ConfigureAwait(false);

        return MapearResultadoBasico(
            "colab (Ubuntu)",
            res,
            detalheOk: res.LinhasStdout.FirstOrDefault()?.Trim() is { Length: > 0 } caminho
                ? $"Encontrado em {caminho}."
                : "colab encontrado no Ubuntu.",
            comoResolverAusente: "Instale o google-colab-cli no Ubuntu via uv/pip.",
            comoResolverProblema: "Instale ou adicione 'colab' ao PATH (~/.local/bin) no Ubuntu.");
    }

    private async Task<ItemDiagnostico> VerificarGoogleDriveAsync(CancellationToken cancellationToken)
    {
        var res = await _executor.ExecutarAsync(new RequisicaoProcesso
        {
            Executavel = "tasklist.exe",
            Argumentos = ["/FI", "IMAGENAME eq GoogleDriveFS.exe", "/NH"],
            TempoLimite = _timeoutPorSonda
        }, cancellationToken).ConfigureAwait(false);

        if (res.Estado != EstadoExecucaoProcesso.Concluido)
        {
            return new ItemDiagnostico("Google Drive", EstadoDiagnostico.Desconhecido, "Não foi possível verificar o processo GoogleDriveFS.", "Verifique manualmente se o Google Drive está aberto.");
        }

        var rodando = res.LinhasStdout.Any(l => l.Contains("GoogleDriveFS", StringComparison.OrdinalIgnoreCase));
        return rodando
            ? new ItemDiagnostico("Google Drive", EstadoDiagnostico.Ok, "GoogleDriveFS em execução.")
            : new ItemDiagnostico("Google Drive", EstadoDiagnostico.Ausente, "GoogleDriveFS não está em execução.", "Abra o Google Drive para Desktop.");
    }

    private async Task<ItemDiagnostico> VerificarTailscaleAsync(CancellationToken cancellationToken)
    {
        var res = await _executor.ExecutarAsync(new RequisicaoProcesso
        {
            Executavel = "tailscale",
            Argumentos = ["version"],
            TempoLimite = _timeoutPorSonda
        }, cancellationToken).ConfigureAwait(false);

        return MapearResultadoBasico(
            "Tailscale",
            res,
            detalheOk: "Tailscale disponível.",
            comoResolverAusente: "Instale o Tailscale se precisar de acesso remoto.",
            comoResolverProblema: "Verifique o serviço do Tailscale.");
    }

    private async Task<ItemDiagnostico> VerificarOpenCodeAsync(CancellationToken cancellationToken)
    {
        var res = await _executor.ExecutarAsync(new RequisicaoProcesso
        {
            // Instalado pelo npm, o comando é um .cmd, que só o cmd.exe localiza pelo PATH.
            Executavel = "cmd.exe",
            Argumentos = ["/d", "/c", "opencode", "--version"],
            TempoLimite = _timeoutPorSonda
        }, cancellationToken).ConfigureAwait(false);

        return MapearResultadoBasico(
            "OpenCode",
            res,
            detalheOk: "OpenCode disponível.",
            comoResolverAusente: "Instale o OpenCode ou adicione ao PATH.",
            comoResolverProblema: "Reinstale ou verifique o OpenCode no PATH.");
    }

    private async Task<ItemDiagnostico> VerificarPowerShell7Async(CancellationToken cancellationToken)
    {
        var res = await _executor.ExecutarAsync(new RequisicaoProcesso
        {
            // Há cópias embutidas sem a pasta Modules: respondem à versão, mas não rodam scripts.
            Executavel = "pwsh.exe",
            Argumentos = ["-NoProfile", "-Command", "try { $null = Join-Path a b -ErrorAction Stop } catch { exit 1 }"],
            TempoLimite = _timeoutPorSonda
        }, cancellationToken).ConfigureAwait(false);

        return MapearResultadoBasico(
            "PowerShell 7",
            res,
            detalheOk: "PowerShell 7 disponível.",
            comoResolverAusente: "Opcional: instale o PowerShell 7 com 'winget install Microsoft.PowerShell'.",
            comoResolverProblema: "Verifique a instalação do PowerShell 7.",
            opcional: true);
    }

    private static ItemDiagnostico MapearResultadoBasico(
        string nome,
        ResultadoProcesso res,
        string detalheOk,
        string comoResolverAusente,
        string comoResolverProblema,
        bool opcional = false)
    {
        return res.Estado switch
        {
            EstadoExecucaoProcesso.Concluido when res.CodigoSaida == 0
                => new ItemDiagnostico(nome, EstadoDiagnostico.Ok, detalheOk, Opcional: opcional),
            EstadoExecucaoProcesso.ExecutavelAusente
                => new ItemDiagnostico(nome, EstadoDiagnostico.Ausente, "Executável não encontrado.", comoResolverAusente, opcional),
            EstadoExecucaoProcesso.TempoEsgotado
                => new ItemDiagnostico(nome, EstadoDiagnostico.Desconhecido, "Tempo esgotado durante a verificação.", "Tente novamente.", opcional),
            EstadoExecucaoProcesso.Cancelado
                => new ItemDiagnostico(nome, EstadoDiagnostico.Desconhecido, "Verificação cancelada.", null, opcional),
            _ => new ItemDiagnostico(nome, EstadoDiagnostico.ComProblema, $"Saiu com código {res.CodigoSaida?.ToString() ?? "?"}.", comoResolverProblema, opcional)
        };
    }
}
