using Microsoft.UI.Xaml;

namespace StandIn;

// The line that starts "told:" says what happened to the window, for its
// test to read: which field took the keyboard, and that the button was
// pressed.
public sealed partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();
    }

    // The first field asks for the keyboard as the window comes up, as the
    // first field of an app does.
    private void Shown(object sender, RoutedEventArgs e)
    {
        First.Focus(FocusState.Programmatic);
    }

    private void Focused(object sender, RoutedEventArgs e)
    {
        Told.Text += " keyboard in " + ((FrameworkElement)sender).Name;
    }

    private void Pressed(object sender, RoutedEventArgs e)
    {
        Told.Text += " go";
    }
}
