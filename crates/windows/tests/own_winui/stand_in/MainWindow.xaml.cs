using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;

namespace StandIn;

// The line that starts "told:" says how the window is now, for its test to
// read: which of its three controls has the keyboard, by the last of them
// that got or lost it, whether the window is the active one, how often the
// button was pressed, and the last key that came down in it.
public sealed partial class MainWindow : Window
{
    private string _keyboard = "nothing";
    private string _window = "never activated";
    private string _key = "none";
    private int _pressed;

    public MainWindow()
    {
        InitializeComponent();
        Activated += (_, to) =>
        {
            _window = to.WindowActivationState.ToString();
            Tell();
        };
        Tell();
    }

    private void Tell()
    {
        Told.Text = $"told: keyboard in {_keyboard}, window {_window}, pressed {_pressed}, last key {_key}";
    }

    // The first field asks for the keyboard as the window comes up, as the
    // first field of an app does.
    private void Shown(object sender, RoutedEventArgs e)
    {
        First.Focus(FocusState.Programmatic);
    }

    private void Focused(object sender, RoutedEventArgs e)
    {
        _keyboard = ((FrameworkElement)sender).Name;
        Tell();
    }

    private void Unfocused(object sender, RoutedEventArgs e)
    {
        if (_keyboard == ((FrameworkElement)sender).Name)
        {
            _keyboard = "nothing";
        }
        Tell();
    }

    private void Keyed(object sender, KeyRoutedEventArgs e)
    {
        _key = e.Key.ToString();
        Tell();
    }

    private void Pressed(object sender, RoutedEventArgs e)
    {
        _pressed++;
        Tell();
    }
}
