using CentralColab.App.Comum;
using CentralColab.Core.Status;

namespace CentralColab.App.Servicos;

public sealed class EstadoSessaoCompartilhado : Observavel
{
    private StatusColab? _ultimoStatus;
    private bool _inicioEmAndamento;
    private bool _sessaoConfirmadaAtiva;
    private string _resumoCompatibilidade = "Ainda não verificado";
    private string _resumoConsumo = "Ainda não consultado";
    private string _resumoDiagnostico = "Ainda não verificado";
    private string _estadoCompatibilidade = "Desconhecido";
    private string _estadoConsumo = "Desconhecido";
    private string _estadoDiagnostico = "Desconhecido";

    public event EventHandler? SessaoAlterada;

    public StatusColab? UltimoStatus
    {
        get => _ultimoStatus;
        set
        {
            if (Definir(ref _ultimoStatus, value))
            {
                SessaoConfirmadaAtiva = value is { EstadoSessao: EstadoSessaoColab.Pronta or EstadoSessaoColab.Iniciando };
                SessaoAlterada?.Invoke(this, EventArgs.Empty);
            }
        }
    }

    public bool InicioEmAndamento
    {
        get => _inicioEmAndamento;
        set
        {
            if (Definir(ref _inicioEmAndamento, value))
            {
                SessaoAlterada?.Invoke(this, EventArgs.Empty);
            }
        }
    }

    public bool SessaoConfirmadaAtiva
    {
        get => _sessaoConfirmadaAtiva;
        set
        {
            if (Definir(ref _sessaoConfirmadaAtiva, value))
            {
                SessaoAlterada?.Invoke(this, EventArgs.Empty);
            }
        }
    }

    public string ResumoCompatibilidade
    {
        get => _resumoCompatibilidade;
        set => Definir(ref _resumoCompatibilidade, value);
    }

    public string EstadoCompatibilidade
    {
        get => _estadoCompatibilidade;
        set => Definir(ref _estadoCompatibilidade, value);
    }

    public string ResumoConsumo
    {
        get => _resumoConsumo;
        set => Definir(ref _resumoConsumo, value);
    }

    public string EstadoConsumo
    {
        get => _estadoConsumo;
        set => Definir(ref _estadoConsumo, value);
    }

    public string ResumoDiagnostico
    {
        get => _resumoDiagnostico;
        set => Definir(ref _resumoDiagnostico, value);
    }

    public string EstadoDiagnostico
    {
        get => _estadoDiagnostico;
        set => Definir(ref _estadoDiagnostico, value);
    }
}
