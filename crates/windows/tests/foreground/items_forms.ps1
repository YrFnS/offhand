# A Windows Forms window with a tab control, a tree, a list box, a list view
# and a drop-down list, for the measurement of items. The label, whose AutomationId is lbl,
# says what the window saw happen. The window stays until its process is
# stopped.
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
# As an app of Windows Forms does when it starts. Without it UI Automation
# found no item in the tree under Windows PowerShell, on GitHub's runner:
# the controls are then the older common controls. That this is the cause
# is likely and was not shown.
[System.Windows.Forms.Application]::EnableVisualStyles()

$form = New-Object System.Windows.Forms.Form
$form.Text = 'offhand measurement (items, Windows Forms)'
$form.ClientSize = New-Object System.Drawing.Size(284, 430)

function New-Control($type, $name, $top, $height) {
    $control = New-Object ('System.Windows.Forms.' + $type)
    $control.Name = $name
    $control.SetBounds(12, $top, 260, $height)
    $form.Controls.Add($control)
    $control
}

$label = New-Control Label lbl 12 24
$tabs = New-Control TabControl tabs 40 60
$tree = New-Control TreeView tree 106 100
$list = New-Control ListBox list 212 100
$tabs.TabPages.Add('North')
$tabs.TabPages.Add('South')
[void]$tree.Nodes.Add('Fruit').Nodes.Add('Apple')
[void]$tree.Nodes.Add('Grain').Nodes.Add('Rice')
'Red', 'Green', 'Blue' | ForEach-Object { [void]$list.Items.Add($_) }
$list.SelectedIndex = 2
$view = New-Control ListView view 318 70
$view.View = 'List'
$view.MultiSelect = $false
'Oak', 'Elm', 'Ash' | ForEach-Object { [void]$view.Items.Add($_) }
$view.Items[2].Selected = $true
$combo = New-Control ComboBox combo 394 24
$combo.DropDownStyle = 'DropDownList'
'Pine', 'Fir', 'Yew' | ForEach-Object { [void]$combo.Items.Add($_) }
$combo.SelectedIndex = 2

$script:seen = 0
$label.Text = '0 seen, last: nothing'
function Note($what) {
    $script:seen++
    $label.Text = [string]$script:seen + ' seen, last: ' + $what
}
$tabs.Add_SelectedIndexChanged({ Note 'tab chosen' })
$tree.Add_AfterSelect({ Note 'tree item chosen' })
$tree.Add_AfterExpand({ Note 'tree item opened' })
$tree.Add_AfterCollapse({ Note 'tree item closed' })
$list.Add_SelectedIndexChanged({ Note 'list item chosen' })
$list.Add_DoubleClick({ Note 'list double-clicked' })
$view.Add_SelectedIndexChanged({ Note 'view item chosen' })
$view.Add_ItemActivate({ Note 'view item opened' })
$combo.Add_SelectedIndexChanged({ Note 'drop-down option chosen' })
$combo.Add_DropDown({ Note 'drop-down opened' })
$combo.Add_DropDownClosed({ Note 'drop-down closed' })
foreach ($control in $tabs, $tree, $list, $view, $combo) {
    $control.Add_MouseDown({ Note ('mouse button down on ' + $this.Name) })
}

[System.Windows.Forms.Application]::Run($form)
