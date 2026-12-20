using CentralColab.Core.Status;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class StatusTests
{
    [Fact]
    public void AnalisarLinhas_SessionListedNulo_EhDesconhecidoJamaisParada()
    {
        string[] linhas =
        [
            "Status sem consulta de saldo/consumo; usando colab sessions.",
            "{\"session_registered\": true, \"session_listed\": null, \"state\": \"unknown\", \"profile_index\": null, \"profile\": null, \"model\": null, \"requested_gpu\": null, \"actual_gpu\": null, \"vram_total_mib\": null, \"ollama_processor\": null, \"telemetry_status\": \"unavailable\", \"windows_api_accessible\": null, \"last_read\": \"2026-12-20T12:00:00-03:00\", \"phase\": \"consulta de sessoes falhou\", \"usage\": {\"status\": \"not_queried\", \"balance\": null, \"hourly_rate\": null, \"active_assignments\": null}}",
            "[aviso] diagnostico posterior"
        ];

        var status = AnalisadorStatusColab.AnalisarLinhas(linhas);

        Assert.NotNull(status);
        Assert.Null(status.SessaoListada);
        Assert.Equal(EstadoSessaoColab.Desconhecido, status.EstadoSessao);
        Assert.False(status.ConfirmadaParada);
        Assert.Null(status.GpuReal);
        Assert.Null(status.VramTotalMib);
        Assert.Null(status.ApiWindowsAcessivel);
        Assert.Equal("not_queried", status.Consumo?.Status);
    }

    [Fact]
    public void AnalisarLinha_SessionListedFalse_EhConfirmadaParada()
    {
        const string json = """
            {"session_registered": false, "session_listed": false, "state": "stopped", "profile_index": null, "profile": null, "model": null, "requested_gpu": null, "actual_gpu": null, "vram_total_mib": null, "ollama_processor": null, "telemetry_status": "unavailable", "windows_api_accessible": null, "last_read": "2026-12-20T12:00:00-03:00", "phase": "sessao parada confirmada", "usage": {"status": "not_queried", "balance": null, "hourly_rate": null, "active_assignments": null}}
            """;

        var status = AnalisadorStatusColab.AnalisarLinha(json);

        Assert.NotNull(status);
        Assert.False(status.SessaoListada);
        Assert.Equal(EstadoSessaoColab.Parada, status.EstadoSessao);
        Assert.True(status.ConfirmadaParada);
    }

    [Theory]
    [InlineData("Fase: preparando VM", "preparando VM")]
    [InlineData("GPU alocada: NVIDIA L4 | VRAM: 23034 MiB", "GPU real e VRAM verificadas")]
    [InlineData("Baixando modelo...", "download do modelo")]
    [InlineData("Aguardando a primeira resposta", "primeira resposta do modelo")]
    [InlineData("Resposta da VM: ok", "resposta de texto validada")]
    [InlineData("PRONTO: tudo certo", "pronto: resposta final e API Windows acessível")]
    [InlineData("Falha ao abrir túnel", "falha ou confirmação necessária")]
    [InlineData("VM deste lancador confirmada fora da lista de sessoes.", "parada confirmada")]
    [InlineData("linha comum de log", null)]
    public void TraduzirLinha_RetornaFaseEsperada(string linha, string? esperado)
    {
        Assert.Equal(esperado, TradutorFaseColab.TraduzirLinha(linha));
    }
}
