using System.Text.Json;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Storage;
using Windows.System;
using Windows.UI.Core;

namespace RustyPreview;

public sealed partial class MainWindow
{
    private readonly ComboBox voice = new() { Header = "Voice", HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly ComboBox effect = new() { Header = "Stroke effect", HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly ComboBox color = new() { Header = "Color", HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly Slider volume = new(), accents = new(), pitch = new(), release = new(), strength = new(), trail = new();
    private readonly CheckBox mute = new() { Content = "Mute", IsEnabled = false };
    private readonly CheckBox reduced = new() { Content = "Reduce motion", IsEnabled = false };
    private readonly TextBlock soundState = Caption("Loading design…"), character = Caption(""), count = Caption("");
    private readonly StackPanel presets = new() { Spacing = 10 };
    private readonly TextBox presetName = new() { PlaceholderText = "Preset name", MaxLength = 40 };
    private readonly TextBox pad = new()
    {
        AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, MaxLength = 32768, FontSize = 18,
        Padding = new(16), PlaceholderText = "Type here to try your design…",
        IsSpellCheckEnabled = false, IsTextPredictionEnabled = false
    };
    private readonly StrikeStrip strip = new();
    private readonly DispatcherTimer audioCheck = new() { Interval = TimeSpan.FromMilliseconds(1250) };
    private readonly bool systemReduced = !new Windows.UI.ViewManagement.UISettings().AnimationsEnabled;
    private readonly Dictionary<string, string> voices = [];
    private readonly Button clearPad = new() { Content = "Clear…", IsEnabled = false };
    private readonly StackPanel mixControls = new() { Spacing = 12 };
    private readonly StackPanel effectControls = new() { Spacing = 8 };
    private readonly Button retry = new() { Content = "Retry", Visibility = Visibility.Collapsed };
    private readonly Button temporary = new() { Content = "Temporary only", Visibility = Visibility.Collapsed };
    private readonly Button enableSaving = new() { Content = "Back up and enable saving…" };
    private readonly Button savePreset = new() { Content = "Save design", IsEnabled = false, Style = StyleFor("AccentButtonStyle") };
    private readonly InfoBar storage = new() { Title = "Temporary designs only", IsClosable = false, Severity = InfoBarSeverity.Warning };
    private readonly ContentControl mixer = new() { HorizontalContentAlignment = HorizontalAlignment.Stretch, IsEnabled = false };
    private bool ready, updating, audioFailed, mixDirty, savedReduced, temporaryChanges, saving;
    private bool composing;
    private string? designPath;
    private string? nextStrike;
    private Task? writing, loading;

    private void BuildPages()
    {
        BuildShortcutHelp();
        CanClosePreviewAsync = async () =>
        {
            if (saving) return false;
            if (writing != null) await writing;
            bool draftName = !string.IsNullOrWhiteSpace(presetName.Text);
            if (!temporaryChanges && !draftName && pad.Text.Length == 0) return true;
            var losses = new List<string>();
            if (pad.Text.Length != 0) losses.Add("The writing pad is kept in memory only. Copy anything you want to keep before closing.");
            if (temporaryChanges) losses.Add("Temporary controls and presets will be lost. Enable saving in Presets to keep them.");
            if (draftName) losses.Add("The preset you’re naming hasn’t been saved.");
            return await ConfirmAsync("Discard unsaved changes?", string.Join("\n\n", losses), "Discard");
        };
        var save = new Button { Content = "Save preset" };
        save.Style = StyleFor("AccentButtonStyle");
        void NamePreset()
        {
            GoTo(2);
            presetName.Focus(FocusState.Programmatic);
        }
        save.Click += (_, _) => NamePreset();
        temporary.Click += (_, _) => GoTo(2);
        ToolTipService.SetToolTip(save, "Name a design (Ctrl+S). Pad text is never saved.");
        ToolTipService.SetToolTip(mute, "Silence current and new strikes (Ctrl+M)");
        ToolTipService.SetToolTip(reduced, "Use a stationary indicator instead of animated effects");
        ToolTipService.SetToolTip(temporary, "Resolve the design storage issue in Presets");
        mute.Click += async (_, _) => await GuardAsync(DesignChangedAsync);
        reduced.Click += async (_, _) => await GuardAsync(DesignChangedAsync);
        retry.Click += async (_, _) => await GuardAsync(async () =>
        {
            if (saving) return;
            if (!ready) await ReloadAsync();
            else if (writing is { IsFaulted: true }) await DesignChangedAsync();
            else
            {
                audioFailed = false;
                RefreshPreview();
                Notify("Ready. Try a preview strike.");
            }
            RefreshActions();
        });
        var commands = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 10, Children = { temporary, retry, reduced, mute, save } };
        var studioPad = new Border();
        var writingPad = new Border();
        var editor = BuildPad();
        var studio = new Grid { ColumnSpacing = 16 };
        studio.ColumnDefinitions.Add(new());
        studio.ColumnDefinitions.Add(new() { Width = new(302) });
        studio.Children.Add(studioPad);
        var controls = BuildMixer();
        Grid.SetColumn(controls, 1);
        studio.Children.Add(controls);
        Task OpenPad(Border slot)
        {
            if (editor.Parent is Border previous) previous.Child = null;
            slot.Child = editor;
            return EnsureLoadedAsync();
        }
        AddPage("Studio", "\uE790", studio, () => OpenPad(studioPad), commands);
        AddPage("Writing pad", "\uE70F", writingPad, () => OpenPad(writingPad), commands);
        AddPage("Presets", "\uE8B7", BuildPresets(), RefreshPresetsAsync, commands);
        AddAccelerator(VirtualKey.L, VirtualKeyModifiers.Control, () =>
        {
            GoTo(1);
            pad.Focus(FocusState.Programmatic);
        });
        AddAccelerator(VirtualKey.S, VirtualKeyModifiers.Control, NamePreset);
        AddAccelerator(VirtualKey.M, VirtualKeyModifiers.Control, async () =>
        {
            if (!ready || saving) return;
            mute.IsChecked = mute.IsChecked != true;
            await GuardAsync(DesignChangedAsync);
        });
        audioCheck.Tick += async (_, _) =>
        {
            audioCheck.Stop();
            await GuardAsync(() => SendAudioAsync(new { op = "status" }));
        };
    }

    private void BuildShortcutHelp()
    {
        var button = IconButton("\uE765", "Keyboard shortcuts (F1)");
        button.Margin = new(6);
        button.Flyout = new Flyout { Content = new StackPanel { Spacing = 10, Children = {
            Heading("Shortcuts"), new TextBlock { Text = "Ctrl+1–3   Switch pages\nCtrl+L   Focus writing pad\nCtrl+M   Toggle mute\nCtrl+S   Name a preset, not the writing\nCtrl+B   Toggle navigation\nCtrl+Alt+J   Worksets and guide" } } } };
        Navigation.PaneFooter = button;
        AddAccelerator(VirtualKey.F1, VirtualKeyModifiers.None, () => button.Flyout.ShowAt(button));
    }

    private FrameworkElement BuildPad()
    {
        var area = new Grid { RowSpacing = 10, MinHeight = 342 };
        for (int i = 0; i < 5; i++)
            area.RowDefinitions.Add(new() { Height = i == 2 ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
        void Add(int row, FrameworkElement element)
        {
            Grid.SetRow(element, row);
            area.Children.Add(element);
        }
        clearPad.Click += async (_, _) => await GuardAsync(async () =>
        {
            if (!await ConfirmAsync("Clear the pad?", "Remove this writing and its undo history?", "Clear")) return;
            CancelStroke();
            pad.Text = "";
            pad.ClearUndoRedoHistory();
            strip.Reset();
        });
        void CancelStroke()
        {
            composing = false;
            nextStrike = null;
        }
        soundState.VerticalAlignment = VerticalAlignment.Center;
        ToolTipService.SetToolTip(pad, "Ctrl+L focuses the pad. Ctrl+M mutes. Ctrl+S saves a design only.");
        Add(0, Row(Heading("Pad"), soundState, clearPad));
        Add(1, strip.Surface);
        AutomationProperties.SetName(pad, "Writing pad, in memory only");
        ScrollViewer.SetVerticalScrollBarVisibility(pad, ScrollBarVisibility.Auto);
        pad.PreviewKeyDown += (_, e) =>
        {
            static bool Down(VirtualKey key) =>
                (InputKeyboardSource.GetKeyStateForCurrentThread(key) & CoreVirtualKeyStates.Down) != 0;
            nextStrike = composing || Down(VirtualKey.Control) || Down(VirtualKey.Menu) ||
                (Down(VirtualKey.Shift) && e.Key == VirtualKey.Delete) ? null : e.Key switch
            {
                VirtualKey.Space => "Space",
                VirtualKey.Enter => "Enter",
                VirtualKey.Back or VirtualKey.Delete => "Erase",
                VirtualKey.Insert => null,
                _ => "Tap"
            };
        };
        pad.PreviewKeyUp += (_, _) => nextStrike = null;
        pad.Paste += (_, _) => CancelStroke();
        pad.LostFocus += (_, _) => CancelStroke();
        pad.TextCompositionStarted += (_, _) => { composing = true; nextStrike = null; };
        pad.TextCompositionEnded += async (_, e) =>
        {
            bool committed = composing && e.Length > 0 && pad.FocusState != FocusState.Unfocused;
            CancelStroke();
            if (committed) await GuardAsync(() => StrikeAsync("Tap"));
        };
        pad.TextChanging += async (_, _) =>
        {
            string? stroke = nextStrike;
            nextStrike = null;
            if (stroke != null && pad.FocusState != FocusState.Unfocused)
                await GuardAsync(() => StrikeAsync(stroke));
        };
        void Count()
        {
            int length = pad.Text.Length;
            count.Text = length == pad.MaxLength ? "Character limit reached" : $"{length:N0} / {pad.MaxLength:N0}";
            clearPad.IsEnabled = length != 0;
        }
        pad.TextChanged += (_, _) => Count();
        Count();
        Add(2, pad);
        Add(3, Row(new FontIcon { Glyph = "\uE72E", FontSize = 14 }, Caption("Not saved. Copy before closing."), count));
        var buttons = new Grid { ColumnSpacing = 6 };
        foreach (var kind in new[] { "Tap", "Space", "Enter", "Erase" })
        {
            buttons.ColumnDefinitions.Add(new());
            var button = ActionButton(kind, () => StrikeAsync(kind), kind == "Tap");
            button.HorizontalAlignment = HorizontalAlignment.Stretch;
            button.Padding = new(4, 6, 4, 6);
            AutomationProperties.SetName(button, $"Preview {kind} without changing text");
            Grid.SetColumn(button, buttons.ColumnDefinitions.Count - 1);
            buttons.Children.Add(button);
        }
        Add(4, buttons);
        var view = new ScrollViewer { Content = Card(area) };
        view.SizeChanged += (_, e) => area.Height = Math.Max(area.MinHeight, e.NewSize.Height - 36);
        return view;
    }

    private FrameworkElement BuildMixer()
    {
        FrameworkElement Dial(string title, Slider slider, int min, int max, string suffix, int step = 1)
        {
            slider.Minimum = min;
            slider.Maximum = max;
            slider.StepFrequency = step;
            AutomationProperties.SetName(slider, title);
            var value = Caption("");
            void Readout() => value.Text = $"{slider.Value:0}{suffix}";
            Readout();
            slider.ValueChanged += async (_, _) => { Readout(); await GuardAsync(DesignChangedAsync); };
            return new StackPanel { Children = { Row(new TextBlock { Text = title }, new Border(), value), slider } };
        }
        foreach (var swatch in StrikeStrip.Palette)
        {
            color.Items.Add(new StackPanel
            {
                Orientation = Orientation.Horizontal, Spacing = 8,
                Children = { new Ellipse { Width = 14, Height = 14, Fill = new SolidColorBrush(swatch.Color) },
                    new TextBlock { Text = swatch.Name } }
            });
        }
        foreach (var combo in new[] { voice, effect, color })
            combo.SelectionChanged += async (_, _) => await GuardAsync(DesignChangedAsync);
        character.TextWrapping = TextWrapping.Wrap;
        var sound = new StackPanel
        {
            Spacing = 8,
            Children = { Heading("Sound"), voice, character,
                Dial("Master volume", volume, 0, 100, "%"), Dial("Space, Enter & erase", accents, 0, 100, "%"),
                Dial("Pitch", pitch, -8, 8, " st"), Dial("Release", release, 40, 180, "%") }
        };
        effectControls.Children.Add(color);
        effectControls.Children.Add(Dial("Intensity", strength, 10, 100, "%"));
        effectControls.Children.Add(Dial("Trail length", trail, 180, 1200, " ms", 10));
        if (systemReduced)
        {
            reduced.Content = "Reduced by Windows";
            reduced.IsEnabled = false;
        }
        var hint = Caption("Reduced motion replaces animations with a stationary input indicator.");
        hint.TextWrapping = TextWrapping.Wrap;
        var visuals = new StackPanel { Spacing = 8, Children = { Heading("Visuals"), effect, effectControls, hint } };
        mixControls.Children.Add(Card(sound));
        mixControls.Children.Add(Card(visuals));
        mixer.Content = mixControls;
        return new ScrollViewer { Content = mixer };
    }

    private FrameworkElement BuildPresets()
    {
        AutomationProperties.SetName(presetName, "New preset name");
        presetName.TextChanged += (_, _) => RefreshActions();
        presetName.KeyDown += async (_, e) =>
        {
            if (e.Key != VirtualKey.Enter || !savePreset.IsEnabled) return;
            e.Handled = true;
            await GuardAsync(() => PresetAsync("save", presetName.Text));
        };
        savePreset.Click += async (_, _) => await GuardAsync(() => PresetAsync("save", presetName.Text));
        enableSaving.Click += async (_, _) => await GuardAsync(() => PresetAsync("recover", ""));
        storage.ActionButton = enableSaving;
        var note = Caption("Save sound and visuals only. Presets never include pad text, mute or reduced motion.");
        note.TextWrapping = TextWrapping.Wrap;
        var folder = ActionButton("Open data folder", async () =>
        {
            var path = System.IO.Path.GetDirectoryName(designPath);
            if (path == null || !await Launcher.LaunchFolderAsync(await StorageFolder.GetFolderFromPathAsync(path)))
                Notify("Unable to open the design folder.", InfoBarSeverity.Warning);
        });
        var reload = ActionButton("Reload designs…", () => PresetAsync("reload", ""));
        var form = Card(new StackPanel
        {
            Spacing = 10, Children = { Heading("Keep the current design"), note, storage,
                Row(new FontIcon { Glyph = "\uE74E" }, presetName, savePreset),
                new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { folder, reload } } }
        });
        return new ScrollViewer { Content = new StackPanel { Spacing = 16, Children = { form, presets } } };
    }

    private void RefreshActions()
    {
        var failed = writing is { IsFaulted: true };
        retry.Visibility = ShowIf(!ready || failed || audioFailed);
        retry.Content = !ready ? "Reload" : failed ? "Retry save" : "Retry sound";
        ToolTipService.SetToolTip(retry, failed ? "Retry saving your controls, or reload designs from Presets." :
            "Check the default Windows sound output. Retry on the next tap.");
        savePreset.IsEnabled = ready && !saving && !failed && !string.IsNullOrWhiteSpace(presetName.Text);
        mute.IsEnabled = mixer.IsEnabled = ready && !saving;
        reduced.IsEnabled = ready && !saving && !systemReduced;
        presetName.IsEnabled = !saving;
    }

    private async Task PresetAsync(string op, string name, JsonElement? expected = null)
    {
        if (saving || (!ready && op != "reload")) return;
        if (op == "replace" && !await ConfirmAsync("Replace preset?", $"Use the current design for “{name}”?", "Replace")) return;
        if (op == "delete" && !await ConfirmAsync("Delete preset?", $"Remove “{name}”? Your mix will not change.", "Delete")) return;
        if (op == "recover" && !await ConfirmAsync("Back up the design file?",
            $"Keep the unreadable file as a backup in the same folder, then save this session’s controls and presets to:\n{designPath}\n\nNo writing will be saved.",
            "Back up and save")) return;
        if (op == "reload" && !await ConfirmAsync("Reload saved designs?",
            "Discard any temporary or unsaved controls and presets? Your writing is unaffected.", "Reload")) return;
        saving = true;
        RefreshActions();
        try
        {
            if (writing != null && !(op == "reload" && writing.IsFaulted)) await writing;
            var response = await CallAsync(new { op, name, expected, confirmed = op is "replace" or "delete" or "recover" or "reload" });
            writing = null;
            SetDesign(response);
            if (op == "save") presetName.Text = "";
            if (op == "apply") GoTo(0);
            else if (op == "recover") Notify($"Saving enabled. Original file backed up to {response.GetProperty("backup")}.", InfoBarSeverity.Success);
            else if (op == "reload") Notify(storage.IsOpen ? "Temporary designs only. Check design.json." : "Designs reloaded.");
            else if (storage.IsOpen) Notify("Temporary changes only. Enable saving to keep these changes.", InfoBarSeverity.Warning);
            else Notify(op == "delete" ? "Preset deleted." : "Design saved.", InfoBarSeverity.Success);
        }
        finally { saving = false; RefreshActions(); }
    }

    private async Task RefreshPresetsAsync()
    {
        if (saving) return;
        if (writing is { IsFaulted: true })
        {
            RefreshActions();
            Notify("Controls not saved. Choose Retry save, or reload designs to discard uncommitted controls.", InfoBarSeverity.Warning);
            return;
        }
        await ReloadAsync();
        if (storage.IsOpen) Notify("This session’s designs are not saved automatically.", InfoBarSeverity.Warning);
    }

    private Task EnsureLoadedAsync() => ready ? Task.CompletedTask : ReloadAsync();

    private Task ReloadAsync()
    {
        if (loading is { IsCompleted: false }) return loading;
        return loading = LoadAsync();
    }

    private async Task LoadAsync()
    {
        if (writing is { IsCompleted: false }) await writing;
        try
        {
            SetDesign(await CallAsync(new { op = "load" }));
            writing = null;
        }
        finally { RefreshActions(); }
    }

    private void SetDesign(JsonElement response)
    {
        updating = true;
        try
        {
            if (voices.Count == 0)
            {
                foreach (var item in response.GetProperty("profiles").EnumerateArray())
                {
                    var name = item.GetProperty("name").GetString() ?? "";
                    voices[name] = item.GetProperty("character").GetString() ?? "";
                    voice.Items.Add(name);
                }
                foreach (var item in response.GetProperty("effects").EnumerateArray())
                    effect.Items.Add(item.GetString() ?? "");
            }
            var settings = response.GetProperty("settings");
            var design = settings.GetProperty("design");
            designPath = response.GetProperty("path").GetString();
            temporaryChanges = response.GetProperty("temporary_changes").GetBoolean();
            storage.Message = response.GetProperty("problem").GetString() ?? "";
            storage.IsOpen = storage.Message.Length != 0;
            temporary.Visibility = ShowIf(storage.IsOpen);
            savePreset.Content = storage.IsOpen ? "Keep for session" : "Save design";
            enableSaving.IsEnabled = response.GetProperty("can_recover").GetBoolean();
            mute.IsChecked = settings.GetProperty("muted").GetBoolean();
            savedReduced = settings.GetProperty("reduced").GetBoolean();
            reduced.IsChecked = savedReduced || systemReduced;
            voice.SelectedItem = design.GetProperty("profile").GetString();
            effect.SelectedItem = design.GetProperty("effect").GetString();
            color.SelectedIndex = design.GetProperty("color").GetInt32();
            volume.Value = design.GetProperty("volume").GetInt32();
            accents.Value = design.GetProperty("accents").GetInt32();
            pitch.Value = design.GetProperty("pitch").GetInt32();
            release.Value = design.GetProperty("release").GetInt32();
            strength.Value = design.GetProperty("strength").GetInt32();
            trail.Value = design.GetProperty("trail").GetInt32();
            RefreshPreview();
            presets.Children.Clear();
            foreach (var preset in settings.GetProperty("presets").EnumerateArray())
            {
                var name = preset.GetProperty("name").GetString() ?? "";
                var d = preset.GetProperty("design");
                var summary = Caption($"{d.GetProperty("profile")}  ·  {d.GetProperty("volume")}%  ·  {d.GetProperty("pitch")} st  ·  {d.GetProperty("effect")}");
                var label = new StackPanel { Spacing = 4, Children = { Label(name), summary } };
                if (JsonElement.DeepEquals(d, design)) label.Children.Add(Caption("Current design"));
                ToolTipService.SetToolTip(label, $"{name}\n{d.GetProperty("accents")}% accents, {d.GetProperty("release")}% release, {d.GetProperty("strength")}% intensity, {d.GetProperty("trail")} ms trail");
                var actions = new StackPanel
                {
                    Orientation = Orientation.Horizontal, Spacing = 6,
                    Children = { ActionButton("Apply", () => PresetAsync("apply", name, d), true),
                        ActionButton("Replace…", () => PresetAsync("replace", name, d)),
                        ActionButton("Delete…", () => PresetAsync("delete", name, d)) }
                };
                presets.Children.Add(Card(Row(new FontIcon { Glyph = "\uE8D6" }, label, actions)));
            }
            if (presets.Children.Count == 0)
                presets.Children.Add(Caption("No presets yet. Tune the Studio controls, then give your mix a name."));
            ready = true;
            RefreshActions();
        }
        finally { updating = false; }
    }

    private void RefreshPreview()
    {
        string name = voice.SelectedItem as string ?? "";
        character.Text = voices.GetValueOrDefault(name, "");
        soundState.Text = audioFailed ? "Output unavailable" :
            mute.IsChecked == true ? $"{name}  ·  Muted" : $"{name}  ·  {volume.Value:0}%";
        var mode = effect.SelectedItem as string ?? "Off";
        effectControls.Visibility = ShowIf(mode != "Off");
        strip.Configure(mode, color.SelectedIndex, strength.Value / 100, trail.Value, reduced.IsChecked == true);
    }

    private Task DesignChangedAsync()
    {
        if (!ready || updating || saving) return Task.CompletedTask;
        RefreshPreview();
        mixDirty = true;
        if (writing is { IsCompleted: false }) return writing;
        return writing = WriteMixAsync();
    }

    private async Task WriteMixAsync()
    {
        while (mixDirty)
        {
            mixDirty = false;
            var design = new
            {
                profile = voice.SelectedItem as string, effect = effect.SelectedItem as string, color = color.SelectedIndex,
                volume = (int)volume.Value, accents = (int)accents.Value, pitch = (int)pitch.Value,
                release = (int)release.Value, strength = (int)strength.Value, trail = (int)trail.Value
            };
            try
            {
                var response = await CallAsync(new { op = "mix", design, muted = mute.IsChecked == true,
                    reduced = systemReduced ? savedReduced : reduced.IsChecked == true });
                temporaryChanges = response.GetProperty("temporary_changes").GetBoolean();
            }
            catch (PreviewException)
            {
                retry.Content = "Retry save";
                retry.Visibility = Visibility.Visible;
                savePreset.IsEnabled = false;
                throw;
            }
            retry.Visibility = ShowIf(audioFailed);
        }
    }

    private async Task StrikeAsync(string stroke)
    {
        if (!ready) return;
        strip.Tap();
        if (audioFailed || mute.IsChecked == true || volume.Value == 0 || saving || writing is { IsFaulted: true }) return;
        if (writing != null) await writing;
        if (mute.IsChecked == true || volume.Value == 0 || saving) return;
        await SendAudioAsync(new { op = "hit", stroke });
        audioCheck.Stop();
        if (!audioFailed) audioCheck.Start();
    }

    private async Task SendAudioAsync(object request)
    {
        try { await CallAsync(request); }
        catch (PreviewException)
        {
            audioFailed = true;
            RefreshActions();
            soundState.Text = "Output unavailable";
            throw;
        }
    }

    partial void OnPreviewClosed()
    {
        audioCheck.Stop();
        strip.Reset();
    }
}
