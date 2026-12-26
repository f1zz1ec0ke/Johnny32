# Run the Windows screensaver on a real Windows desktop and check what it does.
#
#     powershell -ExecutionPolicy Bypass -File tools\check_windows.ps1
#
# Needs `johnny_scr.exe` built and the original unpacked into `original\`. It
# takes over the screen and the keyboard for about half a minute. It works in
# a folder of its own, so your settings and your story are left alone.
param([string]$Pictures)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public struct Box { public int L, T, R, B; }
public static class User {
    const string U = "user32.dll";
    [DllImport(U, CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string kind, string title);
    [DllImport(U)] public static extern IntPtr GetDlgItem(IntPtr dialog, int id);
    [DllImport(U)] public static extern IntPtr GetWindow(IntPtr window, uint which);
    [DllImport(U)] public static extern bool GetWindowRect(IntPtr window, out Box box);
    [DllImport(U)] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport(U)] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport(U)] public static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    [DllImport(U, CharSet = CharSet.Unicode, EntryPoint = "SendMessageW")] public static extern IntPtr GetText(IntPtr window, uint message, IntPtr size, StringBuilder text);
    [DllImport(U)] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport(U)] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport(U)] public static extern uint GetDpiForWindow(IntPtr window);

    // How many colours the middles of the 640 by 480 dots have between them.
    // The original has sixteen. Anything that blurs the picture adds more.
    public static int DotColours(byte[] pixels, int stride, int x, int y, int w, int h) {
        var found = new System.Collections.Generic.HashSet<int>();
        for (int j = 0; j < 480; j++)
            for (int i = 0; i < 640; i++)
                found.Add(BitConverter.ToInt32(pixels, (y + (2 * j + 1) * h / 960) * stride + (x + (2 * i + 1) * w / 1280) * 4) & 0xFFFFFF);
        return found.Count;
    }
}
'@

# See the screen as it is, whatever it is scaled to.
$null = [User]::SetThreadDpiAwarenessContext([IntPtr]-4)

$root = Split-Path $PSScriptRoot
$exe = Join-Path $root 'johnny\target\release\johnny_scr.exe'
$data = Join-Path $root 'original'
$work = Join-Path ([IO.Path]::GetTempPath()) "johnny-check-$PID"
$ini = Join-Path $work 'saver\johnny.ini'
$own = Join-Path $work 'appdata\Johnny Castaway\johnny.ini'
$script:failed = 0

function Check($good, $what) {
    if ($good) { "ok    $what" } else { $script:failed++; "FAIL  $what" }
}

# Wait, but keep our own window alive: the dialogs belong to it.
function Pause-For($seconds, $until = { $false }) {
    $end = [DateTime]::Now.AddSeconds($seconds)
    while ([DateTime]::Now -lt $end) {
        [Windows.Forms.Application]::DoEvents()
        if (& $until) { return $true }
        Start-Sleep -Milliseconds 20
    }
    $false
}

function Wait-Dialog {
    $null = Pause-For 10 { [User]::FindWindow('#32770', 'Johnny Castaway') -ne [IntPtr]::Zero }
    $null = Pause-For 0.7
    [User]::FindWindow('#32770', 'Johnny Castaway')
}

function Photograph($x, $y, $w, $h, $name) {
    $bitmap = New-Object Drawing.Bitmap $w, $h, ([Drawing.Imaging.PixelFormat]::Format32bppRgb)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($x, $y, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    if ($Pictures -and $name) { $bitmap.Save((Join-Path $Pictures "$name.png")) }
    $all = New-Object Drawing.Rectangle 0, 0, $w, $h
    $bits = $bitmap.LockBits($all, 'ReadOnly', $bitmap.PixelFormat)
    $bytes = New-Object byte[] ($bits.Stride * $h)
    [Runtime.InteropServices.Marshal]::Copy($bits.Scan0, $bytes, 0, $bytes.Length)
    $bitmap.UnlockBits($bits)
    $bitmap.Dispose()
    $colours = New-Object 'Collections.Generic.HashSet[int]'
    for ($i = 0; $i -lt $bytes.Length; $i += 388) { $null = $colours.Add([BitConverter]::ToInt32($bytes, $i)) }
    @{ Colours = $colours.Count; Bytes = $bytes; Stride = $bits.Stride; Hash = [BitConverter]::ToString([Security.Cryptography.MD5]::Create().ComputeHash($bytes)) }
}

# How many colours the dots have on the main screen, if it is big enough for
# the middle of each to be a pixel of its own.
function Dots-In($photograph) {
    $all = [Windows.Forms.SystemInformation]::VirtualScreen
    $m = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    # The same sum as the screensaver's own `fit`.
    $w, $h = $m.Width, [Math]::Floor($m.Width * 480 / 640)
    if ($h -gt $m.Height) { $w, $h = [Math]::Floor($m.Height * 640 / 480), $m.Height }
    if ($h -lt 960) { return 0 }
    $x = $m.X - $all.X + [Math]::Floor(($m.Width - $w) / 2)
    $y = $m.Y - $all.Y + [Math]::Floor(($m.Height - $h) / 2)
    [User]::DotColours($photograph.Bytes, $photograph.Stride, $x, $y, $w, $h)
}

function Settings-In($path) {
    $all = @{}
    if (Test-Path $path) {
        Get-Content $path | Where-Object { $_ -match '^(\w+)=(.*)$' } | ForEach-Object { $all[$Matches[1]] = $Matches[2] }
    }
    $all
}

$null = New-Item -ItemType Directory (Join-Path $work 'saver'), (Join-Path $work 'empty'), (Join-Path $work 'appdata')
if ($Pictures) { $null = New-Item -ItemType Directory -Force $Pictures }
Copy-Item $exe, "$data\RESOURCE.001", "$data\RESOURCE.MAP", "$data\scrantic.exe" (Join-Path $work 'saver')
Copy-Item $exe (Join-Path $work 'empty')
$saver = Join-Path $work 'saver\johnny_scr.exe'
$env:APPDATA = Join-Path $work 'appdata'
Get-ChildItem env:JC_* | Remove-Item

$form = New-Object Windows.Forms.Form -Property @{ Text = 'host'; Width = 420; Height = 320; StartPosition = 'Manual' }
$pane = New-Object Windows.Forms.Panel -Property @{ Left = 20; Top = 20; Width = 152; Height = 112 }
$form.Controls.Add($pane)
$form.Show()
$running = @()

try {
    # ---- the settings window ----
    @'
[ScreenSaver.ScreenAntics]
StartTime=730
Waves=0
Speed=110
Introduction=5
NumDays=4
CurrentYear=2026
CurrentMonth=12
CurrentDay=25
'@ | Set-Content $ini
    $running += $p = Start-Process $saver "/c:$($form.Handle)" -PassThru
    $dialog = Wait-Dialog
    Check ($dialog -ne [IntPtr]::Zero) 'the Settings button opens a window'
    Check ([User]::GetWindow($dialog, 4) -eq $form.Handle) 'over the window the button is in'
    $box = New-Object Box
    $null = [User]::GetWindowRect($dialog, [ref]$box)
    $null = [User]::SetForegroundWindow($dialog)
    $null = Pause-For 0.5
    $null = Photograph $box.L $box.T ($box.R - $box.L) ($box.B - $box.T) 'settings'
    $speed = [User]::GetDlgItem($dialog, 105)
    $state = 101, 102, 103 | ForEach-Object { [int][User]::SendMessage([User]::GetDlgItem($dialog, $_), 0xF0, 0, 0) }
    Check ("$state" -eq '1 1 0') "with the ticks the file has ($state)"
    Check ([int][User]::SendMessage($speed, 0x146, 0, 0) -eq 8 -and [int][User]::SendMessage($speed, 0x147, 0, 0) -eq 4) 'and a speed that is not on the usual list'
    foreach ($id in 102, 103) { $null = [User]::SendMessage([User]::GetDlgItem($dialog, $id), 0xF5, 0, 0) }
    $null = [User]::SendMessage($speed, 0x14E, 6, 0)
    [Windows.Forms.SendKeys]::SendWait('%j')
    [Windows.Forms.SendKeys]::SendWait('{UP}')
    $null = Pause-For 0.5
    $null = Photograph $box.L $box.T ($box.R - $box.L) ($box.B - $box.T) 'settings-changed'
    [Windows.Forms.SendKeys]::SendWait('{ENTER}')
    Check (Pause-For 5 { $p.HasExited }) 'Enter closes it'
    $s = Settings-In $ini
    $got = 'Sounds', 'Clouds', 'Waves', 'StartTime', 'Speed' | ForEach-Object { $s[$_] }
    Check ("$got" -eq '1 0 1 830 150') "and saves what was changed ($got)"
    $got = 'Introduction', 'NumDays', 'CurrentYear', 'CurrentMonth', 'CurrentDay' | ForEach-Object { $s[$_] }
    Check ("$got" -eq '5 4 2026 12 25') "but not the story ($got)"

    $before = Get-Content $ini -Raw
    $running += $p = Start-Process $saver '/c' -PassThru
    $dialog = Wait-Dialog
    $null = [User]::SendMessage([User]::GetDlgItem($dialog, 101), 0xF5, 0, 0)
    $null = [User]::SetForegroundWindow($dialog)
    [Windows.Forms.SendKeys]::SendWait('{ESC}')
    Check ((Pause-For 5 { $p.HasExited }) -and (Get-Content $ini -Raw) -eq $before) 'Escape changes nothing'

    # ---- the screensaver ----
    Remove-Item $ini
    $env:JC_INTRO = '0'
    $running += $p = Start-Process $saver '/s' -PassThru
    $null = Pause-For 5
    $screen = [Windows.Forms.SystemInformation]::VirtualScreen
    $one = Photograph $screen.X $screen.Y $screen.Width $screen.Height
    $null = Pause-For 3
    $two = Photograph $screen.X $screen.Y $screen.Width $screen.Height
    Check (-not $p.HasExited -and $one.Colours -gt 7) "the island is on the screen ($($one.Colours) colours)"
    Check ($one.Hash -ne $two.Hash) 'and moves'
    $window = [User]::FindWindow('JohnnyCastawaySaver', 'JohnnyCastawaySaver')
    $null = [User]::GetWindowRect($window, [ref]$box)
    $covers = $box.L -eq $screen.X -and $box.T -eq $screen.Y -and $box.R -eq $screen.Right -and $box.B -eq $screen.Bottom
    $scale = [User]::GetDpiForWindow($form.Handle) * 100 / 96
    Check $covers "it covers all $($screen.Width) by $($screen.Height) pixels, at $scale%"
    $dots = Dots-In $two
    if ($dots) {
        Check ($dots -gt 7 -and $dots -le 16) "and every dot is sharp ($dots colours)"
    } else {
        "--    this screen is too small to tell whether every dot is sharp"
    }
    $day = (Settings-In $ini)['CurrentDay']
    Check ($day -eq (Get-Date).Day) "the story is kept, under today's date ($day)"
    [User]::keybd_event(0x20, 0, 0, [UIntPtr]::Zero)
    [User]::keybd_event(0x20, 0, 2, [UIntPtr]::Zero)
    Check (Pause-For 5 { $p.HasExited }) 'a key ends it'
    if ($dots -and $scale -gt 100) {
        # Make Windows stretch it after all, to see that we would notice.
        $env:__COMPAT_LAYER = 'DPIUNAWARE'
        $running += $p = Start-Process $saver '/s' -PassThru
        $null = Pause-For 5
        $dots = Dots-In (Photograph $screen.X $screen.Y $screen.Width $screen.Height)
        Check ($dots -gt 16) "stretched by Windows, the dots would not be sharp ($dots colours)"
        Remove-Item env:__COMPAT_LAYER
        Stop-Process $p -Force
        $null = Pause-For 5 { $p.HasExited }
    }

    # ---- a folder this user cannot write to ----
    Remove-Item $ini
    'x' | Set-Content $ini
    (Get-Item $ini).IsReadOnly = $true
    $running += $p = Start-Process $saver '/c' -PassThru
    $dialog = Wait-Dialog
    $null = [User]::SendMessage([User]::GetDlgItem($dialog, 101), 0xF5, 0, 0)
    $null = [User]::PostMessage($dialog, 0x111, 1, 0)
    $null = Pause-For 5 { $p.HasExited }
    Check ((Settings-In $own)['Sounds'] -eq '0') 'settings that cannot go beside it go in the user''s own folder'

    # ---- the preview ----
    $running += $p = Start-Process $saver "/p $($pane.Handle)" -PassThru
    $form.Activate()
    $null = Pause-For 4
    $at = $pane.PointToScreen((New-Object Drawing.Point 0, 0))
    $small = Photograph $at.X $at.Y $pane.Width $pane.Height
    Check ($small.Colours -gt 5) "the little preview is drawn ($($small.Colours) colours)"
    $form.Close()
    Check (Pause-For 5 { $p.HasExited }) 'and goes away with its window'

    # ---- no data ----
    $running += $p = Start-Process (Join-Path $work 'empty\johnny_scr.exe') '/s' -PassThru
    $dialog = Wait-Dialog
    $text = New-Object Text.StringBuilder 500
    $null = [User]::GetText([User]::GetDlgItem($dialog, 0xFFFF), 0x0D, 500, $text)
    Check ("$text" -like '*RESOURCE.001*') 'missing data is a message'
    $null = [User]::PostMessage($dialog, 0x10, 0, 0)
    Check (Pause-For 5 { $p.HasExited }) 'and then it stops'
} finally {
    $running | Where-Object { -not $_.HasExited } | Stop-Process -Force
    $null = Pause-For 0.5
    Get-ChildItem $work -Recurse -File | ForEach-Object { $_.IsReadOnly = $false }
    Remove-Item -Recurse -Force $work
}
if ($script:failed) { "`n$($script:failed) FAILED"; exit 1 }
"`nall good"
