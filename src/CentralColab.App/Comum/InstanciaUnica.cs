using System.Runtime.InteropServices;
using System.Security.Principal;

namespace CentralColab.App.Comum;

public sealed class InstanciaUnica : IDisposable
{
    private const int SwRestore = 9;
    private readonly Mutex _mutex;
    private readonly bool _possuiTrava;
    private readonly string _tituloJanela;

    public InstanciaUnica(string tituloJanela = "Central Colab")
    {
        _tituloJanela = tituloJanela;
        var identidade = ObterChaveUsuario();
        _mutex = new Mutex(true, $@"Local\CentralColab.App.{identidade}", out _possuiTrava);
    }

    public bool EhPrimeira => _possuiTrava;

    public void TrazerExistenteParaFrente()
    {
        var janela = FindWindow(null, _tituloJanela);
        if (janela == IntPtr.Zero)
        {
            return;
        }

        if (IsIconic(janela))
        {
            ShowWindow(janela, SwRestore);
        }

        SetForegroundWindow(janela);
    }

    public void Dispose()
    {
        if (_possuiTrava)
        {
            try
            {
                _mutex.ReleaseMutex();
            }
            catch (ApplicationException)
            {
                // Já liberado ou thread diferente.
            }
        }

        _mutex.Dispose();
    }

    private static string ObterChaveUsuario()
    {
        try
        {
            using var usuario = WindowsIdentity.GetCurrent();
            if (usuario.User?.Value is { Length: > 0 } sid)
            {
                return sid;
            }
        }
        catch
        {
            // Usa nome de usuário como alternativa.
        }

        return Environment.UserName.Replace('\\', '_').Replace(' ', '_');
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindow(string? lpClassName, string? lpWindowName);

    [DllImport("user32.dll")]
    private static extern bool IsIconic(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    private static extern bool SetForegroundWindow(IntPtr hWnd);
}
