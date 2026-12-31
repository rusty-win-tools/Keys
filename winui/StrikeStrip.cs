using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.UI;

namespace RustyPreview;

internal sealed class StrikeStrip
{
    internal static readonly (string Name, Color Color)[] Palette =
    [
        ("Jade", Color.FromArgb(255, 41, 169, 118)), ("Iris", Color.FromArgb(255, 144, 116, 241)),
        ("Sky", Color.FromArgb(255, 51, 151, 233)), ("Amber", Color.FromArgb(255, 223, 138, 32)),
        ("Rose", Color.FromArgb(255, 220, 94, 135)), ("Teal", Color.FromArgb(255, 31, 169, 177))
    ];
    private readonly Canvas canvas = new() { Height = 88 };
    private readonly TextBlock indicator = new()
    {
        HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center
    };
    private readonly DispatcherTimer timer = new() { Interval = TimeSpan.FromMilliseconds(25) };
    private readonly List<(long Start, double Center)> pulses = [];
    private readonly SolidColorBrush ink = new();
    private string mode = "Off";
    private double intensity, duration, next;
    private bool reduced;
    internal Grid Surface { get; } = new();

    internal StrikeStrip()
    {
        Surface.Children.Add(canvas);
        Surface.Children.Add(indicator);
        timer.Tick += (_, _) => Render();
        canvas.SizeChanged += (_, _) => Render();
    }

    internal void Configure(string effect, int color, double strength, double trail, bool stationary)
    {
        mode = effect;
        intensity = strength;
        duration = trail;
        reduced = stationary;
        ink.Color = Palette[Math.Clamp(color, 0, Palette.Length - 1)].Color;
        Surface.Visibility = mode == "Off" ? Visibility.Collapsed : Visibility.Visible;
        Reset();
    }

    internal void Reset()
    {
        pulses.Clear();
        timer.Stop();
        Render();
    }

    internal void Tap()
    {
        if (mode == "Off") return;
        if (pulses.Count == 12) pulses.RemoveAt(0);
        next = (next + 0.618) % 1;
        pulses.Add((Environment.TickCount64, 0.12 + next * 0.76));
        Render();
        timer.Start();
    }

    private void Render()
    {
        double width = canvas.ActualWidth;
        long now = Environment.TickCount64;
        pulses.RemoveAll(p => now - p.Start >= duration);
        if (pulses.Count == 0) timer.Stop();
        canvas.Children.Clear();
        indicator.Text = reduced ? (pulses.Count == 0 ? "Ready" : "Input") : "";
        if (mode == "Off" || width < 1 || reduced) return;
        var wave = pulses.Select(p => (p.Center, Age: (now - p.Start) / duration)).ToArray();
        void Place(Shape shape, double center, double opacity)
        {
            shape.Opacity = opacity;
            Canvas.SetTop(shape, (88 - shape.Height) * 0.5);
            Canvas.SetLeft(shape, width * center - shape.Width * 0.5);
            canvas.Children.Add(shape);
        }
        if (mode == "Rings")
        {
            for (int i = 1; i <= 24; i++)
                Place(new Ellipse { Width = 4, Height = 4, Fill = ink }, i / 25d, 0.35);
            foreach (var (center, age) in wave)
            {
                double size = 14 + age * 70;
                Place(new Ellipse { Width = size, Height = size, Stroke = ink, StrokeThickness = 2 },
                    center, (1 - age) * intensity);
                Place(new Ellipse { Width = 12, Height = 12, Fill = ink }, center, (1 - age) * intensity);
            }
        }
        else if (mode == "Bars")
        {
            int bars = Math.Max(1, (int)(width / 12));
            for (int i = 0; i < bars; i++)
            {
                double x = (i + 0.5) / bars;
                double level = wave.Select(p =>
                    Math.Exp(-15 * Math.Abs(Math.Abs(x - p.Center) - 0.25 * p.Age)) * (1 - p.Age))
                    .DefaultIfEmpty().Max();
                Place(new Rectangle { Width = 6, Height = 6 + 76 * level * intensity, Fill = ink,
                    RadiusX = 3, RadiusY = 3 }, x, 0.25 + 0.75 * level);
            }
        }
        else
        {
            foreach (int phase in new[] { -1, 1 })
            {
                var line = new Polyline { Points = new(), Stroke = ink, StrokeThickness = 2, Opacity = phase > 0 ? 1 : 0.45 };
                for (int i = 0; i <= 96; i++)
                {
                    double x = i / 96d;
                    double height = wave.Sum(p =>
                    {
                        double d = Math.Abs(x - p.Center);
                        return Math.Cos(d * 42 - p.Age * 8) * Math.Exp(-4 * d) * (1 - p.Age);
                    });
                    line.Points.Add(new(x * width, 44 + phase * (5 * Math.Sin(x * 12) + 38 * intensity * Math.Tanh(height))));
                }
                canvas.Children.Add(line);
            }
        }
    }
}
