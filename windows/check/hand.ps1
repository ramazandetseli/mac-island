# Moves the real mouse and photographs the real screen, for check.mjs.
param([string]$what, [int]$x, [int]$y, [string]$file)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class Hand {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string kind, string name);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
}
"@
[void][Hand]::SetProcessDPIAware()
switch ($what) {
  'move' { [void][Hand]::SetCursorPos($x - 40, $y); Start-Sleep -Milliseconds 120; foreach ($step in 1..8) { [void][Hand]::SetCursorPos($x - 40 + 5 * $step, $y); Start-Sleep -Milliseconds 25 } }
  'click' { [Hand]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [Hand]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
  'right' { [Hand]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [Hand]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero) }
  'photo' { $size = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $map = New-Object Drawing.Bitmap $size.Width, $size.Height; $ink = [Drawing.Graphics]::FromImage($map); $ink.CopyFromScreen(0, 0, 0, 0, $map.Size); $map.Save($file) }
  'taskbar' { [Hand]::IsWindowVisible([Hand]::FindWindow('Shell_TrayWnd', $null)) }
  'front' { $text = New-Object Text.StringBuilder 300; [void][Hand]::GetWindowText([Hand]::GetForegroundWindow(), $text, 300); $text.ToString() }
  'area' { $size = [Windows.Forms.Screen]::PrimaryScreen; "$($size.Bounds.Height) $($size.WorkingArea.Height)" }
}
