using System.Text.Json;
using System.Text.Json.Serialization;
using CentralColab.Core.Ajustes;

namespace CentralColab.Core.Sessao;

public enum EstadoPassoTroca
{
    NaoIniciada,
    AguardandoFimLoteOuCheckpoint,
    SincronizandoEConfirmando,
    ParandoPonteTelegram,
    EncerrandoSessao,
    ConfirmandoAusencia,
    LiberandoNovaReserva,
    Concluida,
    Interrompida,
    Cancelada
}

public enum StatusExecucaoPasso
{
    Concluido,
    Falhou,
    Desconhecido
}

public sealed record ResultadoPassoTroca(
    StatusExecucaoPasso Status,
    string Mensagem,
    string? ProximaAcao = null)
{
    public static ResultadoPassoTroca Ok(string mensagem) =>
        new(StatusExecucaoPasso.Concluido, mensagem);

    public static ResultadoPassoTroca Falha(string mensagem, string proximaAcao) =>
        new(StatusExecucaoPasso.Falhou, mensagem, proximaAcao);

    public static ResultadoPassoTroca Desconhecido(string mensagem, string proximaAcao) =>
        new(StatusExecucaoPasso.Desconhecido, mensagem, proximaAcao);
}

public sealed record EstadoTrocaVmPersistido(
    [property: JsonPropertyName("id_troca")] string IdTroca,
    [property: JsonPropertyName("origem")] ModalidadeVm Origem,
    [property: JsonPropertyName("destino")] ModalidadeVm Destino,
    [property: JsonPropertyName("estado_atual")] EstadoPassoTroca EstadoAtual,
    [property: JsonPropertyName("proximo_passo")] EstadoPassoTroca? ProximoPasso,
    [property: JsonPropertyName("passos_concluidos")] IReadOnlyList<EstadoPassoTroca> PassosConcluidos,
    [property: JsonPropertyName("motivo")] string? Motivo,
    [property: JsonPropertyName("proxima_acao")] string? ProximaAcao,
    [property: JsonPropertyName("atualizado_em")] DateTimeOffset AtualizadoEm,
    [property: JsonPropertyName("nova_reserva_liberada")] bool NovaReservaLiberada);

/// <summary>
/// Os passos podem ser repetidos ao retomar. Se a sessão vinculada já não existir,
/// os passos até o encerramento devem devolver sucesso em vez de esperar por ela.
/// </summary>
public interface IPassosTrocaVm
{
    Task<ResultadoPassoTroca> AguardarFimLoteOuCheckpointAsync(CancellationToken cancellationToken);
    Task<ResultadoPassoTroca> SincronizarEConfirmarAsync(CancellationToken cancellationToken);
    Task<ResultadoPassoTroca> PararPonteTelegramAsync(CancellationToken cancellationToken);
    Task<ResultadoPassoTroca> EncerrarSessaoAsync(CancellationToken cancellationToken);
    Task<ResultadoPassoTroca> ConfirmarAusenciaAsync(CancellationToken cancellationToken);
    Task<ResultadoPassoTroca> LiberarNovaReservaAsync(CancellationToken cancellationToken);
}

public interface IArmazenamentoEstadoTroca
{
    EstadoTrocaVmPersistido? Carregar();
    void Salvar(EstadoTrocaVmPersistido estado);
    void Limpar();
}

public sealed class ArmazenamentoEstadoTrocaEmMemoria : IArmazenamentoEstadoTroca
{
    private EstadoTrocaVmPersistido? _estado;

    public EstadoTrocaVmPersistido? Carregar() => _estado;
    public void Salvar(EstadoTrocaVmPersistido estado) => _estado = estado;
    public void Limpar() => _estado = null;
}

public sealed class ArmazenamentoEstadoTrocaArquivo : IArmazenamentoEstadoTroca
{
    private static readonly JsonSerializerOptions OpcoesJson = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true
    };

    public ArmazenamentoEstadoTrocaArquivo(string caminhoArquivo)
    {
        CaminhoArquivo = caminhoArquivo;
    }

    public string CaminhoArquivo { get; }

    public EstadoTrocaVmPersistido? Carregar()
    {
        if (!File.Exists(CaminhoArquivo))
        {
            return null;
        }

        try
        {
            return JsonSerializer.Deserialize<EstadoTrocaVmPersistido>(
                File.ReadAllText(CaminhoArquivo),
                OpcoesJson);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException)
        {
            return null;
        }
    }

    public void Salvar(EstadoTrocaVmPersistido estado)
    {
        ArgumentNullException.ThrowIfNull(estado);
        EscritaAtomicaArquivo.GravarTexto(CaminhoArquivo, JsonSerializer.Serialize(estado, OpcoesJson));
    }

    public void Limpar()
    {
        if (File.Exists(CaminhoArquivo))
        {
            File.Delete(CaminhoArquivo);
        }
    }
}

public sealed class MaquinaTrocaVm
{
    private static readonly EstadoPassoTroca[] OrdemPassos =
    [
        EstadoPassoTroca.AguardandoFimLoteOuCheckpoint,
        EstadoPassoTroca.SincronizandoEConfirmando,
        EstadoPassoTroca.ParandoPonteTelegram,
        EstadoPassoTroca.EncerrandoSessao,
        EstadoPassoTroca.ConfirmandoAusencia,
        EstadoPassoTroca.LiberandoNovaReserva
    ];

    private readonly IPassosTrocaVm _passos;
    private readonly IArmazenamentoEstadoTroca _armazenamento;
    private readonly TimeProvider _relogio;

    public MaquinaTrocaVm(
        IPassosTrocaVm passos,
        IArmazenamentoEstadoTroca? armazenamento = null,
        TimeProvider? relogio = null)
    {
        _passos = passos ?? throw new ArgumentNullException(nameof(passos));
        _armazenamento = armazenamento ?? new ArmazenamentoEstadoTrocaEmMemoria();
        _relogio = relogio ?? TimeProvider.System;
    }

    public event Action<EstadoTrocaVmPersistido>? AoProgredir;

    public EstadoTrocaVmPersistido? EstadoSalvo => _armazenamento.Carregar();

    public Task<EstadoTrocaVmPersistido> IniciarAsync(
        ModalidadeVm origem,
        ModalidadeVm destino,
        CancellationToken cancellationToken = default)
    {
        if (origem == destino)
        {
            throw new ArgumentException("A modalidade de destino deve ser diferente da origem.");
        }

        if (_armazenamento.Carregar() is { } pendente &&
            pendente.EstadoAtual is not (EstadoPassoTroca.Concluida or EstadoPassoTroca.Cancelada))
        {
            throw new InvalidOperationException("Já existe uma troca pendente. Retome ou cancele antes de iniciar outra.");
        }

        var inicial = new EstadoTrocaVmPersistido(
            IdTroca: Guid.NewGuid().ToString("N"),
            Origem: origem,
            Destino: destino,
            EstadoAtual: EstadoPassoTroca.NaoIniciada,
            ProximoPasso: OrdemPassos[0],
            PassosConcluidos: [],
            Motivo: null,
            ProximaAcao: null,
            AtualizadoEm: _relogio.GetUtcNow(),
            NovaReservaLiberada: false);

        Registrar(inicial);
        return ExecutarAPartirDeAsync(inicial, cancellationToken);
    }

    public Task<EstadoTrocaVmPersistido> RetomarAsync(CancellationToken cancellationToken = default)
    {
        var salvo = _armazenamento.Carregar()
                    ?? throw new InvalidOperationException("Não há troca de VM pendente para retomar.");

        if (salvo.EstadoAtual is EstadoPassoTroca.Concluida or EstadoPassoTroca.Cancelada)
        {
            return Task.FromResult(salvo);
        }

        // Enquanto a VM não foi encerrada, a pessoa pode ter continuado trabalhando:
        // a confirmação antiga não vale mais, então confere e salva tudo de novo.
        if (!salvo.PassosConcluidos.Contains(EstadoPassoTroca.EncerrandoSessao))
        {
            salvo = salvo with { ProximoPasso = OrdemPassos[0], PassosConcluidos = [] };
        }

        return ExecutarAPartirDeAsync(salvo, cancellationToken);
    }

    public EstadoTrocaVmPersistido CancelarAntesDoEncerramento()
    {
        var salvo = _armazenamento.Carregar()
                    ?? throw new InvalidOperationException("Não há troca de VM em andamento para cancelar.");

        if (salvo.EstadoAtual == EstadoPassoTroca.Concluida)
        {
            return salvo;
        }

        var jaEncerrouOuIniciouEncerramento =
            salvo.EstadoAtual is EstadoPassoTroca.EncerrandoSessao
                or EstadoPassoTroca.ConfirmandoAusencia
                or EstadoPassoTroca.LiberandoNovaReserva ||
            salvo.PassosConcluidos.Contains(EstadoPassoTroca.EncerrandoSessao);

        if (jaEncerrouOuIniciouEncerramento)
        {
            throw new InvalidOperationException(
                "Não é possível cancelar com segurança porque o encerramento da sessão já foi iniciado.");
        }

        var cancelada = salvo with
        {
            EstadoAtual = EstadoPassoTroca.Cancelada,
            ProximoPasso = null,
            Motivo = "Troca cancelada antes do encerramento; sessão atual mantida.",
            ProximaAcao = "Continue usando a sessão atual ou inicie uma nova troca quando desejar.",
            AtualizadoEm = _relogio.GetUtcNow(),
            NovaReservaLiberada = false
        };

        Registrar(cancelada);
        return cancelada;
    }

    private async Task<EstadoTrocaVmPersistido> ExecutarAPartirDeAsync(
        EstadoTrocaVmPersistido estado,
        CancellationToken cancellationToken)
    {
        var concluidos = estado.PassosConcluidos.ToList();
        var indiceInicial = estado.ProximoPasso is { } proximo
            ? Array.IndexOf(OrdemPassos, proximo)
            : concluidos.Count;

        if (indiceInicial < 0)
        {
            indiceInicial = concluidos.Count;
        }

        for (var i = indiceInicial; i < OrdemPassos.Length; i++)
        {
            var passo = OrdemPassos[i];

            if (cancellationToken.IsCancellationRequested &&
                !concluidos.Contains(EstadoPassoTroca.EncerrandoSessao) &&
                passo != EstadoPassoTroca.EncerrandoSessao &&
                passo != EstadoPassoTroca.ConfirmandoAusencia &&
                passo != EstadoPassoTroca.LiberandoNovaReserva)
            {
                var cancelada = estado with
                {
                    EstadoAtual = EstadoPassoTroca.Cancelada,
                    ProximoPasso = null,
                    PassosConcluidos = concluidos.ToArray(),
                    Motivo = "Troca cancelada antes do encerramento; sessão atual mantida.",
                    ProximaAcao = "Continue usando a sessão atual.",
                    AtualizadoEm = _relogio.GetUtcNow(),
                    NovaReservaLiberada = false
                };
                Registrar(cancelada);
                return cancelada;
            }

            estado = estado with
            {
                EstadoAtual = passo,
                ProximoPasso = passo,
                PassosConcluidos = concluidos.ToArray(),
                Motivo = null,
                ProximaAcao = null,
                AtualizadoEm = _relogio.GetUtcNow()
            };
            Registrar(estado);

            ResultadoPassoTroca resultado;
            try
            {
                resultado = await ExecutarPassoAsync(passo, cancellationToken).ConfigureAwait(false);
            }
            catch (OperationCanceledException) when (!concluidos.Contains(EstadoPassoTroca.EncerrandoSessao) &&
                                                     passo is EstadoPassoTroca.AguardandoFimLoteOuCheckpoint
                                                         or EstadoPassoTroca.SincronizandoEConfirmando
                                                         or EstadoPassoTroca.ParandoPonteTelegram)
            {
                var cancelada = estado with
                {
                    EstadoAtual = EstadoPassoTroca.Cancelada,
                    ProximoPasso = null,
                    PassosConcluidos = concluidos.ToArray(),
                    Motivo = "Troca cancelada antes do encerramento; sessão atual mantida.",
                    ProximaAcao = "Continue usando a sessão atual.",
                    AtualizadoEm = _relogio.GetUtcNow(),
                    NovaReservaLiberada = false
                };
                Registrar(cancelada);
                return cancelada;
            }
            catch (Exception ex)
            {
                resultado = ResultadoPassoTroca.Desconhecido(
                    $"Erro inesperado no passo {passo}: {ex.Message}",
                    "Verifique a conexão e retome a troca quando o estado estiver estável.");
            }

            if (resultado.Status != StatusExecucaoPasso.Concluido)
            {
                var interrompida = estado with
                {
                    EstadoAtual = EstadoPassoTroca.Interrompida,
                    ProximoPasso = passo,
                    PassosConcluidos = concluidos.ToArray(),
                    Motivo = resultado.Mensagem,
                    ProximaAcao = resultado.ProximaAcao ?? "Corrija o problema e retome a troca.",
                    AtualizadoEm = _relogio.GetUtcNow(),
                    NovaReservaLiberada = false
                };
                Registrar(interrompida);
                return interrompida;
            }

            concluidos.Add(passo);
        }

        var concluida = estado with
        {
            EstadoAtual = EstadoPassoTroca.Concluida,
            ProximoPasso = null,
            PassosConcluidos = concluidos.ToArray(),
            Motivo = "Troca concluída com segurança; nova reserva liberada.",
            ProximaAcao = null,
            AtualizadoEm = _relogio.GetUtcNow(),
            NovaReservaLiberada = true
        };
        Registrar(concluida);
        return concluida;
    }

    private Task<ResultadoPassoTroca> ExecutarPassoAsync(EstadoPassoTroca passo, CancellationToken cancellationToken) =>
        passo switch
        {
            EstadoPassoTroca.AguardandoFimLoteOuCheckpoint => _passos.AguardarFimLoteOuCheckpointAsync(cancellationToken),
            EstadoPassoTroca.SincronizandoEConfirmando => _passos.SincronizarEConfirmarAsync(cancellationToken),
            EstadoPassoTroca.ParandoPonteTelegram => _passos.PararPonteTelegramAsync(cancellationToken),
            EstadoPassoTroca.EncerrandoSessao => _passos.EncerrarSessaoAsync(cancellationToken),
            EstadoPassoTroca.ConfirmandoAusencia => _passos.ConfirmarAusenciaAsync(cancellationToken),
            EstadoPassoTroca.LiberandoNovaReserva => _passos.LiberarNovaReservaAsync(cancellationToken),
            _ => throw new ArgumentOutOfRangeException(nameof(passo), passo, "Passo de troca inválido.")
        };

    private void Registrar(EstadoTrocaVmPersistido estado)
    {
        _armazenamento.Salvar(estado);
        AoProgredir?.Invoke(estado);
    }
}
