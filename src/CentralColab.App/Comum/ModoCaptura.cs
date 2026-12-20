using System.Globalization;
using System.IO;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using CentralColab.App.Paginas;

namespace CentralColab.App.Comum;

public sealed record OpcoesCaptura(string Pasta, int LarguraPixels, int AlturaPixels, double Escala)
{
    public double LarguraLogica => Math.Round(LarguraPixels / Escala, MidpointRounding.AwayFromZero);
    public double AlturaLogica => Math.Round(AlturaPixels / Escala, MidpointRounding.AwayFromZero);

    public static OpcoesCaptura? TentarLer(string[] args)
    {
        for (var i = 0; i < args.Length; i++)
        {
            if (!string.Equals(args[i], "--capturar", StringComparison.OrdinalIgnoreCase))
            {
                continue;
            }

            if (i + 1 >= args.Length)
            {
                return null;
            }

            var pasta = args[i + 1];
            var largura = 1120;
            var altura = 720;
            var escala = 1.0;

            if (i + 2 < args.Length && int.TryParse(args[i + 2], NumberStyles.Integer, CultureInfo.InvariantCulture, out var l) && l > 0)
            {
                largura = l;
            }

            if (i + 3 < args.Length && int.TryParse(args[i + 3], NumberStyles.Integer, CultureInfo.InvariantCulture, out var a) && a > 0)
            {
                altura = a;
            }

            if (i + 4 < args.Length && double.TryParse(args[i + 4], NumberStyles.Float, CultureInfo.InvariantCulture, out var e) && e > 0)
            {
                escala = e;
            }

            return new OpcoesCaptura(pasta, largura, altura, escala);
        }

        return null;
    }
}

public static class ModoCaptura
{
    public static void Executar(OpcoesCaptura opcoes, MainWindow janela, PrincipalViewModel vm)
    {
        Directory.CreateDirectory(opcoes.Pasta);

        janela.WindowStartupLocation = WindowStartupLocation.Manual;
        janela.Left = -32000;
        janela.Top = -32000;
        janela.ShowActivated = false;
        janela.ShowInTaskbar = false;
        janela.WindowStyle = WindowStyle.None;
        janela.ResizeMode = ResizeMode.NoResize;
        janela.MinWidth = 0;
        janela.MinHeight = 0;
        janela.Width = opcoes.LarguraLogica;
        janela.Height = opcoes.AlturaLogica;

        janela.Show();
        AguardarRender();

        var todas = vm.PaginasPrincipais.Concat(vm.PaginasRodape).ToList();
        var indice = 1;

        foreach (var pagina in todas)
        {
            vm.SelecionarPagina(pagina, animar: false);
            AguardarRender();

            var raiz = janela.Content as FrameworkElement ?? janela;
            raiz.Measure(new Size(opcoes.LarguraLogica, opcoes.AlturaLogica));
            raiz.Arrange(new Rect(0, 0, opcoes.LarguraLogica, opcoes.AlturaLogica));
            raiz.UpdateLayout();
            AguardarRender();

            var bitmap = new RenderTargetBitmap(
                opcoes.LarguraPixels,
                opcoes.AlturaPixels,
                96.0 * opcoes.Escala,
                96.0 * opcoes.Escala,
                PixelFormats.Pbgra32);

            bitmap.Render(raiz);

            var encoder = new PngBitmapEncoder();
            encoder.Frames.Add(BitmapFrame.Create(bitmap));

            var nomeArquivo = $"{indice:D2}-{pagina.Slug}.png";
            var caminho = Path.Combine(opcoes.Pasta, nomeArquivo);
            using (var stream = File.Create(caminho))
            {
                encoder.Save(stream);
            }

            indice++;
        }

        janela.Close();
    }

    private static void AguardarRender()
    {
        var frame = new DispatcherFrame();
        Dispatcher.CurrentDispatcher.BeginInvoke(
            DispatcherPriority.ApplicationIdle,
            new DispatcherOperationCallback(_ =>
            {
                frame.Continue = false;
                return null;
            }),
            null);
        Dispatcher.PushFrame(frame);
    }
}
