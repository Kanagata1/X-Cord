using System.Windows.Media.Animation;
using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Microsoft.Win32;

internal static class Setup
{
    [STAThread]
    private static int Main(string[] args)
    {
        try
        {
            bool relocated = args.Length >= 2 && args[0] == "--relocated";
            if (BuildInfo.Remove && !relocated)
            {
                string original = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
                string temp = Path.Combine(Path.GetTempPath(), "X-Cord-Remove-" + Guid.NewGuid().ToString("N"));
                Directory.CreateDirectory(temp);
                string copy = Path.Combine(temp, "remove.exe");
                File.Copy(Assembly.GetExecutingAssembly().Location, copy);
                Process.Start(new ProcessStartInfo(copy, "--relocated " + Quote(original)) { UseShellExecute = false });
                return 0;
            }

            string installed, version;
            bool desktop;
            ReadInstallation(out installed, out version, out desktop);
            string directory = relocated ? args[1] : installed;
            if (String.IsNullOrEmpty(directory))
                directory = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), @"Programs\X-Cord");

            string command = Environment.CommandLine;
            Match target = Regex.Match(command, @"(?:^|\s)/D=(.*)$", RegexOptions.IgnoreCase);
            if (target.Success && String.IsNullOrEmpty(installed) && !BuildInfo.Remove) directory = target.Groups[1].Value.Trim().Trim('"');
            bool silent = Array.Exists(args, delegate(string a) { return String.Equals(a, "/S", StringComparison.OrdinalIgnoreCase); });
            if (silent)
                return BuildInfo.Remove ? RemoveFiles(directory) : InstallFiles(directory, false);

            Application app = new Application();
            using (Stream xaml = Resource("Xcord.Installer.xaml"))
            {
                Window window = (Window)XamlReader.Load(xaml);
                InstallerWindow ui = new InstallerWindow(window, directory, installed, version, desktop);
                Match preview = Regex.Match(command, @"(?:^|\s)--render-preview=(.+)$");
                if (preview.Success)
                {
                    if (Array.IndexOf(args, "--intro") >= 0) {
                        ((Border)window.FindName("Card")).Visibility = Visibility.Hidden;
                        ((Grid)window.FindName("Intro")).Visibility = Visibility.Visible;
                    }
                    string output = preview.Groups[1].Value.Trim().Trim('"');
                    FrameworkElement content = (FrameworkElement)window.Content;
                    content.Measure(new Size(672, 790));
                    content.Arrange(new Rect(0, 0, 672, 790));
                    content.UpdateLayout();
                    RenderTargetBitmap bitmap = new RenderTargetBitmap(672, 790, 96, 96, PixelFormats.Pbgra32);
                    bitmap.Render(content);
                    PngBitmapEncoder encoder = new PngBitmapEncoder();
                    encoder.Frames.Add(BitmapFrame.Create(bitmap));
                    using (FileStream file = File.Create(output)) encoder.Save(file);
                    return 0;
                }
                ui.AnimateOpening();
                app.Run(window);
            }
            return 0;
        }
        catch (Exception ex)
        {
            if (!Array.Exists(args, delegate(string a) { return a == "/S"; }))
                MessageBox.Show(ex.Message, "X-Cord", MessageBoxButton.OK, MessageBoxImage.Error);
            return 1;
        }
    }

    internal static Stream Resource(string name)
    {
        Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(name);
        if (stream == null) throw new InvalidOperationException("Не найден ресурс установщика: " + name);
        return stream;
    }

    internal static string Quote(string value) { return "\"" + value.Replace("\"", "") + "\""; }

    internal static void ReadInstallation(out string directory, out string version, out bool desktop)
    {
        directory = ""; version = ""; desktop = false;
        using (RegistryKey root = RegistryKey.OpenBaseKey(RegistryHive.CurrentUser, RegistryView.Registry32))
        using (RegistryKey key = root.OpenSubKey(BuildInfo.RegistryPath))
        {
            if (key == null) return;
            directory = Convert.ToString(key.GetValue("InstallLocation", ""));
            version = Convert.ToString(key.GetValue("DisplayVersion", ""));
            desktop = Convert.ToInt32(key.GetValue("DesktopShortcut", 0)) == 1;
            if (!File.Exists(Path.Combine(directory, "x-cord.exe"))) { directory = ""; version = ""; desktop = false; }
        }
    }

    internal static bool AppRunning()
    {
        Process[] processes = Process.GetProcessesByName("x-cord");
        try { return processes.Length != 0; }
        finally { foreach (Process process in processes) process.Dispose(); }
    }

    internal static int InstallFiles(string directory, bool desktop)
    {
        if (BuildInfo.Remove) return 1;
        string temp = Path.Combine(Path.GetTempPath(), "X-Cord-Setup-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(temp);
        try
        {
            string backend = Path.Combine(temp, "setup.exe");
            using (Stream input = Resource("Xcord.Backend.exe"))
            using (FileStream output = File.Create(backend)) input.CopyTo(output);
            return Run(backend, "/S " + (desktop ? "/DESKTOP=1 " : "") + "/D=" + directory);
        }
        finally { try { Directory.Delete(temp, true); } catch { } }
    }

    internal static int RemoveFiles(string directory)
    {
        string backend = Path.Combine(directory, "uninstall.exe");
        if (!File.Exists(backend)) throw new IOException("Не найден модуль удаления X-Cord.");
        int code = Run(backend, "/S _?=" + directory);
        if (code == 0)
        {
            try { File.Delete(backend); } catch { }
            try { Directory.Delete(directory, false); } catch { }
        }
        return code;
    }

    private static int Run(string file, string arguments)
    {
        using (Process process = Process.Start(new ProcessStartInfo(file, arguments) {
            UseShellExecute = false, CreateNoWindow = true, WindowStyle = ProcessWindowStyle.Hidden
        }))
        {
            process.WaitForExit();
            return process.ExitCode;
        }
    }
}

internal sealed class InstallerWindow
{
    private readonly Window window;
    private readonly string installed;
    private bool busy;
    private int stage;
    private readonly TextBox folder;
    private readonly ToggleButton desktop;
    private readonly Button primary;
    private readonly Button cancel;
    private readonly TextBlock error;
    private readonly StackPanel settings;
    private readonly StackPanel installing;
    private readonly StackPanel complete;
    private readonly CheckBox launch;

    internal InstallerWindow(Window window, string directory, string installed, string version, bool desktopEnabled)
    {
        this.window = window;
        Border card = Get<Border>("Card");
        RadialGradientBrush glint = Get<RadialGradientBrush>("Glint");
        if (!glint.IsFrozen)
        {
            card.MouseMove += delegate(object sender, MouseEventArgs e) {
                Point p = e.GetPosition(card);
                glint.Center = glint.GradientOrigin = new Point(p.X / card.ActualWidth, p.Y / card.ActualHeight);
            };
        }
        this.installed = installed;
        folder = Get<TextBox>("FolderPath");
        desktop = Get<ToggleButton>("DesktopShortcut");
        primary = Get<Button>("Primary");
        cancel = Get<Button>("Cancel");
        error = Get<TextBlock>("ErrorText");
        settings = Get<StackPanel>("Settings");
        installing = Get<StackPanel>("Installing");
        complete = Get<StackPanel>("Complete");
        launch = Get<CheckBox>("LaunchApp");
        folder.Text = directory;
        desktop.IsChecked = desktopEnabled;
        Get<TextBlock>("Subtitle").Text = (BuildInfo.Remove ? "Удаление" : "Установка") + " · Версия " + BuildInfo.Version;
        using (Stream icon = Setup.Resource("Xcord.Icon.png"))
        {
            BitmapImage image = new BitmapImage();
            image.BeginInit(); image.CacheOption = BitmapCacheOption.OnLoad; image.StreamSource = icon; image.EndInit();
            image.Freeze();
            Get<Image>("Logo").Source = image;
            window.Icon = image;
        }
        if (BuildInfo.Remove)
        {
            Get<TextBlock>("Heading").Text = "Удалить X-Cord?";
            Get<TextBlock>("Description").Text = "Приложение и его ярлыки будут удалены с этого компьютера.";
            Get<TextBlock>("StepText1").Text = "1  Подтверждение";
            Get<TextBlock>("StepText2").Text = "2  Удаление";
            primary.Content = "Удалить";
            Get<TextBlock>("FolderLabel").Visibility = Visibility.Collapsed;
            Get<Border>("FolderBox").Visibility = Visibility.Collapsed;
            Get<TextBlock>("DiskSpace").Visibility = Visibility.Collapsed;
            Get<Grid>("ShortcutRow").Visibility = Visibility.Collapsed;
        }
        else
        {
            Get<TextBlock>("Heading").Text = String.IsNullOrEmpty(installed)
                ? "Установить X-Cord" : "Обновить X-Cord до версии " + BuildInfo.Version;
            Get<TextBlock>("Description").Text = String.IsNullOrEmpty(installed)
                ? "Выберите папку установки и настройте ярлык приложения."
                : "Установленная версия " + version + ". Обновим приложение в этой папке и сохраним настройки.";
            primary.Content = String.IsNullOrEmpty(installed) ? "Установить" : "Обновить";
        }
        UpdateSpace();
        if (String.IsNullOrEmpty(installed)) Get<Button>("Browse").Click += Browse;
        else Get<Button>("Browse").Visibility = Visibility.Collapsed;
        primary.Click += Execute;
        cancel.Click += delegate { window.Close(); };
        Get<Button>("CloseWindow").Click += delegate { window.Close(); };
        Get<Button>("Minimize").Click += delegate { window.WindowState = WindowState.Minimized; };
        Get<Border>("TitleBar").MouseLeftButtonDown += delegate(object sender, MouseButtonEventArgs e)
        {
            if (e.ButtonState == MouseButtonState.Pressed) window.DragMove();
        };
        window.Closing += delegate(object sender, System.ComponentModel.CancelEventArgs e) { if (busy) e.Cancel = true; };
        double scale = Math.Min(1, Math.Min((SystemParameters.WorkArea.Height - 12) / 790,
                                            (SystemParameters.WorkArea.Width - 12) / 672));
        if (scale < 1 && scale > 0)
        {
            ((FrameworkElement)window.Content).LayoutTransform = new ScaleTransform(scale, scale);
            window.Width = 672 * scale; window.Height = 790 * scale;
        }
    }

    private T Get<T>(string name) where T : class { return (T)window.FindName(name); }

    private void Browse(object sender, RoutedEventArgs e)
    {
        string selected;
        try { selected = FolderPicker.Pick(new WindowInteropHelper(window).Handle, folder.Text); }
        catch (Exception ex) { ShowError(ex.Message); return; }
        if (!String.IsNullOrEmpty(selected))
        {
            folder.Text = String.Equals(Path.GetFileName(selected.TrimEnd('\\')), "X-Cord", StringComparison.OrdinalIgnoreCase)
                ? selected : Path.Combine(selected, "X-Cord");
            error.Visibility = Visibility.Collapsed;
            primary.Content = String.IsNullOrEmpty(installed) ? "Установить" : "Обновить";
            UpdateSpace();
        }
    }

    private void UpdateSpace()
    {
        TextBlock label = Get<TextBlock>("DiskSpace");
        if (BuildInfo.Remove) { label.Text = ""; return; }
        try
        {
            DriveInfo drive = new DriveInfo(Path.GetPathRoot(folder.Text));
            label.Text = "Требуется около " + Math.Ceiling(BuildInfo.PayloadBytes / 1048576.0)
                + " МБ · Свободно " + (drive.AvailableFreeSpace / 1073741824.0).ToString("0.0") + " ГБ";
        }
        catch { label.Text = "Не удалось определить свободное место."; }
    }

    private void ShowError(string message) { error.Text = message; error.Visibility = Visibility.Visible; }

    private string ValidateDirectory()
    {
        string path = Path.GetFullPath(folder.Text).TrimEnd(Path.DirectorySeparatorChar);
        string root = Path.GetPathRoot(path);
        if (path.StartsWith(@"\\") || String.IsNullOrEmpty(root) || path.Length <= root.Length)
            throw new IOException("Выберите отдельную папку на локальном диске.");
        if (path.IndexOf('"') >= 0 || path.IndexOfAny(Path.GetInvalidPathChars()) >= 0)
            throw new IOException("Путь к папке недопустим.");
        bool same = !String.IsNullOrEmpty(installed) &&
            String.Equals(path, installed.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase);
        if (!same && Directory.Exists(path) && Directory.GetFileSystemEntries(path).Length != 0)
            throw new IOException("Выберите пустую папку для установки.");
        if (new DriveInfo(root).AvailableFreeSpace < BuildInfo.PayloadBytes)
            throw new IOException("На диске недостаточно свободного места.");
        return path;
    }

    private void SetStage(int next)
    {
        stage = next;
        Brush active = new SolidColorBrush(Color.FromRgb(156, 139, 255));
        Brush inactive = new SolidColorBrush(Color.FromRgb(57, 56, 69));
        Brush text = new SolidColorBrush(Color.FromRgb(241, 240, 250));
        Brush muted = new SolidColorBrush(Color.FromRgb(165, 164, 183));
        for (int i = 1; i <= 3; i++)
        {
            Get<Border>("StepBar" + i).Background = i <= next ? active : inactive;
            Get<TextBlock>("StepText" + i).Foreground = i <= next ? text : muted;
        }
        settings.Visibility = next == 1 ? Visibility.Visible : Visibility.Collapsed;
        installing.Visibility = next == 2 ? Visibility.Visible : Visibility.Collapsed;
        complete.Visibility = next == 3 ? Visibility.Visible : Visibility.Collapsed;
        cancel.Visibility = next == 3 ? Visibility.Collapsed : Visibility.Visible;
        primary.Content = next == 3 ? "Готово" : next == 2 ? "Подождите…" :
            BuildInfo.Remove ? "Удалить" : String.IsNullOrEmpty(installed) ? "Установить" : "Обновить";
        primary.IsEnabled = next != 2;
        cancel.IsEnabled = next != 2;
    }

    private static DoubleAnimation Tween(double from, double to, int ms, int delay)
    {
        return new DoubleAnimation(from, to, TimeSpan.FromMilliseconds(ms)) {
            BeginTime = TimeSpan.FromMilliseconds(delay),
            EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut }
        };
    }

    private static void Zoom(FrameworkElement element, double start, int delay)
    {
        ScaleTransform scale = (ScaleTransform)element.RenderTransform;
        scale.BeginAnimation(ScaleTransform.ScaleXProperty, Tween(start, 1, 450, delay));
        scale.BeginAnimation(ScaleTransform.ScaleYProperty, Tween(start, 1, 450, delay));
    }

    public void AnimateOpening()
    {

        Border card = Get<Border>("Card");
        Grid intro = Get<Grid>("Intro");
        card.Opacity = 0;
        card.IsHitTestVisible = false;
        intro.Visibility = Visibility.Visible;
        intro.Opacity = 0;
        window.ContentRendered += delegate {
            DoubleAnimation drift = Tween(-48, 48, 4900, 0);
            drift.EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut };
            drift.AutoReverse = true;
            drift.RepeatBehavior = RepeatBehavior.Forever;
            Get<Canvas>("Flow").RenderTransform.BeginAnimation(TranslateTransform.XProperty, drift);
            Zoom(intro, .72, 0);
            intro.BeginAnimation(UIElement.OpacityProperty, Tween(0, 1, 240, 0));
            Get<TranslateTransform>("Sweep").BeginAnimation(TranslateTransform.XProperty, Tween(-1, 1, 820, 220));
            DoubleAnimation fade = Tween(1, 0, 230, 930);
            fade.Completed += delegate {
                intro.Visibility = Visibility.Collapsed;
                card.IsHitTestVisible = true;
            };
            intro.BeginAnimation(UIElement.OpacityProperty, fade, HandoffBehavior.Compose);
            Zoom(card, .88, 960);
            card.BeginAnimation(UIElement.OpacityProperty, Tween(0, 1, 340, 960));
        };
    }
    private async void Execute(object sender, RoutedEventArgs e)
    {
        if (busy) return;
        if (stage == 3)
        {
            if (!BuildInfo.Remove && launch.IsChecked == true)
            {
                try { Process.Start(Path.Combine(folder.Text, "x-cord.exe")); } catch { }
            }
            window.Close();
            return;
        }
        string directory;
        try
        {
            if (Setup.AppRunning()) throw new IOException("Закройте X-Cord перед продолжением.");
            directory = BuildInfo.Remove ? folder.Text : ValidateDirectory();
            folder.Text = directory;
        }
        catch (Exception ex) { ShowError(ex.Message); return; }
        bool addDesktop = desktop.IsChecked == true;
        busy = true;
        Get<TextBlock>("ProgressTitle").Text = BuildInfo.Remove ? "Удаляем X-Cord" : "Устанавливаем X-Cord";
        Get<TextBlock>("ProgressText").Text = "Пожалуйста, не закрывайте установщик.";
        Get<ProgressBar>("Progress").IsIndeterminate = true;
        SetStage(2);
        try
        {
            int result = await Task.Run(delegate {
                return BuildInfo.Remove ? Setup.RemoveFiles(directory) : Setup.InstallFiles(directory, addDesktop);
            });
            if (result != 0) throw new IOException("Операция завершилась с кодом " + result + ". Убедитесь, что X-Cord закрыт.");
            Get<TextBlock>("CompleteTitle").Text = BuildInfo.Remove ? "X-Cord удалён" : "Всё готово";
            Get<TextBlock>("CompleteText").Text = BuildInfo.Remove ? "Удаление завершено." : "X-Cord установлен. Можно запускать приложение.";
            launch.Visibility = BuildInfo.Remove ? Visibility.Collapsed : Visibility.Visible;
            SetStage(3);
        }
        catch (Exception ex) { SetStage(1); ShowError(ex.Message); }
        finally { busy = false; }
    }
}
