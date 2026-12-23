# A window of Windows Forms with drop-down lists. $Styles is "on" for version 6
# of the controls and "off" for version 5. $What is "lists", "aside", which
# adds a window it owns and a list in its password field, "rows", which adds
# a list with columns, or "busy", whose lists hold their app up.
param([string]$Styles, [string]$What, [string]$Title = 'stand-in')
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
if ($Styles -eq 'on') { [Windows.Forms.Application]::EnableVisualStyles() }
$form = New-Object Windows.Forms.Form
$form.Text = $Title
$form.ClientSize = New-Object Drawing.Size 640, 480
$told = New-Object Windows.Forms.Label
$told.Text = 'heard:'
$told.SetBounds(320, 10, 310, 460)
$form.Controls.Add($told)
$fruit = [object[]]('Apples', 'Pears', 'Plums')
$other = [object[]]('Dates', 'Figs', 'Limes')
$twins = [object[]]('Pears', 'Pears', 'Plums')
$lists = @{}

function Set-Options($list, $options) {
  $list.Items.Clear()
  $list.Items.AddRange($options)
}

function Add-List($name, $on, $left, $top) {
  $list = New-Object Windows.Forms.ComboBox
  $list.AccessibleName = $name
  $list.DropDownStyle = if ($name -eq 'Tree') { 'DropDown' } else { 'DropDownList' }
  $list.SetBounds($left, $top, 180, 24)
  switch ($name) {
    { $_ -in 'Late', 'Hang' } { }
    # Names that a control may show otherwise than they are.
    'Odd' {
      $arabic = -join [char[]](0x062A, 0x0641, 0x0627, 0x062D)
      $list.Items.AddRange([object[]](' Pears ', 'R&D', "a`tb", ('Row 12 ' * 90), $arabic, '', 'Plums', ('Half ' + [char]0xD83D)))
    }
    'Refill' { $list.Items.AddRange($twins); $list.SelectedIndex = 1 }
    default { $list.Items.AddRange($fruit) }
  }
  if ($name -in 'Gone', 'Box', 'Bound') { $list.SelectedIndex = 1 }
  $list.Add_DropDown({ param($of)
    $script:told.Text += ' ' + $of.AccessibleName + '=opened'
    switch ($of.AccessibleName) {
      'Late' { if ($of.Items.Count -eq 0) { $of.Items.AddRange($fruit) } }
      # What many apps do: the same options again, and the choice is lost.
      'Refill' { Set-Options $of $twins }
      'Gone' { Set-Options $of $other }
      # Its data is set again, here in the other order: Windows Forms then
      # chooses the first option itself, and the app hears of that.
      'Bound' { $turned = [object[]]$of.Items; [array]::Reverse($turned); $of.DataSource = $turned }
      'Hang' { [Threading.Thread]::Sleep(6000); Set-Options $of $fruit }
      'Box' {
        $box = New-Object Windows.Forms.Form
        $box.Text = 'a box'
        [void]$box.ShowDialog($form)
        Set-Options $of $other
        $of.Items.AddRange($fruit)
      }
      'Mid' {
        $later = New-Object Windows.Forms.Timer
        $later.Interval = 1500
        $later.Add_Tick({ param($clock) $clock.Stop(); [Threading.Thread]::Sleep(14000) })
        $later.Start()
      }
    } })
  $list.Add_DropDownClosed({ param($of)
    $script:told.Text += ' ' + $of.AccessibleName + '=closed'
    if ($of.AccessibleName -eq 'Swap') { Set-Options $of $other } })
  $list.Add_SelectedIndexChanged({ param($of)
    $script:told.Text += ' ' + $of.AccessibleName + '=' + $of.Text })
  $on.Controls.Add($list)
  $script:lists[$name] = $list
}

$names = 'Fruit', 'Tree', 'Late', 'Swap', 'Refill', 'Gone', 'Bound', 'Odd'
if ($What -eq 'busy') { $names = 'Hang', 'Box', 'Mid' }
$y = 10
foreach ($name in $names) { Add-List $name $form 20 $y; $y += 40 }
foreach ($name in 'Note', 'Secret') {
  $field = New-Object Windows.Forms.TextBox
  $field.AccessibleName = $name
  $field.Text = 'Row 12'
  $field.UseSystemPasswordChar = $name -eq 'Secret'
  $field.AutoSize = $false
  $field.SetBounds(20, $y, 280, 30)
  $y += 40
  # A list inside a password field: what it shows is as secret.
  if ($name -eq 'Secret' -and $What -eq 'aside') { Add-List 'Within' $field 90 2 }
  # "turn" puts the options of a list in another order, and "places" tells
  # which of its options one shows.
  if ($name -eq 'Note') {
    $field.Add_TextChanged({ param($of)
      if ($of.Text -eq 'turn') { Set-Options $lists['Fruit'] ([object[]]('Plums', 'Apples', 'Pears')) }
      if ($of.Text -eq 'places') { $script:told.Text += ' Refill@' + $lists['Refill'].SelectedIndex } })
  }
  $form.Controls.Add($field)
}
if ($What -eq 'rows') {
  $rows = New-Object Windows.Forms.ListView
  $rows.View = 'Details'
  $rows.SetBounds(320, 200, 300, 120)
  foreach ($head in 'Order', 'City', 'Sum') { [void]$rows.Columns.Add($head, 80) }
  foreach ($n in 1..40) {
    [void]$rows.Items.Add((New-Object Windows.Forms.ListViewItem (, [string[]]("Order $n", "City $n", "$n.50"))))
  }
  $form.Controls.Add($rows)
  $rows.BringToFront()
}
if ($What -eq 'aside') {
  $aside = New-Object Windows.Forms.Form
  $aside.Text = 'aside'
  $form.Add_Shown({ $aside.Show($form) })
}
[Windows.Forms.Application]::Run($form)
