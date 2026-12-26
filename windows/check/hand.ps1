# Moves the real mouse and photographs the real screen, for check.mjs.
param([string]$what, [int]$x, [int]$y, [string]$file)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$parts = @([Drawing.Point].Assembly.Location)
Add-Type -ReferencedAssemblies $parts @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class Hand {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string kind, string name);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(System.Drawing.Point spot);
  [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr window, uint which);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr window, StringBuilder text, int size);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr first, IntPtr second);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [StructLayout(LayoutKind.Sequential)] public struct Cursor { public int size, flags; public IntPtr shape; public int x, y; }
  [DllImport("user32.dll")] public static extern bool GetCursorInfo(ref Cursor cursor);
  public static int Shown() { var cursor = new Cursor(); cursor.size = Marshal.SizeOf(cursor); GetCursorInfo(ref cursor); return cursor.flags; }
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
  'full' { $form = New-Object Windows.Forms.Form; $form.Text = 'A game'; $form.FormBorderStyle = 'None'; $form.BackColor = 'DarkGreen'; $form.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $form.StartPosition = 'Manual'; $form.TopMost = $true; $form.Add_Shown({ $form.Activate() }); $clock = New-Object Windows.Forms.Timer; $clock.Interval = $x * 1000; $clock.Add_Tick({ $form.Close() }); $clock.Start(); [void]$form.ShowDialog() }
  'drag' { $to = $file.Split(',') | ForEach-Object { [int][double]$_ }; [void][Hand]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 500; [Hand]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); foreach ($step in 1..20) { [void][Hand]::SetCursorPos($x + ($to[0] - $x) * $step / 20, $y + ($to[1] - $y) * $step / 20); Start-Sleep -Milliseconds 25 }; Start-Sleep -Milliseconds 300; [Hand]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
  'close' { [void][Hand]::PostMessage([Hand]::FindWindow([NullString]::Value, $file), 16, [IntPtr]::Zero, [IntPtr]::Zero) }
  'cost' { function Tree($id) { $id; Get-CimInstance Win32_Process -Filter "ParentProcessId=$id" | ForEach-Object { Tree $_.ProcessId } }; $all = @(Tree $x); $read = { $sum = 0; $memory = 0; foreach ($one in $all) { $p = Get-Process -Id $one -ErrorAction SilentlyContinue; if ($p) { $sum += $p.TotalProcessorTime.TotalMilliseconds; $memory += $p.PrivateMemorySize64 } }; $sum, $memory }; $one = & $read; Start-Sleep -Seconds $y; $two = & $read; $seen = 0; Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $all -contains $_.IDProcess } | ForEach-Object { $seen += $_.WorkingSetPrivate }; "{0:n1} MB as Task Manager counts, {1:n1} MB private, {2} processes, processor {3:n3}% of one core" -f ($seen / 1MB), ($two[1] / 1MB), $all.Count, (($two[0] - $one[0]) / $y / 10) }
  'windows' { (Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { $_.MainWindowTitle }) -join '|' }
  'at' { $kind = New-Object Text.StringBuilder 300; $spot = New-Object Drawing.Point $x, $y; $window = [Hand]::GetAncestor([Hand]::WindowFromPoint($spot), 2); [void][Hand]::GetClassName($window, $kind, 300); $kind.ToString() }
  'key' { [Hand]::keybd_event($x, 0, 0, [UIntPtr]::Zero); [Hand]::keybd_event($x, 0, 2, [UIntPtr]::Zero) }
  # The Windows key with another one, and one that Kavra cannot hear, as over a program that runs as administrator.
  'with' { [Hand]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [Hand]::keybd_event($x, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [Hand]::keybd_event($x, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [Hand]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero) }
  'deaf' { $mark = [UIntPtr]::new([uint32]0x4b617672); [Hand]::keybd_event(0x5B, 0, 0, $mark); Start-Sleep -Milliseconds 60; [Hand]::keybd_event(0x5B, 0, 2, $mark) }
  'kind' { $kind = New-Object Text.StringBuilder 300; [void][Hand]::GetClassName([Hand]::GetForegroundWindow(), $kind, 300); $kind.ToString() }
  'sheet' { $map = New-Object Drawing.Bitmap 900, 300; $ink = [Drawing.Graphics]::FromImage($map); $ink.Clear('White'); $ink.DrawString('Kavra reads this', (New-Object Drawing.Font 'Arial', 60), [Drawing.Brushes]::Black, 40, 90); $map.Save($file) }
  'source' { $form = New-Object Windows.Forms.Form; $form.Text = 'Source'; $form.FormBorderStyle = 'None'; $form.BackColor = 'Orange'; $form.Bounds = New-Object Drawing.Rectangle 60, 60, 90, 90; $form.StartPosition = 'Manual'; $form.TopMost = $true; $form.Add_MouseDown({ $data = New-Object Windows.Forms.DataObject; $all = New-Object Collections.Specialized.StringCollection; $file.Split('|') | ForEach-Object { [void]$all.Add($_) }; $data.SetFileDropList($all); [void]$form.DoDragDrop($data, 'Copy'); $form.Close() }); $clock = New-Object Windows.Forms.Timer; $clock.Interval = 40000; $clock.Add_Tick({ $form.Close() }); $clock.Start(); [void]$form.ShowDialog() }
  'target' { $form = New-Object Windows.Forms.Form; $form.Text = 'Target'; $form.FormBorderStyle = 'None'; $form.BackColor = 'Purple'; $form.Bounds = New-Object Drawing.Rectangle 60, 60, 90, 90; $form.StartPosition = 'Manual'; $form.TopMost = $true; $form.AllowDrop = $true; $form.Add_DragEnter({ $_.Effect = 'Copy' }); $form.Add_DragDrop({ [IO.File]::WriteAllText($file, ($_.Data.GetData('FileDrop') -join '|')); $form.Close() }); $clock = New-Object Windows.Forms.Timer; $clock.Interval = 40000; $clock.Add_Tick({ $form.Close() }); $clock.Start(); [void]$form.ShowDialog() }
  'type' { [Windows.Forms.SendKeys]::SendWait($file) }
  'cursor' { [Hand]::Shown() }
  'area' { $size = [Windows.Forms.Screen]::PrimaryScreen; "$($size.Bounds.Height) $($size.WorkingArea.Height)" }
}
