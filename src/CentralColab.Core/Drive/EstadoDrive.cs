namespace CentralColab.Core.Drive;

public enum EstadoInstalacaoDrive
{
    Desconhecido,
    Instalado,
    NaoInstalado
}

public enum EstadoExecucaoDrive
{
    Desconhecido,
    EmExecucao,
    Parado
}

public enum EstadoAcessoRaizDrive
{
    Desconhecido,
    NaoConfigurada,
    Acessivel,
    Inacessivel,
    Ausente
}

public enum DisponibilidadeLocalArquivo
{
    Desconhecida,
    SomenteNaNuvem,
    DisponivelLocalmente,
    Ausente,
    Erro
}

public enum EstadoTransferenciaArquivo
{
    Desconhecido,
    Enviado,
    RecebidoPelaVm,
    RecebidoPeloPc,
    Pendente,
    Erro
}

/// <summary>
/// Prova emitida pela outra ponta (VM ou PC) para comprovar envio ou recebimento.
/// Sem prova válida da outra ponta, o estado de transferência permanece Desconhecido.
/// </summary>
public sealed record ProvaTransferencia(
    bool EmitidaPelaVm,
    string? Sha256,
    long? TamanhoBytes,
    DateTimeOffset? Quando,
    string? Geracao,
    string? Origem);

public sealed record EstadoArquivoDrive(
    string Caminho,
    DisponibilidadeLocalArquivo DisponibilidadeLocal,
    EstadoTransferenciaArquivo Transferencia,
    string? Detalhe = null);

/// <summary>
/// Estados do Google Drive Desktop sempre separados.
/// Aplicativo em execução nunca implica sincronização concluída.
/// </summary>
public sealed record EstadoDrive(
    EstadoInstalacaoDrive Instalacao,
    EstadoExecucaoDrive Execucao,
    EstadoAcessoRaizDrive AcessoRaiz,
    string? RaizSelecionada,
    bool RaizEscolhidaAusente,
    EstadoTransferenciaArquivo SincronizacaoVm,
    string? Mensagem = null)
{
    public static EstadoTransferenciaArquivo AvaliarTransferencia(
        bool vmConectada,
        bool erroDetectado,
        bool pendenciaLocal,
        ProvaTransferencia? prova)
    {
        if (erroDetectado)
        {
            return EstadoTransferenciaArquivo.Erro;
        }

        if (pendenciaLocal)
        {
            return EstadoTransferenciaArquivo.Pendente;
        }

        if (!vmConectada || prova is null)
        {
            return EstadoTransferenciaArquivo.Desconhecido;
        }

        if (string.IsNullOrWhiteSpace(prova.Sha256) && prova.TamanhoBytes is null)
        {
            return EstadoTransferenciaArquivo.Desconhecido;
        }

        return prova.EmitidaPelaVm
            ? EstadoTransferenciaArquivo.RecebidoPelaVm
            : EstadoTransferenciaArquivo.RecebidoPeloPc;
    }

    public static EstadoTransferenciaArquivo ConfirmarEnvio(
        bool gravacaoLocalConcluida,
        bool erroDetectado,
        ProvaTransferencia? provaRecebimentoVm)
    {
        if (erroDetectado)
        {
            return EstadoTransferenciaArquivo.Erro;
        }

        if (!gravacaoLocalConcluida)
        {
            return EstadoTransferenciaArquivo.Pendente;
        }

        if (provaRecebimentoVm is null || !provaRecebimentoVm.EmitidaPelaVm)
        {
            return EstadoTransferenciaArquivo.Desconhecido;
        }

        return string.IsNullOrWhiteSpace(provaRecebimentoVm.Sha256)
            ? EstadoTransferenciaArquivo.Enviado
            : EstadoTransferenciaArquivo.RecebidoPelaVm;
    }
}

public interface IProvedorAtributosArquivo
{
    bool Existe(string caminho);
    FileAttributes ObterAtributos(string caminho);
}

public sealed class ProvedorAtributosArquivoSistema : IProvedorAtributosArquivo
{
    public bool Existe(string caminho) => File.Exists(caminho) || Directory.Exists(caminho);

    public FileAttributes ObterAtributos(string caminho) => File.GetAttributes(caminho);
}

/// <summary>
/// Inspeciona atributos do Windows sem abrir ou baixar o conteúdo de arquivos sob demanda.
/// </summary>
public static class InspetorAtributosDrive
{
    public const int FileAttributeRecallOnOpen = 0x00040000;
    public const int FileAttributeRecallOnDataAccess = 0x00400000;
    public const int FileAttributeOffline = (int)FileAttributes.Offline;

    public static DisponibilidadeLocalArquivo ClassificarAtributos(FileAttributes atributos)
    {
        var valor = (int)atributos;
        var somenteNuvem =
            (valor & FileAttributeRecallOnDataAccess) != 0 ||
            (valor & FileAttributeRecallOnOpen) != 0 ||
            (valor & FileAttributeOffline) != 0;

        return somenteNuvem
            ? DisponibilidadeLocalArquivo.SomenteNaNuvem
            : DisponibilidadeLocalArquivo.DisponivelLocalmente;
    }

    public static EstadoArquivoDrive Inspecionar(
        string caminho,
        IProvedorAtributosArquivo? provedor = null,
        EstadoTransferenciaArquivo transferencia = EstadoTransferenciaArquivo.Desconhecido)
    {
        if (string.IsNullOrWhiteSpace(caminho))
        {
            return new EstadoArquivoDrive(
                caminho,
                DisponibilidadeLocalArquivo.Erro,
                transferencia,
                "Caminho não informado.");
        }

        var impl = provedor ?? new ProvedorAtributosArquivoSistema();
        try
        {
            if (!impl.Existe(caminho))
            {
                return new EstadoArquivoDrive(
                    caminho,
                    DisponibilidadeLocalArquivo.Ausente,
                    transferencia,
                    "Caminho não encontrado.");
            }

            var atributos = impl.ObterAtributos(caminho);
            var disponibilidade = ClassificarAtributos(atributos);
            var detalhe = disponibilidade == DisponibilidadeLocalArquivo.SomenteNaNuvem
                ? "Item disponível apenas na nuvem (não foi baixado)."
                : "Item disponível localmente.";

            return new EstadoArquivoDrive(caminho, disponibilidade, transferencia, detalhe);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or NotSupportedException)
        {
            return new EstadoArquivoDrive(
                caminho,
                DisponibilidadeLocalArquivo.Erro,
                transferencia,
                $"Não foi possível ler os atributos: {ex.Message}");
        }
    }
}
