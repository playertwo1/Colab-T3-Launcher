using System.Text.RegularExpressions;
using CentralColab.Core.Processos;

namespace CentralColab.Core.Sessao;

public interface IControleSessao
{
    Task<ResultadoConsultaSessoes> ConsultarAsync(CancellationToken cancellationToken = default);

    /// <summary>Para somente a sessão vinculada. O êxito do comando não prova a ausência: consulte de novo.</summary>
    Task<ResultadoProcesso> PararVinculadaAsync(ResultadoCorrelacaoSessao correlacao, CancellationToken cancellationToken = default);
}

public sealed partial class ControleSessaoColab(
    IExecutorProcesso executor,
    string executavelWsl = "wsl.exe",
    string distro = "Ubuntu") : IControleSessao
{
    // A CLI espera 30 s pelo cofre bloqueado antes de dizer que falta login.
    private static readonly TimeSpan TempoConsulta = TimeSpan.FromSeconds(75);
    private static readonly TimeSpan TempoParada = TimeSpan.FromSeconds(150);

    public async Task<ResultadoConsultaSessoes> ConsultarAsync(CancellationToken cancellationToken = default) =>
        AnalisadorSessoesColab.AnalisarResultado(
            await ExecutarAsync(["sessions"], TempoConsulta, cancellationToken).ConfigureAwait(false));

    public Task<ResultadoProcesso> PararVinculadaAsync(
        ResultadoCorrelacaoSessao correlacao,
        CancellationToken cancellationToken = default)
    {
        var argumentos = CorrelacionadorSessao.MontarArgumentosParar(correlacao);
        if (!RegexEndpoint().IsMatch(argumentos[^1]))
        {
            throw new InvalidOperationException("O endereço da sessão tem caracteres inesperados. Parada remota bloqueada.");
        }

        return ExecutarAsync(argumentos, TempoParada, cancellationToken);
    }

    // "-e" entrega cada argumento literalmente; com "--" o WSL os passaria antes por um shell.
    private Task<ResultadoProcesso> ExecutarAsync(IReadOnlyList<string> argumentos, TimeSpan limite, CancellationToken ct) =>
        executor.ExecutarAsync(
            new RequisicaoProcesso
            {
                Executavel = executavelWsl,
                Argumentos = ["-d", distro, "-e", "bash", "-lc", "exec colab \"$@\"", "colab", .. argumentos],
                TempoLimite = limite
            },
            ct);

    // Não pode começar com "-", para nunca ser lido como opção.
    [GeneratedRegex(@"\A[A-Za-z0-9][A-Za-z0-9._:-]*\z")]
    private static partial Regex RegexEndpoint();
}
