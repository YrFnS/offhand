# A WPF window with a tab control, a tree and a list, for the measurement of
# items. The text whose AutomationId is lbl says what the window saw happen.
# The window stays until its process is stopped.
Add-Type -AssemblyName PresentationFramework

[xml]$markup = @'
<Window xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'
        xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
        Title='offhand measurement (items, WPF)' Width='300' Height='380'>
  <StackPanel Margin='12'>
    <TextBlock x:Name='lbl' Text='0 seen, last: nothing' Margin='0,0,0,6'/>
    <TabControl x:Name='tabs' Height='60' Margin='0,0,0,6'>
      <TabItem Header='North'/>
      <TabItem Header='South'/>
    </TabControl>
    <TreeView x:Name='tree' Height='100' Margin='0,0,0,6'>
      <TreeViewItem Header='Fruit'><TreeViewItem Header='Apple'/></TreeViewItem>
      <TreeViewItem Header='Grain'><TreeViewItem Header='Rice'/></TreeViewItem>
    </TreeView>
    <ListBox x:Name='list' Height='80'>
      <ListBoxItem Content='Red'/>
      <ListBoxItem Content='Green'/>
      <ListBoxItem Content='Blue' IsSelected='True'/>
    </ListBox>
  </StackPanel>
</Window>
'@

$window = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $markup))
$label = $window.FindName('lbl')
$tree = $window.FindName('tree')

$script:seen = 0
function Note($what) {
    $script:seen++
    $label.Text = [string]$script:seen + ' seen, last: ' + $what
}
$window.FindName('tabs').Add_SelectionChanged({ Note 'tab chosen' })
$tree.Add_SelectedItemChanged({ Note 'tree item chosen' })
$opened = [Windows.RoutedEventHandler]{ Note 'tree item opened' }
$closed = [Windows.RoutedEventHandler]{ Note 'tree item closed' }
$tree.AddHandler([Windows.Controls.TreeViewItem]::ExpandedEvent, $opened)
$tree.AddHandler([Windows.Controls.TreeViewItem]::CollapsedEvent, $closed)
$window.FindName('list').Add_SelectionChanged({ Note 'list item chosen' })
$window.Add_PreviewMouseDown({ Note 'mouse button down' })

[void]$window.ShowDialog()
