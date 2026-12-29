# A window with a tab control, a tree and a list that Windows itself draws
# (SysTabControl32, SysTreeView32, LISTBOX), for the measurement of items. A
# Windows Forms window holds them and runs their messages: it makes none of
# them. The window stays until its process is stopped.
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
# Tab is TCITEMW and Node is TVINSERTSTRUCTW with a TVITEMEXW in it.
Add-Type -Namespace Offhand -Name Win32 -MemberDefinition @'
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct Tab {
    public uint mask, state, stateMask; public string text; public int textMax, image; public IntPtr param;
}
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct Node {
    public IntPtr parent, after; public uint mask; public IntPtr item; public uint state, stateMask;
    public string text; public int textMax, image, selectedImage, children; public IntPtr param;
    public int integral; public uint stateEx; public IntPtr window; public int expandedImage, reserved;
}
[DllImport("comctl32.dll")] public static extern bool InitCommonControlsEx(ref long sizeAndClasses);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr CreateWindowEx(
    int exStyle, string className, string text, int style, int x, int y, int width, int height,
    IntPtr parent, IntPtr menu, IntPtr instance, IntPtr param);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(
    IntPtr window, int message, IntPtr w, string l);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(
    IntPtr window, int message, IntPtr w, ref Tab l);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(
    IntPtr window, int message, IntPtr w, ref Node l);
'@

$form = New-Object System.Windows.Forms.Form
$form.Text = 'offhand measurement (items, Win32)'
$form.ClientSize = New-Object System.Drawing.Size(284, 330)

# WS_CHILD and WS_VISIBLE, plus what `style` adds.
function New-Child($class, $style, $top, $height) {
    $zero = [IntPtr]::Zero
    [Offhand.Win32]::CreateWindowEx(0, $class, '', 0x50000000 -bor $style, 12, $top, 260, $height,
        $form.Handle, $zero, $zero, $zero)
}

# Once the form has its window, and before that is shown.
$form.Add_Load({
    # The size of INITCOMMONCONTROLSEX, 8, and above it ICC_WIN95_CLASSES.
    $classes = 0x000000FF00000008
    [void][Offhand.Win32]::InitCommonControlsEx([ref]$classes)

    $tabs = New-Child 'SysTabControl32' 0 12 60
    foreach ($name in 'North', 'South') {
        $tab = New-Object Offhand.Win32+Tab -Property @{ mask = 1; text = $name }
        # TCM_INSERTITEMW, at the end.
        [void][Offhand.Win32]::SendMessage($tabs, 0x133E, [IntPtr]9, [ref]$tab)
    }

    # TVS_HASBUTTONS, TVS_HASLINES and TVS_LINESATROOT, with WS_BORDER.
    $tree = New-Child 'SysTreeView32' 0x00800007 78 110
    foreach ($names in @('Fruit', 'Apple'), @('Grain', 'Rice')) {
        # TVIF_TEXT, after the last one (TVI_LAST).
        $node = New-Object Offhand.Win32+Node -Property @{ mask = 1; after = [IntPtr](-65534) }
        $node.text = $names[0]
        # TVM_INSERTITEMW, which answers the new item.
        $node.parent = [Offhand.Win32]::SendMessage($tree, 0x1132, [IntPtr]::Zero, [ref]$node)
        $node.text = $names[1]
        [void][Offhand.Win32]::SendMessage($tree, 0x1132, [IntPtr]::Zero, [ref]$node)
    }

    # LBS_NOTIFY, with WS_BORDER.
    $list = New-Child 'LISTBOX' 0x00800001 194 110
    foreach ($name in 'Red', 'Green', 'Blue') {
        # LB_ADDSTRING.
        [void][Offhand.Win32]::SendMessage($list, 0x0180, [IntPtr]::Zero, $name)
    }
    # LB_SETCURSEL: Blue.
    [void][Offhand.Win32]::SendMessage($list, 0x0186, [IntPtr]2, [string]$null)
})

[System.Windows.Forms.Application]::Run($form)
