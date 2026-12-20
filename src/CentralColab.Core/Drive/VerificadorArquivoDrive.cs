using System.Security.Cryptography;

namespace CentralColab.Core.Drive;

public sealed record ProgressoVerificacaoArquivo(
    long BytesLidos,
    long TotalBytes);

public sealed record ResultadoVerificacaoArquivo(
    bool Corresponde,
    bool TamanhoCorresponde,
    bool Sha256Corresponde,
    long TamanhoObservado,
    string Sha256Observado,
    string Mensagem);

public static class VerificadorArquivoDrive
{
    private const int TamanhoBuffer = 81920;

    public static async Task<ResultadoVerificacaoArquivo> VerificarAsync(
        string caminhoArquivo,
        long? tamanhoEsperado,
        string? sha256Esperado,
        IProgress<ProgressoVerificacaoArquivo>? progresso = null,
        CancellationToken cancellationToken = default)
    {
        if (string.IsNullOrWhiteSpace(caminhoArquivo))
        {
            throw new ArgumentException("Caminho do arquivo não informado.", nameof(caminhoArquivo));
        }

        var info = new FileInfo(caminhoArquivo);
        if (!info.Exists)
        {
            return new ResultadoVerificacaoArquivo(
                Corresponde: false,
                TamanhoCorresponde: false,
                Sha256Corresponde: false,
                TamanhoObservado: 0,
                Sha256Observado: string.Empty,
                Mensagem: "Arquivo não encontrado para verificação.");
        }

        var totalBytes = info.Length;
        long bytesLidos = 0;

        using var sha = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        var buffer = new byte[TamanhoBuffer];

        await using var fluxo = new FileStream(
            caminhoArquivo,
            FileMode.Open,
            FileAccess.Read,
            FileShare.Read,
            TamanhoBuffer,
            useAsync: true);

        while (true)
        {
            var lidos = await fluxo.ReadAsync(buffer.AsMemory(0, buffer.Length), cancellationToken).ConfigureAwait(false);
            if (lidos == 0)
            {
                break;
            }

            sha.AppendData(buffer, 0, lidos);
            bytesLidos += lidos;
            progresso?.Report(new ProgressoVerificacaoArquivo(bytesLidos, totalBytes));
        }

        var hashObservado = Convert.ToHexStringLower(sha.GetHashAndReset());
        var tamanhoOk = tamanhoEsperado is null || bytesLidos == tamanhoEsperado.Value;
        var hashOk = string.IsNullOrWhiteSpace(sha256Esperado) ||
                     string.Equals(hashObservado, sha256Esperado.Trim(), StringComparison.OrdinalIgnoreCase);

        var corresponde = tamanhoOk && hashOk;
        var mensagem = corresponde
            ? "Tamanho e SHA-256 conferem com os valores informados pela outra ponta."
            : !tamanhoOk && !hashOk
                ? "Tamanho e SHA-256 divergem dos valores informados."
                : !tamanhoOk
                    ? $"Tamanho divergente: esperado {tamanhoEsperado} bytes, encontrado {bytesLidos} bytes."
                    : "SHA-256 divergente do valor informado.";

        return new ResultadoVerificacaoArquivo(
            Corresponde: corresponde,
            TamanhoCorresponde: tamanhoOk,
            Sha256Corresponde: hashOk,
            TamanhoObservado: bytesLidos,
            Sha256Observado: hashObservado,
            Mensagem: mensagem);
    }
}
