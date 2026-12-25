# A window of Windows Forms whose buttons, menu and toolbar open dialogs.
# $Access is "new" for the accessibility of .NET Framework 4.8 and "old" for
# the one an app of an earlier version keeps. The label notes what the app
# hears, and what each dialog was answered with. PowerShell 7 shows the same
# window with the Windows Forms of .NET, whatever $Access is.
param([string]$Access, [string]$Title = 'stand-in')
if ($Access -eq 'new') {
  foreach ($part in '', '.2', '.3', '.4', '.5') {
    [AppContext]::SetSwitch("Switch.UseLegacyAccessibilityFeatures$part", $false)
  }
}
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$needs = @('System.Windows.Forms')
if ($PSVersionTable.PSVersion.Major -gt 5) {
  $needs += 'System.Windows.Forms.Primitives', 'System.Runtime', 'System.Runtime.InteropServices',
  'System.ComponentModel.Primitives', 'System.Drawing.Primitives'
}
Add-Type -ReferencedAssemblies $needs -TypeDefinition @'
using System; using System.Runtime.InteropServices;
namespace Own {
  // Shown behind, as a window that the person does not work in.
  public class Quiet : System.Windows.Forms.Form { protected override bool ShowWithoutActivation { get { return true; } } }
  [ComImport, Guid("00000001-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  public interface IFactory { void Create(IntPtr outer, ref Guid of, [MarshalAs(UnmanagedType.Interface)] out IDialog made); }
  [ComImport, Guid("42F85136-DB7E-439C-85F1-E4075D135FC8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  public interface IDialog { [PreserveSig] int Show(IntPtr owner); }
  // Windows' own save dialog, straight from its library: a file manager can have
  // put one of its own in its place, which opens on the person's desktop.
  public static class Save {
    [DllImport("comdlg32.dll")]
    static extern int DllGetClassObject(ref Guid what, ref Guid of, [MarshalAs(UnmanagedType.Interface)] out IFactory made);
    public static string Ask(IntPtr owner) {
      Guid what = new Guid("C0B4E2F3-BA21-4773-8DBA-335EC946EB8B"), factory = typeof(IFactory).GUID, dialog = typeof(IDialog).GUID;
      IFactory maker; IDialog made;
      Marshal.ThrowExceptionForHR(DllGetClassObject(ref what, ref factory, out maker));
      maker.Create(IntPtr.Zero, ref dialog, out made);
      return made.Show(owner) == 0 ? "OK" : "Cancel";
    }
  }
}
'@
[Windows.Forms.Application]::EnableVisualStyles()
$form = New-Object Own.Quiet
$form.Text = $Title
$form.ClientSize = New-Object Drawing.Size 640, 480
$told = New-Object Windows.Forms.Label
$told.Text = 'heard:'
$told.SetBounds(320, 60, 310, 200)

function Hear($what) { $script:told.Text += " $what" }
function Ask($of) { Hear "$of=$([Windows.Forms.MessageBox]::Show($form, "$of now?", 'a box', 'YesNo'))" }

$menu = New-Object Windows.Forms.MenuStrip
$file = New-Object Windows.Forms.ToolStripMenuItem 'File'
foreach ($name in 'Keep', 'Tidy') {
  $item = New-Object Windows.Forms.ToolStripMenuItem $name
  $item.Add_Click({ param($of) if ($of.Text -eq 'Tidy') { Ask 'Tidy' } else { Hear 'Keep' } })
  [void]$file.DropDownItems.Add($item)
}
[void]$menu.Items.Add($file)
$bar = New-Object Windows.Forms.ToolStrip
$tool = New-Object Windows.Forms.ToolStripButton 'Tool'
$tool.Add_Click({ Ask 'Tool' })
[void]$bar.Items.Add($tool)

$y = 60
foreach ($name in 'Ask', 'Plain', 'Save', 'Check', 'Radio', 'Quit', 'Loose', 'Free') {
  $kind = switch ($name) { 'Check' { 'CheckBox' } 'Radio' { 'RadioButton' } default { 'Button' } }
  $control = New-Object "Windows.Forms.$kind"
  $control.Text = $name
  $control.SetBounds(20, $y, 180, 28)
  $y += 40
  switch ($name) {
    'Ask' { $control.Add_Click({ Ask 'Ask' }) }
    'Plain' { $control.Add_Click({ Hear 'Plain' }) }
    'Save' { $control.Add_Click({ Hear "Save=$([Own.Save]::Ask($form.Handle))" }) }
    'Quit' { $control.Add_Click({ $form.Close() }) }
    'Radio' { $control.Add_Click({ Ask 'Radio' }) }
    # Two that name no window they belong to.
    'Loose' { $control.Add_Click({ Hear "Loose=$([Windows.Forms.MessageBox]::Show('Loose now?', 'a box', 'YesNo'))" }) }
    'Free' {
      $control.Add_Click({
        $free = New-Object Windows.Forms.Form
        $no = New-Object Windows.Forms.Button
        $no.Text = 'No'
        $no.DialogResult = 'No'
        $free.Controls.Add($no)
        Hear "Free=$($free.ShowDialog())"
      })
    }
    default { $control.Add_CheckedChanged({ param($of) Ask $of.Text }) }
  }
  $form.Controls.Add($control)
}
$table = New-Object Windows.Forms.DataGridView
$table.SetBounds(320, 280, 300, 150)
$column = New-Object Windows.Forms.DataGridViewButtonColumn
$column.Text = 'Cell'
$column.UseColumnTextForButtonValue = $true
[void]$table.Columns.Add($column)
[void]$table.Rows.Add()
$table.Add_CellContentClick({ Ask 'Cell' })
$form.Controls.Add($table)
# One whose button is scrolled below the header of its row, by its middle.
$aside = New-Object Windows.Forms.DataGridView
$aside.SetBounds(20, 390, 200, 80)
$aside.AllowUserToAddRows = $false
foreach ($kind in 'TextBox', 'Button', 'TextBox') { [void]$aside.Columns.Add((New-Object "Windows.Forms.DataGridView${kind}Column")) }
$aside.Columns[1].Width = 120
$aside.Columns[2].Width = 300
[void]$aside.Rows.Add('', 'Aside', '')
$aside.Add_CellContentClick({ Hear 'Aside' })
$aside.Add_RowHeaderMouseClick({ Hear 'header' })
$form.Add_Load({ $aside.HorizontalScrollingOffset = 180 })
$form.Controls.Add($aside)
$form.Controls.AddRange([Windows.Forms.Control[]]($told, $bar, $menu))
[Windows.Forms.Application]::Run($form)
