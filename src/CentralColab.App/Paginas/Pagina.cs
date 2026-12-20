using System.Collections.ObjectModel;
using System.Globalization;
using System.Text;
using System.Windows.Input;
using CentralColab.App.Comum;

namespace CentralColab.App.Paginas;

public enum EstadoItem
{
    Desconhecido,
    Ok,
    Atencao,
    Erro,
    Andamento
}

public sealed class AvisoPagina : Observavel
{
    private string _texto;
    private EstadoItem _estado;

    public AvisoPagina(string texto, EstadoItem estado = EstadoItem.Atencao)
    {
        _texto = texto;
        _estado = estado;
    }

    public string Texto
    {
        get => _texto;
        set => Definir(ref _texto, value);
    }

    public EstadoItem Estado
    {
        get => _estado;
        set
        {
            if (Definir(ref _estado, value))
            {
                AoAlterar(nameof(SimboloEstado));
                AoAlterar(nameof(NomeEstado));
            }
        }
    }

    public string NomeEstado => ItemEstado.ObterNomeEstado(_estado);

    public string SimboloEstado => ItemEstado.ObterSimboloEstado(_estado);
}

public sealed class ItemEstado : Observavel
{
    private string _titulo;
    private string _detalhe;
    private EstadoItem _estado;
    private ICommand? _abrir;
    private string? _rotuloAbrir;

    public ItemEstado(
        string titulo,
        string detalhe = "Ainda não verificado",
        EstadoItem estado = EstadoItem.Desconhecido,
        ICommand? abrir = null,
        string? rotuloAbrir = null)
    {
        _titulo = titulo;
        _detalhe = detalhe;
        _estado = estado;
        _abrir = abrir;
        _rotuloAbrir = rotuloAbrir;
    }

    public string Titulo
    {
        get => _titulo;
        set
        {
            if (Definir(ref _titulo, value))
            {
                AoAlterar(nameof(NomeAcessivel));
            }
        }
    }

    public string Detalhe
    {
        get => _detalhe;
        set
        {
            if (Definir(ref _detalhe, value))
            {
                AoAlterar(nameof(NomeAcessivel));
            }
        }
    }

    public EstadoItem Estado
    {
        get => _estado;
        set
        {
            if (Definir(ref _estado, value))
            {
                AoAlterar(nameof(NomeEstado));
                AoAlterar(nameof(SimboloEstado));
                AoAlterar(nameof(NomeAcessivel));
            }
        }
    }

    public ICommand? Abrir
    {
        get => _abrir;
        set
        {
            if (Definir(ref _abrir, value))
            {
                AoAlterar(nameof(TemAcao));
            }
        }
    }

    public string? RotuloAbrir
    {
        get => _rotuloAbrir;
        set => Definir(ref _rotuloAbrir, value);
    }

    public bool TemAcao => _abrir is not null;

    public string NomeEstado => ObterNomeEstado(_estado);

    public string SimboloEstado => ObterSimboloEstado(_estado);

    public string NomeAcessivel => $"{Titulo}, {NomeEstado}. {Detalhe}";

    public static string ObterNomeEstado(EstadoItem estado) => estado switch
    {
        EstadoItem.Ok => "Concluído",
        EstadoItem.Atencao => "Atenção",
        EstadoItem.Erro => "Erro",
        EstadoItem.Andamento => "Em andamento",
        _ => "Ainda não verificado"
    };

    public static string ObterSimboloEstado(EstadoItem estado) => estado switch
    {
        EstadoItem.Ok => "\uE73E",
        EstadoItem.Atencao => "\uE7BA",
        EstadoItem.Erro => "\uE711",
        EstadoItem.Andamento => "\uE895",
        _ => "\uE9CE"
    };
}

public class Pagina : Observavel
{
    private string _nome;
    private string _icone;
    private string _titulo;
    private string _subtitulo;
    private string? _nota;
    private AvisoPagina? _aviso;
    private bool _ocupada;
    private string? _rotuloAcaoPrincipal;
    private ICommand? _acaoPrincipal;
    private string? _rotuloAcaoSecundaria;
    private ICommand? _acaoSecundaria;

    public Pagina(
        string nome,
        string icone,
        string titulo,
        string subtitulo,
        IEnumerable<ItemEstado>? itens = null,
        string? nota = null,
        string? slug = null)
    {
        _nome = nome;
        _icone = icone;
        _titulo = titulo;
        _subtitulo = subtitulo;
        _nota = nota;
        Slug = slug ?? GerarSlug(nome);
        Itens = new ObservableCollection<ItemEstado>(itens ?? []);
    }

    public string Slug { get; }

    public string Nome
    {
        get => _nome;
        set => Definir(ref _nome, value);
    }

    public string Icone
    {
        get => _icone;
        set => Definir(ref _icone, value);
    }

    public string Titulo
    {
        get => _titulo;
        set => Definir(ref _titulo, value);
    }

    public string Subtitulo
    {
        get => _subtitulo;
        set => Definir(ref _subtitulo, value);
    }

    public ObservableCollection<ItemEstado> Itens { get; }

    public string? Nota
    {
        get => _nota;
        set
        {
            if (Definir(ref _nota, value))
            {
                AoAlterar(nameof(TemNota));
            }
        }
    }

    public bool TemNota => !string.IsNullOrWhiteSpace(_nota);

    public AvisoPagina? Aviso
    {
        get => _aviso;
        set
        {
            if (Definir(ref _aviso, value))
            {
                AoAlterar(nameof(TemAviso));
            }
        }
    }

    public bool TemAviso => _aviso is not null && !string.IsNullOrWhiteSpace(_aviso.Texto);

    public bool Ocupada
    {
        get => _ocupada;
        set => Definir(ref _ocupada, value);
    }

    public string? RotuloAcaoPrincipal
    {
        get => _rotuloAcaoPrincipal;
        set => Definir(ref _rotuloAcaoPrincipal, value);
    }

    public ICommand? AcaoPrincipal
    {
        get => _acaoPrincipal;
        set
        {
            if (Definir(ref _acaoPrincipal, value))
            {
                AoAlterar(nameof(TemAcaoPrincipal));
                AoAlterar(nameof(TemRodapeAcoes));
            }
        }
    }

    public bool TemAcaoPrincipal => _acaoPrincipal is not null && !string.IsNullOrWhiteSpace(_rotuloAcaoPrincipal);

    public string? RotuloAcaoSecundaria
    {
        get => _rotuloAcaoSecundaria;
        set => Definir(ref _rotuloAcaoSecundaria, value);
    }

    public ICommand? AcaoSecundaria
    {
        get => _acaoSecundaria;
        set
        {
            if (Definir(ref _acaoSecundaria, value))
            {
                AoAlterar(nameof(TemAcaoSecundaria));
                AoAlterar(nameof(TemRodapeAcoes));
            }
        }
    }

    public bool TemAcaoSecundaria => _acaoSecundaria is not null && !string.IsNullOrWhiteSpace(_rotuloAcaoSecundaria);

    public bool TemRodapeAcoes => TemAcaoPrincipal || TemAcaoSecundaria;

    private static string GerarSlug(string texto)
    {
        var normalizado = texto.Normalize(NormalizationForm.FormD);
        var sb = new StringBuilder(normalizado.Length);
        foreach (var ch in normalizado)
        {
            var cat = CharUnicodeInfo.GetUnicodeCategory(ch);
            if (cat == UnicodeCategory.NonSpacingMark)
            {
                continue;
            }

            if (char.IsLetterOrDigit(ch))
            {
                sb.Append(char.ToLowerInvariant(ch));
            }
            else if (sb.Length > 0 && sb[^1] != '-')
            {
                sb.Append('-');
            }
        }

        return sb.ToString().Trim('-');
    }
}
