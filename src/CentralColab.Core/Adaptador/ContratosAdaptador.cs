using CentralColab.Core.Consumo;
using CentralColab.Core.Perfis;
using CentralColab.Core.Processos;
using CentralColab.Core.Status;

namespace CentralColab.Core.Adaptador;

public sealed record ResultadoOperacaoStatus(
    bool Sucesso,
    StatusColab? Status,
    ResultadoProcesso ResultadoProcesso,
    string Mensagem);

public sealed record ResultadoIniciar(
    bool Sucesso,
    bool JaEmAndamento,
    bool Cancelada,
    string? FaseFinal,
    ResultadoProcesso? ResultadoProcesso,
    string Mensagem);

public sealed record ResultadoCancelarReserva(
    bool Solicitado,
    string Mensagem);

public sealed record ResultadoParar(
    bool Confirmada,
    StatusColab? StatusPosterior,
    ResultadoProcesso? ResultadoProcesso,
    string Mensagem);

public interface IColabAdaptador
{
    bool InicioEmAndamento { get; }
    Task<ResultadoOperacaoStatus> ConsultarStatusAsync(CancellationToken cancellationToken = default);
    Task<ResultadoIniciar> IniciarAsync(
        PerfilColab perfil,
        Action<string>? aoReceberLinha = null,
        Action<string?>? aoMudarFase = null,
        CancellationToken cancellationToken = default);
    Task<ResultadoCancelarReserva> CancelarReservaAsync(CancellationToken cancellationToken = default);
    Task<ResultadoParar> PararAsync(CancellationToken cancellationToken = default);
    Task<LeituraConsumo> ConsultarConsumoAsync(CancellationToken cancellationToken = default);
}
