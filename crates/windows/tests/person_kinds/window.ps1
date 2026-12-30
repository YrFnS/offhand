# The window of `person_kinds.rs`: two buttons of Windows Forms, one that
# opens the Save As dialog of Windows and one that opens a message box, and a
# line that starts with told and a colon, into which each answer is written.
Add-Type -AssemblyName System.Windows.Forms
$form = New-Object Windows.Forms.Form -Property @{
    Text = 'offhand dialogs'; Width = 560; Height = 200; StartPosition = 'Manual'
    Left = 20; Top = 20 }
$told = New-Object Windows.Forms.Label -Property @{ Text = 'told:'; Top = 100; Width = 3000 }
function note($what) { $told.Text += ' ' + $what }

$keep = New-Object Windows.Forms.Button -Property @{
    Text = 'Keep a copy'; Left = 10; Top = 10; Width = 160 }
$keep.Add_Click({
    $dialog = New-Object Windows.Forms.SaveFileDialog -Property @{
        InitialDirectory = $env:OFFHAND_TEST_FOLDER; FileName = 'first.txt'
        Filter = 'Text (*.txt)|*.txt' }
    note ('dialog' + $dialog.ShowDialog($form))
    $dialog.Dispose() })

$ask = New-Object Windows.Forms.Button -Property @{
    Text = 'Ask'; Left = 190; Top = 10; Width = 160 }
$ask.Add_Click({
    $answer = [Windows.Forms.MessageBox]::Show($form, 'Keep the note?', 'offhand asks', 'OKCancel')
    note ('box' + $answer) })

$form.Controls.AddRange(@($keep, $ask, $told))
[Windows.Forms.Application]::Run($form)
