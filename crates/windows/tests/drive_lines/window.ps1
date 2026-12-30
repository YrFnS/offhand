# The window of `drive_lines.rs`: controls of Windows Forms that do nothing
# but write what reaches them into the line that starts with told and a colon.
Add-Type -AssemblyName System.Windows.Forms
# Windows Forms of .NET Framework has no event for the horizontal wheel, so
# both wheels are noted from their messages, before a control takes them.
Add-Type -ReferencedAssemblies System.Windows.Forms -TypeDefinition '
public class Wheels : System.Windows.Forms.IMessageFilter {
    public event System.EventHandler Turned;
    public bool Sideways;
    public int By;
    public bool PreFilterMessage(ref System.Windows.Forms.Message m) {
        if (m.Msg == 0x020A || m.Msg == 0x020E) {
            Sideways = m.Msg == 0x020E;
            By = (short)((long)m.WParam >> 16);
            if (Turned != null) { Turned(this, System.EventArgs.Empty); }
        }
        return false;
    }
}'

$form = New-Object Windows.Forms.Form -Property @{
    Text = 'offhand drive lines'; Width = 700; Height = 460; StartPosition = 'Manual'
    Left = 20; Top = 20; KeyPreview = $true }
$told = New-Object Windows.Forms.Label -Property @{ Text = 'told:'; Top = 390; Width = 3000 }
function note($what) { $told.Text += ' ' + $what }
$down = { param($s, $e) note ('down' + $e.Button + $e.Clicks) }
$up = { param($s, $e) note ('up' + $e.Button) }

# Two words of 30 letters: the middle of the field is in the first one at
# any width of a letter, so a double click there selects less than all.
$word = 'abcdefghijklmnopqrstuvwxyzabcd'
$text = New-Object Windows.Forms.TextBox -Property @{
    Text = $word + ' ' + $word; Left = 10; Top = 10; Width = 200; AccessibleName = 'Text' }
$text.Add_MouseDown($down)
$text.Add_MouseUp({ param($s, $e) note ('up' + $e.Button + 'selected' + $text.SelectionLength) })
$typed = New-Object Windows.Forms.TextBox -Property @{
    Left = 230; Top = 10; Width = 200; AccessibleName = 'Typed' }

$list = New-Object Windows.Forms.ListBox -Property @{
    Left = 10; Top = 60; Width = 150; Height = 120; AccessibleName = 'List' }
0..60 | ForEach-Object { [void]$list.Items.Add('row ' + $_) }
# The first row the list shows is noted as it is before the notch moves it.
$wheels = New-Object Wheels
$wheels.Add_Turned({
    $which = if ($wheels.Sideways) { 'sideways' } else { 'wheel' }
    note ($which + $wheels.By + 'top' + $list.TopIndex) })
[Windows.Forms.Application]::AddMessageFilter($wheels)

$bar = New-Object Windows.Forms.TrackBar -Property @{
    Left = 10; Top = 190; Width = 300; Maximum = 100; AccessibleName = 'Bar' }
$bar.Add_ValueChanged({ note ('bar' + $bar.Value) })
$bar.Add_MouseDown($down)
$bar.Add_MouseUp($up)
$pad = New-Object Windows.Forms.Panel -Property @{
    Left = 10; Top = 250; Width = 300; Height = 100; BorderStyle = 'FixedSingle'
    AccessibleName = 'Pad' }
$pad.Add_MouseDown($down)
$pad.Add_MouseUp($up)
# Its access key is T. It is first, so it has the keyboard when the window opens.
$tap = New-Object Windows.Forms.Button -Property @{ Text = '&Tap'; Left = 330; Top = 250; Width = 100 }
$tap.Add_Click({ note 'tapped' })
# A button whose name is a risk word only where a session's own rules add it.
$plum = New-Object Windows.Forms.Button -Property @{ Text = 'Plum'; Left = 330; Top = 290; Width = 100 }
$plum.Add_MouseDown($down)
$plum.Add_Click({ note 'plum' })
# A closed list, which tells each option it comes to hold.
$choice = New-Object Windows.Forms.ComboBox -Property @{
    DropDownStyle = 'DropDownList'; Left = 450; Top = 10; Width = 150; AccessibleName = 'Choice' }
'north', 'east', 'south', 'west' | ForEach-Object { [void]$choice.Items.Add($_) }
$choice.SelectedIndex = 1
$choice.Add_SelectedIndexChanged({ note ('choice' + $choice.Text) })
# A press on the form itself, where it has no control.
$form.Add_MouseDown({ param($s, $e) note ('bare' + $e.Button + 'at' + $e.X + ',' + $e.Y) })

# Every key that goes down with Ctrl or Alt, and what Ctrl+A left selected.
$form.Add_KeyDown({ param($s, $e)
    if ($e.Control -or $e.Alt) { note ('key' + $e.KeyCode + '+' + $e.Modifiers) } })
$form.Add_KeyUp({ param($s, $e)
    if ($e.KeyCode -eq 'A') { note ('selected' + $text.SelectionLength) } })
$form.Controls.AddRange(@($tap, $text, $typed, $list, $bar, $pad, $told, $plum, $choice))
$form.Add_Shown({ $form.Activate() })
[Windows.Forms.Application]::Run($form)
