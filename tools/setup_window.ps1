$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding($false)
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
$typefaceBytes = [Convert]::FromBase64String($env:ANTHILL_SETUP_TYPEFACE)
$typefaceBuffer = [Runtime.InteropServices.GCHandle]::Alloc($typefaceBytes,[Runtime.InteropServices.GCHandleType]::Pinned)
$typefaces = New-Object Drawing.Text.PrivateFontCollection
$typefaces.AddMemoryFont($typefaceBuffer.AddrOfPinnedObject(),$typefaceBytes.Length)
function Mono($size) {
    return (New-Object Drawing.Font($typefaces.Families[0],$size,[Drawing.FontStyle]::Regular,[Drawing.GraphicsUnit]::Pixel))
}
$ui = Mono 14

$night = [Drawing.ColorTranslator]::FromHtml('#241b17')
$clay = [Drawing.ColorTranslator]::FromHtml('#34271f')
$gold = [Drawing.ColorTranslator]::FromHtml('#eab575')
$cream = [Drawing.ColorTranslator]::FromHtml('#f4e3ce')
$muted = [Drawing.ColorTranslator]::FromHtml('#c9ad94')
$form = New-Object Windows.Forms.Form
$form.Text = 'Aardvarkland: Anthill Setup'
$form.ClientSize = New-Object Drawing.Size(630, 333)
$form.FormBorderStyle = 'FixedDialog'
$form.MaximizeBox = $false
$form.MinimizeBox = $false
$form.StartPosition = 'CenterScreen'
$form.BackColor = $night
$form.ForeColor = $cream
$form.Font = New-Object Drawing.Font('Segoe UI', 10)
if ($env:ANTHILL_SETUP_ICON -and (Test-Path -LiteralPath $env:ANTHILL_SETUP_ICON)) {
    $form.Icon = [Drawing.Icon]::ExtractAssociatedIcon($env:ANTHILL_SETUP_ICON)
}
function Label($text, $x, $y, $width, $height, $color) {
    $control = New-Object Windows.Forms.Label
    $control.UseCompatibleTextRendering = $true
    $control.Font = $ui
    $control.Text = $text
    $control.Location = New-Object Drawing.Point($x, $y)
    $control.Size = New-Object Drawing.Size($width, $height)
    $control.ForeColor = $color
    $form.Controls.Add($control)
    return $control
}
function Button($text, $x, $y, $width, $accent) {
    $control = New-Object Windows.Forms.Button
    $control.UseCompatibleTextRendering = $true
    $control.Font = $ui
    $control.Text = $text
    $control.Location = New-Object Drawing.Point($x, $y)
    $control.Size = New-Object Drawing.Size($width, 37)
    $control.FlatStyle = 'Flat'
    $control.FlatAppearance.BorderColor = $gold
    $control.BackColor = if ($accent) { $gold } else { $clay }
    $control.ForeColor = if ($accent) { $night } else { $cream }
    $form.Controls.Add($control)
    return $control
}
$title = Label 'Aardvarkland: Anthill' 28 24 575 42 $gold
$title.Font = Mono 31
$null = Label 'Windows game setup' 31 71 560 28 $muted
$null = Label 'Installation folder' 31 126 470 26 $cream
$path = New-Object Windows.Forms.TextBox
$path.Location = New-Object Drawing.Point(31, 155)
$path.Size = New-Object Drawing.Size(465, 28)
$path.BackColor = $clay
$path.ForeColor = $cream
$path.ReadOnly = $true
$form.Controls.Add($path)
$browse = Button 'Browse' 507 150 92 $false
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AardvarklandAnthill'
$registered = (Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).InstallLocation
$existing = $registered -and (Test-Path -LiteralPath (Join-Path $registered 'Aardvarkland-Launcher.exe') -PathType Leaf)
$path.Text = if ($existing) { $registered } else { $env:ANTHILL_DEFAULT_INSTALL }
$browse.Enabled = !$existing
$hint = if ($existing) { 'An existing installation was found. Install updates it in place.' }
    else { 'Setup creates a game folder in this location.' }
$null = Label $hint 31 199 568 32 $muted
$null = Label 'This setup file is removed after installation.' 31 233 568 29 $muted

$uninstall = Button 'Uninstall' 31 273 144 $false
$uninstall.Enabled = [bool]$existing
$cancel = Button 'Cancel' 381 273 100 $false
$install = Button 'Install' 491 273 108 $true
$form.AcceptButton = $install
$form.CancelButton = $cancel
$form.ActiveControl = $install
$script:choice = 'cancel'
$browse.Add_Click({
    $picker = New-Object Windows.Forms.FolderBrowserDialog
    $picker.Description = 'Select the parent folder for Aardvarkland: Anthill'
    $parent = Split-Path -Parent $path.Text
    if (Test-Path -LiteralPath $parent -PathType Container) { $picker.SelectedPath = $parent }
    try {
        if ($picker.ShowDialog($form) -eq [Windows.Forms.DialogResult]::OK) {
            $path.Text = Join-Path $picker.SelectedPath 'Aardvarkland Anthill'
        }
    } finally { $picker.Dispose() }
})
$install.Add_Click({ $script:choice = "install`n" + $path.Text; $form.Close() })
$uninstall.Add_Click({ $script:choice = "uninstall`n" + $registered; $form.Close() })
$cancel.Add_Click({ $form.Close() })
if ($env:ANTHILL_SETUP_PREVIEW) {
    $form.ShowInTaskbar = $false
    $form.StartPosition = 'Manual'
    $form.Location = New-Object Drawing.Point(-10000,-10000)
    $form.Show()
    [Windows.Forms.Application]::DoEvents()
    $bitmap = New-Object Drawing.Bitmap($form.Width,$form.Height)
    $frame = New-Object Drawing.Rectangle(0,0,$form.Width,$form.Height)
    $form.DrawToBitmap($bitmap,$frame)
    $bitmap.Save($env:ANTHILL_SETUP_PREVIEW,[Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    $form.Dispose()
    $typefaces.Dispose()
    $typefaceBuffer.Free()
    return
}
try { $null = $form.ShowDialog() } finally { $form.Dispose(); $typefaces.Dispose(); $typefaceBuffer.Free() }
[Console]::Write($script:choice)
