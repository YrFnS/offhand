# A window of Windows Forms with a date picker of each sort. The label notes
# each date that the app hears of: the name of the picker and what the app then
# reads from it. "Asks" shows a box on every one. The buttons have a digit for
# their access key, which a digit typed beside a picker would press.
param([string]$Title = 'stand-in')
Add-Type -AssemblyName System.Windows.Forms
$form = New-Object Windows.Forms.Form -Property @{ Text = $Title; Width = 500; Height = 600 }
$said = New-Object Windows.Forms.Label -Property @{
  Text = 'heard:'; Top = 380; Width = 480; Height = 180; AutoSize = $false
}
$form.Controls.Add($said)
$top = 5
foreach ($name in 'Short', 'Long', 'Time', 'Month', 'Typed', 'Boxed', 'Range', 'Off', 'Spin', 'Asks') {
  $picker = New-Object Windows.Forms.DateTimePicker -Property @{
    Name = $name; AccessibleName = $name; Top = $top; Width = 250; Format = 'Short'
    Value = [datetime]'2026-05-06 07:08:09'
  }
  $top += 28
  switch ($name) {
    'Long' { $picker.Format = 'Long' }
    'Time' { $picker.Format = 'Time' }
    'Month' { $picker.Format = 'Custom'; $picker.CustomFormat = 'MMMM yyyy' }
    'Typed' { $picker.Format = 'Custom'; $picker.CustomFormat = 'yyyy-MM-dd' }
    'Boxed' { $picker.ShowCheckBox = $true; $picker.Checked = $false }
    'Range' { $picker.MinDate = [datetime]'2026-05-01'; $picker.MaxDate = [datetime]'2026-12-31' }
    'Off' { $picker.Enabled = $false }
    'Spin' { $picker.ShowUpDown = $true }
  }
  $picker.Add_ValueChanged({
      param($s, $e)
      $said.Text += ' ' + $s.Name + '=' + $s.Value.ToString('yyyy-MM-ddTHH:mm:ss')
      if ($s.Name -eq 'Asks') { [void][Windows.Forms.MessageBox]::Show($form, 'Is that so?', 'question') }
    })
  $form.Controls.Add($picker)
}
foreach ($key in '2', '0', '1') {
  $button = New-Object Windows.Forms.Button -Property @{ Text = "Press &$key"; Top = $top; Left = 90 * [int]$key }
  $button.Add_Click({ $said.Text += ' PRESSED' })
  $form.Controls.Add($button)
}
[Windows.Forms.Application]::Run($form)
