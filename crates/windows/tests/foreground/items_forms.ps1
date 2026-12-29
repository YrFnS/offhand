# A Windows Forms window with a tab control, a tree and a list, for the
# measurement of items. The label, whose AutomationId is lbl, says what the
# window saw happen. The window stays until its process is stopped.
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

$form = New-Object System.Windows.Forms.Form
$form.Text = 'offhand measurement (items, Windows Forms)'
$form.ClientSize = New-Object System.Drawing.Size(284, 330)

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
foreach ($control in $tabs, $tree, $list) {
    $control.Add_MouseDown({ Note ('mouse button down on ' + $this.Name) })
}

[System.Windows.Forms.Application]::Run($form)
