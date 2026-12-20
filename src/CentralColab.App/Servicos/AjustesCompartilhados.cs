using CentralColab.Core.Ajustes;

namespace CentralColab.App.Servicos;

/// <summary>Única cópia dos ajustes em uso. Sem armazenamento (captura e testes), nada é gravado em disco.</summary>
public sealed class AjustesCompartilhados
{
    private readonly ArmazenamentoAjustes? _armazenamento;

    public AjustesCompartilhados(ArmazenamentoAjustes? armazenamento = null)
    {
        _armazenamento = armazenamento;
        var leitura = armazenamento?.Carregar();
        Atual = leitura?.Ajustes ?? AjustesUsuario.Padrao;
        AvisoLeitura = leitura?.Aviso;
    }

    public event EventHandler? Alterados;

    public AjustesUsuario Atual { get; private set; }

    public string? AvisoLeitura { get; }

    /// <summary>Grava antes de publicar; se a gravação falhar, o valor em uso não muda.</summary>
    public bool TentarAtualizar(Func<AjustesUsuario, AjustesUsuario> alterar, out string? erro)
    {
        ArgumentNullException.ThrowIfNull(alterar);
        var novo = alterar(Atual);
        try
        {
            _armazenamento?.Salvar(novo);
        }
        catch (Exception ex) when (ex is System.IO.IOException or UnauthorizedAccessException or InvalidOperationException or ArgumentException)
        {
            erro = "Não consegui salvar os ajustes neste computador. Os valores anteriores continuam valendo.";
            return false;
        }

        erro = null;
        Atual = novo;
        Alterados?.Invoke(this, EventArgs.Empty);
        return true;
    }
}
