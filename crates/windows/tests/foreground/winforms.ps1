# A Windows Forms window for the foreground measurement. Each control's Name
# is its AutomationId. The window stays until its process is stopped.
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

function New-Control($type, $name, $text, $top, $height = 24) {
    $control = New-Object ('System.Windows.Forms.' + $type)
    $control.Name = $name
    $control.Text = $text
    $control.SetBounds(12, $top, 260, $height)
    $form.Controls.Add($control)
    $control
}

$form = New-Object System.Windows.Forms.Form
$form.Text = 'offhand measurement (Windows Forms)'
$form.ClientSize = New-Object System.Drawing.Size(284, 330)

$label = New-Control Label lbl 'clicks 0' 12
$button = New-Control Button btn 'Press' 40
$check = New-Control CheckBox chk 'Check' 70
$one = New-Control RadioButton r1 'One' 98
$two = New-Control RadioButton r2 'Two' 124
$text = New-Control TextBox txt '' 154
$list = New-Control ListBox lst '' 184 130
1..100 | ForEach-Object { [void]$list.Items.Add('item ' + $_) }
$one.Checked = $true

$script:clicks = 0
$button.Add_Click({ $script:clicks++; $label.Text = 'clicks ' + $script:clicks })

[System.Windows.Forms.Application]::Run($form)
