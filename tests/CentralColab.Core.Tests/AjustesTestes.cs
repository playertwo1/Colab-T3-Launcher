using System.Text.Json;
using CentralColab.Core.Ajustes;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class AjustesTestes : IDisposable
{
    private readonly string _pastaTemp;

    public AjustesTestes()
    {
        _pastaTemp = Path.Combine(Path.GetTempPath(), $"central-colab-ajustes-{Guid.NewGuid():N}");
        Directory.CreateDirectory(_pastaTemp);
    }

    public void Dispose()
    {
        if (Directory.Exists(_pastaTemp))
        {
            Directory.Delete(_pastaTemp, recursive: true);
        }
    }

    [Fact]
    public void Carregar_ArquivoInexistente_RetornaPadraoSemAviso()
    {
        var caminho = Path.Combine(_pastaTemp, "ajustes.json");
        var arm = new ArmazenamentoAjustes(caminho);

        var resultado = arm.Carregar();

        Assert.False(resultado.ArquivoExistia);
        Assert.False(resultado.RestauradoDoPadrao);
        Assert.Null(resultado.Aviso);
        Assert.Null(resultado.CaminhoBackupCorrompido);
        Assert.Equal(AjustesUsuario.IntervaloConsultaPadraoSegundos, resultado.Ajustes.IntervaloConsultaSegundos);
    }

    [Fact]
    public void SalvarECarregar_PreservaTodosCamposEExtrasFuturos()
    {
        var caminho = Path.Combine(_pastaTemp, "ajustes.json");
        var arm = new ArmazenamentoAjustes(caminho);
        var jsonFuturo = """
        {
          "versao_esquema": 3,
          "raiz_drive": "X:\\Meu Drive",
          "notebook_opencode": "1AbCdEfGhIjKlMnOpQr",
          "notebook_midia": "https://colab.research.google.com/drive/9ZyXwVuTsRqPoNmLkJi",
          "alertas_consumo": {
            "ativos": true,
            "saldo_minimo": 12.5,
            "taxa_horaria_maxima": 3.0,
            "alerta_futuro": "ativado"
          },
          "intervalo_consulta_segundos": 45,
          "campo_futuro": { "ativo": true, "limite": 7 }
        }
        """;
        File.WriteAllText(caminho, jsonFuturo);

        var leitura = arm.Carregar();
        Assert.True(leitura.ArquivoExistia);
        Assert.False(leitura.RestauradoDoPadrao);
        Assert.Equal("X:\\Meu Drive", leitura.Ajustes.RaizDrive);
        Assert.Equal("1AbCdEfGhIjKlMnOpQr", leitura.Ajustes.NotebookOpenCode);
        Assert.Equal(45, leitura.Ajustes.IntervaloConsultaSegundos);

        arm.Salvar(leitura.Ajustes with { RaizDrive = "D:\\My Drive" });

        using var doc = JsonDocument.Parse(File.ReadAllText(caminho));
        Assert.Equal("D:\\My Drive", doc.RootElement.GetProperty("raiz_drive").GetString());
        Assert.Equal(7, doc.RootElement.GetProperty("campo_futuro").GetProperty("limite").GetInt32());
        Assert.Equal("ativado", doc.RootElement.GetProperty("alertas_consumo").GetProperty("alerta_futuro").GetString());
    }

    [Theory]
    [InlineData("{ json quebrado")]
    [InlineData("[1, 2, 3]")]
    public void Carregar_AjustesCorrompidos_PreservaBackupERetornaPadraoComAviso(string conteudo)
    {
        var caminho = Path.Combine(_pastaTemp, "ajustes.json");
        var relogio = new RelogioFalso(new DateTimeOffset(2026, 12, 20, 15, 30, 0, TimeSpan.Zero));
        File.WriteAllText(caminho, conteudo);

        var arm = new ArmazenamentoAjustes(caminho, relogio);
        var leitura = arm.Carregar();

        Assert.True(leitura.ArquivoExistia);
        Assert.True(leitura.RestauradoDoPadrao);
        Assert.NotNull(leitura.Aviso);
        Assert.NotNull(leitura.CaminhoBackupCorrompido);
        Assert.True(File.Exists(leitura.CaminhoBackupCorrompido));
        Assert.Equal(conteudo, File.ReadAllText(leitura.CaminhoBackupCorrompido));
        Assert.False(File.Exists(caminho));
    }

    [Theory]
    [InlineData("token_colab")]
    [InlineData("senha")]
    [InlineData("api_key")]
    public void Salvar_ComCampoExtraSensivel_Recusa(string chaveProibida)
    {
        var caminho = Path.Combine(_pastaTemp, "ajustes.json");
        var arm = new ArmazenamentoAjustes(caminho);
        using var doc = JsonDocument.Parse("\"valor\"");

        var ajustes = AjustesUsuario.Padrao with
        {
            CamposExtras = new Dictionary<string, JsonElement>
            {
                [chaveProibida] = doc.RootElement.Clone()
            }
        };

        Assert.Throws<InvalidOperationException>(() => arm.Salvar(ajustes));
        Assert.False(File.Exists(caminho));
    }
}
