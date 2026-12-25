namespace CentralColab.Core.Perfis;

public sealed record PerfilColab(
    int Indice,
    string Nome,
    string Gpu,
    string Modelo,
    int VramMinimaMib,
    int Contexto);

public static class CatalogoPerfis
{
    public static IReadOnlyList<PerfilColab> Todos { get; } =
    [
        new(1, "Gemma 4 26B Q4 / L4 (32K)", "L4", "gemma4:26b-a4b-it-q4_K_M", 21500, 32768),
        new(2, "Gemma 4 26B Q8 / A100", "A100", "gemma4:26b-a4b-it-q8_0", 35000, 4096),
        new(3, "Qwen3-Coder-Next 80B Q4 / H100", "H100", "qwen3-coder-next:q4_K_M", 70000, 8192),
        new(4, "Gemma 4 12B Q4 / G4", "G4", "gemma4:12b-it-q4_K_M", 13000, 4096),
        new(5, "Qwen3-Coder 30B Q4 / L4", "L4", "qwen3-coder:30b-a3b-q4_K_M", 21500, 4096),
        new(6, "GLM-5.3-Flash Uncensored EXL3 2.51 bpw / G4 96 GB (Maya experimental)", "G4", "glm-5.3-flash-uncensored-2.51bpw", 94000, 131072),
        new(7, "Muse Glimmer 1.5 30B Q4 / L4 (256K experimental)", "L4", "muse-glimmer-1.5:30b-q4_K", 21500, 262144)
    ];

    public static PerfilColab? ObterPorIndice(int indice)
    {
        foreach (var perfil in Todos)
        {
            if (perfil.Indice == indice)
            {
                return perfil;
            }
        }

        return null;
    }
}
