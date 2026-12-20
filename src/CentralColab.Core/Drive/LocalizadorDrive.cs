namespace CentralColab.Core.Drive;

public sealed record CandidataRaizDrive(
    string Caminho,
    string Origem,
    bool Acessivel,
    bool TempoEsgotado = false,
    string? Detalhe = null);

public sealed record ResultadoLocalizacaoDrive(
    string? RaizEfetiva,
    bool EscolhaUsuarioPrevaleceu,
    bool RaizEscolhidaAusente,
    IReadOnlyList<CandidataRaizDrive> Candidatas,
    string? Aviso);

public interface IProvedorAmbienteDrive
{
    IReadOnlyList<string> ListarRaizesUnidades();
    string? ObterPastaPerfilUsuario();
    bool DiretorioExiste(string caminho);
}

public sealed class ProvedorAmbienteDriveSistema : IProvedorAmbienteDrive
{
    public IReadOnlyList<string> ListarRaizesUnidades()
    {
        try
        {
            return DriveInfo.GetDrives()
                .Select(d => d.Name)
                .ToArray();
        }
        catch (IOException)
        {
            return [];
        }
        catch (UnauthorizedAccessException)
        {
            return [];
        }
    }

    public string? ObterPastaPerfilUsuario()
    {
        var perfil = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        return string.IsNullOrWhiteSpace(perfil) ? null : perfil;
    }

    public bool DiretorioExiste(string caminho) => Directory.Exists(caminho);
}

public sealed class LocalizadorDrive
{
    private static readonly string[] NomesPastasRaiz = ["Meu Drive", "My Drive"];
    private static readonly string[] SubpastasEspelhadasPerfil =
    [
        "Google Drive",
        "My Drive",
        "Meu Drive"
    ];

    public static readonly TimeSpan TempoLimitePadraoPorUnidade = TimeSpan.FromMilliseconds(750);

    private readonly IProvedorAmbienteDrive _ambiente;
    private readonly TimeSpan _tempoLimitePorUnidade;

    public LocalizadorDrive(
        IProvedorAmbienteDrive? ambiente = null,
        TimeSpan? tempoLimitePorUnidade = null)
    {
        _ambiente = ambiente ?? new ProvedorAmbienteDriveSistema();
        _tempoLimitePorUnidade = tempoLimitePorUnidade is { } tl && tl > TimeSpan.Zero
            ? tl
            : TempoLimitePadraoPorUnidade;
    }

    public async Task<ResultadoLocalizacaoDrive> LocalizarAsync(
        string? raizEscolhidaUsuario = null,
        CancellationToken cancellationToken = default)
    {
        var candidatas = new List<CandidataRaizDrive>();
        var vistas = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        foreach (var unidade in _ambiente.ListarRaizesUnidades())
        {
            cancellationToken.ThrowIfCancellationRequested();

            foreach (var nome in NomesPastasRaiz)
            {
                var candidato = Path.Combine(unidade, nome);
                if (!vistas.Add(candidato))
                {
                    continue;
                }

                var avaliacao = await SondarDiretorioComTimeoutAsync(
                    candidato,
                    $"Unidade {unidade}",
                    cancellationToken).ConfigureAwait(false);

                if (avaliacao.Acessivel || avaliacao.TempoEsgotado)
                {
                    candidatas.Add(avaliacao);
                }
            }
        }

        var perfil = _ambiente.ObterPastaPerfilUsuario();
        if (!string.IsNullOrWhiteSpace(perfil))
        {
            foreach (var pasta in SubpastasEspelhadasPerfil)
            {
                cancellationToken.ThrowIfCancellationRequested();

                var basePerfil = Path.Combine(perfil, pasta);
                if (vistas.Add(basePerfil))
                {
                    var avaliacao = await SondarDiretorioComTimeoutAsync(
                        basePerfil,
                        "Pasta espelhada do perfil",
                        cancellationToken).ConfigureAwait(false);
                    if (avaliacao.Acessivel || avaliacao.TempoEsgotado)
                    {
                        candidatas.Add(avaliacao);
                    }
                }

                foreach (var nome in NomesPastasRaiz)
                {
                    var aninhado = Path.Combine(basePerfil, nome);
                    if (!vistas.Add(aninhado))
                    {
                        continue;
                    }

                    var avaliacao = await SondarDiretorioComTimeoutAsync(
                        aninhado,
                        "Pasta espelhada do perfil",
                        cancellationToken).ConfigureAwait(false);
                    if (avaliacao.Acessivel || avaliacao.TempoEsgotado)
                    {
                        candidatas.Add(avaliacao);
                    }
                }
            }
        }

        if (!string.IsNullOrWhiteSpace(raizEscolhidaUsuario))
        {
            var escolha = await SondarDiretorioComTimeoutAsync(
                raizEscolhidaUsuario,
                "Escolha do usuário",
                cancellationToken).ConfigureAwait(false);

            if (escolha.Acessivel)
            {
                if (vistas.Add(raizEscolhidaUsuario))
                {
                    candidatas.Insert(0, escolha);
                }

                return new ResultadoLocalizacaoDrive(
                    RaizEfetiva: raizEscolhidaUsuario,
                    EscolhaUsuarioPrevaleceu: true,
                    RaizEscolhidaAusente: false,
                    Candidatas: candidatas,
                    Aviso: null);
            }

            var motivo = escolha.TempoEsgotado
                ? $"A raiz escolhida pelo usuário ('{raizEscolhidaUsuario}') não respondeu dentro do limite de {_tempoLimitePorUnidade.TotalMilliseconds:0} ms."
                : $"A raiz escolhida pelo usuário ('{raizEscolhidaUsuario}') não está acessível ou foi removida.";

            return new ResultadoLocalizacaoDrive(
                RaizEfetiva: null,
                EscolhaUsuarioPrevaleceu: true,
                RaizEscolhidaAusente: true,
                Candidatas: candidatas,
                Aviso: $"{motivo} O aplicativo não trocará de pasta automaticamente.");
        }

        var primeiraAcessivel = candidatas.FirstOrDefault(c => c.Acessivel);
        return new ResultadoLocalizacaoDrive(
            RaizEfetiva: primeiraAcessivel?.Caminho,
            EscolhaUsuarioPrevaleceu: false,
            RaizEscolhidaAusente: false,
            Candidatas: candidatas,
            Aviso: primeiraAcessivel is null ? "Nenhuma pasta Meu Drive acessível foi encontrada." : null);
    }

    private async Task<CandidataRaizDrive> SondarDiretorioComTimeoutAsync(
        string caminho,
        string origem,
        CancellationToken cancellationToken)
    {
        var tarefa = Task.Run(() =>
        {
            try
            {
                return (Acessivel: _ambiente.DiretorioExiste(caminho), Erro: (string?)null);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or NotSupportedException)
            {
                return (Acessivel: false, Erro: ex.Message);
            }
        }, CancellationToken.None);

        try
        {
            var concluida = await tarefa.WaitAsync(_tempoLimitePorUnidade, cancellationToken).ConfigureAwait(false);
            return new CandidataRaizDrive(
                Caminho: caminho,
                Origem: origem,
                Acessivel: concluida.Acessivel,
                TempoEsgotado: false,
                Detalhe: concluida.Erro);
        }
        catch (TimeoutException)
        {
            return new CandidataRaizDrive(
                Caminho: caminho,
                Origem: origem,
                Acessivel: false,
                TempoEsgotado: true,
                Detalhe: $"Tempo esgotado ao sondar '{caminho}'.");
        }
    }
}
