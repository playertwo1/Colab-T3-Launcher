using System.IO;
using CentralColab.App.Paginas;
using CentralColab.App.Servicos;
using CentralColab.Core.Ajustes;
using CentralColab.Core.Midia;
using CentralColab.Core.Sessao;
using CentralColab.Core.Vm;
using Xunit;

namespace CentralColab.App.Tests;

public sealed class VmsViewModelsTests : IDisposable
{
    private readonly string _raiz = Directory.CreateTempSubdirectory("central-vms-app-").FullName;

    public void Dispose()
    {
        if (Directory.Exists(_raiz))
        {
            Directory.Delete(_raiz, recursive: true);
        }
    }

    private static AjustesCompartilhados CriarAjustes(
        string? raizDrive = null,
        string? notebookOpenCode = null,
        string? notebookMidia = null)
    {
        var ajustes = new AjustesCompartilhados();
        ajustes.TentarAtualizar(
            a => a with
            {
                RaizDrive = raizDrive,
                NotebookOpenCode = notebookOpenCode,
                NotebookMidia = notebookMidia
            },
            out _);
        return ajustes;
    }

    private void GravarEstado(ModalidadeVm modalidade, string json)
    {
        var caminho = LeitorEstadoVm.ObterCaminho(_raiz, modalidade);
        Directory.CreateDirectory(Path.GetDirectoryName(caminho)!);
        File.WriteAllText(caminho, json);
    }

    [Fact]
    public async Task OpenCode_SemRaizConfigurada_AvisaParaConfigurarNoGoogleDrive()
    {
        var ajustes = CriarAjustes(raizDrive: null);
        var sistema = new ServicoSistemaFalso();
        using var vm = new OpenCodeViewModel(ajustes, sistema, habilitarPolling: false);

        await vm.AtualizarAsync();

        Assert.Contains("Google Drive", vm.Aviso?.Texto, StringComparison.Ordinal);
        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Modelo").Detalhe);
        Assert.False(vm.ComandoAbrirPainel.CanExecute(null));
    }

    [Fact]
    public async Task OpenCode_EstadoAusente_MostraDesconhecidoEBloqueiaPainel()
    {
        var ajustes = CriarAjustes(raizDrive: _raiz);
        var sistema = new ServicoSistemaFalso();
        using var vm = new OpenCodeViewModel(ajustes, sistema, habilitarPolling: false);

        await vm.AtualizarAsync();

        Assert.Contains("Nenhuma sessão", vm.Itens.First(i => i.Titulo == "Situação do sinal").Detalhe, StringComparison.Ordinal);
        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Fase").Detalhe);
        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Modelo").Detalhe);
        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Contexto").Detalhe);
        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Serviço: ollama").Detalhe);
        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Serviço: opencode").Detalhe);
        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Serviço: painel").Detalhe);
        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Serviço: telegram").Detalhe);
        Assert.False(vm.PainelDisponivel);
        Assert.False(vm.ComandoAbrirPainel.CanExecute(null));
    }

    [Fact]
    public async Task OpenCode_SinalAntigo_BloqueiaPainelENaoPareceVmLigada()
    {
        var antiga = DateTimeOffset.UtcNow - TimeSpan.FromMinutes(20);
        GravarEstado(ModalidadeVm.OpenCode, $$"""
        {
          "modo": "opencode",
          "geracao_id": "g1",
          "inicio_utc": "{{antiga:O}}",
          "atualizacao_utc": "{{antiga:O}}",
          "fase": "pronto",
          "modelo": "gemma4:26b",
          "contexto": 32768,
          "servicos": { "ollama": true, "opencode": true, "painel": true, "telegram": false },
          "painel_url": "https://opencode.exemplo.ts.net/"
        }
        """);

        var ajustes = CriarAjustes(raizDrive: _raiz);
        var sistema = new ServicoSistemaFalso();
        using var vm = new OpenCodeViewModel(ajustes, sistema, habilitarPolling: false);

        await vm.AtualizarAsync();

        var itemSituacao = vm.Itens.First(i => i.Titulo == "Situação do sinal");
        Assert.Equal(EstadoItem.Atencao, itemSituacao.Estado);
        Assert.Contains("Sem sinal recente", itemSituacao.Detalhe, StringComparison.Ordinal);
        Assert.NotEqual(EstadoItem.Ok, vm.Itens.First(i => i.Titulo == "Serviço: ollama").Estado);
        Assert.False(vm.PainelDisponivel);
        Assert.False(vm.ComandoAbrirPainel.CanExecute(null));
        vm.ComandoAbrirPainel.Execute(null);
        Assert.Empty(sistema.Urls);
    }

    [Fact]
    public async Task OpenCode_PainelForaDeTsNet_BloqueadoMesmoComSinalRecente()
    {
        var agora = DateTimeOffset.UtcNow;
        GravarEstado(ModalidadeVm.OpenCode, $$"""
        {
          "modo": "opencode",
          "geracao_id": "g1",
          "inicio_utc": "{{agora:O}}",
          "atualizacao_utc": "{{agora:O}}",
          "fase": "pronto",
          "painel_url": "https://evil.example.com/painel"
        }
        """);

        var ajustes = CriarAjustes(raizDrive: _raiz);
        var sistema = new ServicoSistemaFalso();
        using var vm = new OpenCodeViewModel(ajustes, sistema, habilitarPolling: false);

        await vm.AtualizarAsync();

        Assert.False(vm.PainelDisponivel);
        Assert.False(vm.ComandoAbrirPainel.CanExecute(null));
        Assert.Empty(sistema.Urls);
    }

    [Fact]
    public async Task OpenCode_PainelTsNetComSinalRecente_HabilitadoEAbre()
    {
        var agora = DateTimeOffset.UtcNow;
        GravarEstado(ModalidadeVm.OpenCode, $$"""
        {
          "modo": "opencode",
          "geracao_id": "g1",
          "inicio_utc": "{{agora:O}}",
          "atualizacao_utc": "{{agora:O}}",
          "fase": "pronto",
          "painel_url": "https://vm-colab.exemplo.ts.net/"
        }
        """);

        var ajustes = CriarAjustes(raizDrive: _raiz);
        var sistema = new ServicoSistemaFalso();
        using var vm = new OpenCodeViewModel(ajustes, sistema, habilitarPolling: false);

        await vm.AtualizarAsync();

        Assert.True(vm.PainelDisponivel);
        Assert.True(vm.ComandoAbrirPainel.CanExecute(null));
        vm.ComandoAbrirPainel.Execute(null);
        Assert.Single(sistema.Urls);
        Assert.Equal("https://vm-colab.exemplo.ts.net/", sistema.Urls[0].AbsoluteUri);
    }

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("http://colab.research.google.com/drive/1234567890abcdef")]
    [InlineData("https://exemplo.com/notebook")]
    [InlineData("file:///C:/malicioso.exe")]
    public void NotebookInvalido_NaoAbre(string? url)
    {
        var ajustes = CriarAjustes(raizDrive: _raiz, notebookOpenCode: url, notebookMidia: url);
        var sistema = new ServicoSistemaFalso();
        using var openCode = new OpenCodeViewModel(ajustes, sistema, habilitarPolling: false);
        using var midia = new MidiaViewModel(ajustes, sistema, habilitarPolling: false);

        Assert.False(openCode.ComandoAbrirNotebook.CanExecute(null));
        Assert.False(midia.ComandoAbrirNotebook.CanExecute(null));

        openCode.ComandoAbrirNotebook.Execute(null);
        midia.ComandoAbrirNotebook.Execute(null);
        Assert.Empty(sistema.Urls);
    }

    [Fact]
    public void NotebookValido_AbrePeloServicoSistema()
    {
        var ajustes = CriarAjustes(
            raizDrive: _raiz,
            notebookOpenCode: "https://colab.research.google.com/drive/1234567890abcdef",
            notebookMidia: "https://drive.google.com/file/d/abcdef1234567890/view");
        var sistema = new ServicoSistemaFalso();
        using var openCode = new OpenCodeViewModel(ajustes, sistema, habilitarPolling: false);
        using var midia = new MidiaViewModel(ajustes, sistema, habilitarPolling: false);

        Assert.True(openCode.ComandoAbrirNotebook.CanExecute(null));
        openCode.ComandoAbrirNotebook.Execute(null);
        Assert.True(midia.ComandoAbrirNotebook.CanExecute(null));
        midia.ComandoAbrirNotebook.Execute(null);

        Assert.Equal(2, sistema.Urls.Count);
    }

    [Fact]
    public async Task Midia_CamposNulosMostramDesconhecido_ELeRelatorio()
    {
        var agora = DateTimeOffset.UtcNow;
        GravarEstado(ModalidadeVm.Midia, $$"""
        {
          "modo": "midia",
          "geracao_id": "g2",
          "inicio_utc": "{{agora:O}}",
          "atualizacao_utc": "{{agora:O}}",
          "fase": "convertendo",
          "item_atual": null,
          "encoder": null,
          "totais": null
        }
        """);

        var pastaEstado = Path.Combine(_raiz, "midia-av1", "estado");
        Directory.CreateDirectory(pastaEstado);
        await File.WriteAllTextAsync(Path.Combine(pastaEstado, LeitorRelatorioMidia.NomeArquivoConversao), string.Join('\n',
        [
            """{"ok":true,"destino":"ok.mkv","tamanho_antes":1048576,"tamanho_depois":524288,"legenda_pt_br":{"fonte":"existente"}}""",
            """{"ok":false,"destino":"fail.mkv","erro":"erro teste","legenda_pt_br":{"fonte":null}}""",
            """{"ok":true,"destino":"trunc"""
        ]));

        var ajustes = CriarAjustes(raizDrive: _raiz);
        var sistema = new ServicoSistemaFalso();
        using var vm = new MidiaViewModel(ajustes, sistema, habilitarPolling: false);

        await vm.AtualizarAsync();

        Assert.Equal("Nenhum item em conversão", vm.Itens.First(i => i.Titulo == "Item atual").Detalhe);
        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Encoder").Detalhe);
        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Totais da VM").Detalhe);
        Assert.Equal("1", vm.ConvertidosTexto);
        Assert.Equal("1", vm.FalhasTexto);
        Assert.Equal("0", vm.SemLegendaTexto);
        Assert.Equal("Desconhecido", vm.ConflitosTexto);
        Assert.Contains("512,0 KB", vm.EconomiaTexto, StringComparison.Ordinal);
        Assert.True(vm.TemLinhasIlegiveis);
        Assert.Equal(TipoProblemaMidia.Falha, Assert.Single(vm.Problemas).Tipo);
    }

    [Fact]
    public async Task ModoCaptura_NaoLeDisco()
    {
        var agora = DateTimeOffset.UtcNow;
        GravarEstado(ModalidadeVm.OpenCode, $$"""
        {
          "modo": "opencode",
          "geracao_id": "g1",
          "inicio_utc": "{{agora:O}}",
          "atualizacao_utc": "{{agora:O}}",
          "fase": "pronto",
          "modelo": "modelo-real"
        }
        """);

        var ajustes = CriarAjustes(raizDrive: _raiz);
        var sistema = new ServicoSistemaFalso();
        using var vm = new OpenCodeViewModel(ajustes, sistema, permitirLeituraDisco: false, habilitarPolling: false);

        vm.DefinirVisivel(true);
        await vm.AtualizarAsync();

        Assert.Equal("Desconhecido", vm.Itens.First(i => i.Titulo == "Modelo").Detalhe);
        Assert.False(vm.ComandoAtualizar.CanExecute(null));
    }

    [Fact]
    public void Polling_SoAtivoEnquantoVisivelEParaNoDispose()
    {
        var ajustes = CriarAjustes(raizDrive: _raiz);
        var sistema = new ServicoSistemaFalso();
        var vm = new OpenCodeViewModel(
            ajustes,
            sistema,
            habilitarPolling: true,
            aguardar: (_, ct) => Task.Delay(Timeout.Infinite, ct));

        Assert.False(vm.PollingAtivo);

        vm.DefinirVisivel(true);
        Assert.True(vm.PollingAtivo);

        vm.DefinirVisivel(false);
        Assert.False(vm.PollingAtivo);

        vm.DefinirVisivel(true);
        Assert.True(vm.PollingAtivo);

        vm.Dispose();
        Assert.False(vm.PollingAtivo);
    }
}
