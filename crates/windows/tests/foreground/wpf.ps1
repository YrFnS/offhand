# A WPF window for the foreground measurement. Each control's x:Name is its
# AutomationId. The window stays until its process is stopped.
Add-Type -AssemblyName PresentationFramework

[xml]$markup = @'
<Window xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'
        xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
        Title='offhand measurement (WPF)' Width='300' Height='380'>
  <StackPanel Margin='12'>
    <TextBlock x:Name='lbl' Text='clicks 0' Margin='0,0,0,6'/>
    <Button x:Name='btn' Content='Press' Margin='0,0,0,6'/>
    <CheckBox x:Name='chk' Content='Check' Margin='0,0,0,6'/>
    <RadioButton x:Name='r1' Content='One' IsChecked='True'/>
    <RadioButton x:Name='r2' Content='Two' Margin='0,0,0,6'/>
    <TextBox x:Name='txt' Margin='0,0,0,6'/>
    <ListBox x:Name='lst' Height='130'/>
  </StackPanel>
</Window>
'@

$window = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $markup))
$label = $window.FindName('lbl')
$list = $window.FindName('lst')
1..100 | ForEach-Object { [void]$list.Items.Add('item ' + $_) }

$script:clicks = 0
$window.FindName('btn').Add_Click({ $script:clicks++; $label.Text = 'clicks ' + $script:clicks })

[void]$window.ShowDialog()
