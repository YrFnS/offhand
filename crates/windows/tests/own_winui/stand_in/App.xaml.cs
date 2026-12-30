using System;
using System.IO;
using Microsoft.UI.Xaml;

namespace StandIn;

public partial class App : Application
{
    private Window? _window;

    public App()
    {
        InitializeComponent();
        // What ended the stand-in, in a file beside it that its test prints.
        UnhandledException += (_, failed) => File.WriteAllText(
            Path.Combine(AppContext.BaseDirectory, "failed.txt"),
            failed.Exception.ToString());
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        _window = new MainWindow();
        _window.Activate();
    }
}
