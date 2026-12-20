using System.Text;
using System.Text.Json;

namespace CentralColab.Core.Consumo;

public sealed record RegistroHistoricoConsumo(
    DateTimeOffset InstanteUtc,
    EstadoConsumo Estado,
    decimal? Saldo,
    decimal? TaxaHoraria,
    int? AtribuicoesAtivas,
    string? Mensagem);

public sealed record ResultadoLeituraHistorico(
    IReadOnlyList<RegistroHistoricoConsumo> Registros,
    int LinhasCorrompidas);

public sealed class HistoricoConsumoJsonl
{
    private static readonly UTF8Encoding Utf8SemBom = new(encoderShouldEmitUTF8Identifier: false);
    private static readonly JsonSerializerOptions OpcoesJson = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase
    };

    private readonly string _caminhoArquivo;
    private readonly Lock _travaArquivo = new();

    public HistoricoConsumoJsonl(string caminhoArquivo)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(caminhoArquivo);
        _caminhoArquivo = caminhoArquivo;
    }

    public void Registrar(LeituraConsumo leitura)
    {
        ArgumentNullException.ThrowIfNull(leitura);

        var registro = new RegistroHistoricoConsumo(
            leitura.LidaEmUtc.ToUniversalTime(),
            leitura.Estado,
            leitura.Saldo,
            leitura.TaxaHoraria,
            leitura.AtribuicoesAtivas,
            SanitizadorSaidaColab.Sanitizar(leitura.Mensagem));

        var linha = JsonSerializer.Serialize(registro, OpcoesJson);

        lock (_travaArquivo)
        {
            var pasta = Path.GetDirectoryName(_caminhoArquivo);
            if (!string.IsNullOrEmpty(pasta))
            {
                Directory.CreateDirectory(pasta);
            }

            using var stream = new FileStream(_caminhoArquivo, FileMode.Append, FileAccess.Write, FileShare.Read);
            using var escritor = new StreamWriter(stream, Utf8SemBom);
            escritor.WriteLine(linha);
            escritor.Flush();
        }
    }

    public ResultadoLeituraHistorico LerTodos()
    {
        lock (_travaArquivo)
        {
            if (!File.Exists(_caminhoArquivo))
            {
                return new ResultadoLeituraHistorico([], 0);
            }

            var registros = new List<RegistroHistoricoConsumo>();
            var corrompidas = 0;

            foreach (var linha in File.ReadLines(_caminhoArquivo, Utf8SemBom))
            {
                if (string.IsNullOrWhiteSpace(linha))
                {
                    continue;
                }

                try
                {
                    var item = JsonSerializer.Deserialize<RegistroHistoricoConsumo>(linha, OpcoesJson);
                    if (item is null)
                    {
                        corrompidas++;
                        continue;
                    }

                    registros.Add(item with { InstanteUtc = item.InstanteUtc.ToUniversalTime() });
                }
                catch (JsonException)
                {
                    corrompidas++;
                }
            }

            return new ResultadoLeituraHistorico(registros, corrompidas);
        }
    }
}
