# A hand that stays: one command in each line, so that the mouse moves like a person moves it.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Threading;
public static class Hand {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out P p);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfo(uint what, uint first, string second, uint flags);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string kind, string title);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr one, IntPtr two);
  public struct P { public int X, Y; }
  public static void Glide(int x, int y, int time) {
    P from; GetCursorPos(out from); var clock = System.Diagnostics.Stopwatch.StartNew();
    while (clock.ElapsedMilliseconds < time) { double t = (double)clock.ElapsedMilliseconds / time; t = t * t * (3 - 2 * t); Go((int)(from.X + (x - from.X) * t), (int)(from.Y + (y - from.Y) * t)); Thread.Sleep(8); }
    Go(x, y); SetCursorPos(x, y);
  }
  // As a real mouse does it. Windows hides the arrow of a computer that has never seen one.
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int what);
  static void Go(int x, int y) { mouse_event(0x8001, (int)((x * 65536L + 32768) / GetSystemMetrics(0)), (int)((y * 65536L + 32768) / GetSystemMetrics(1)), 0, UIntPtr.Zero); }
}
"@
[void][Hand]::SetProcessDPIAware(); $none = [UIntPtr]::Zero
while ($null -ne ($line = [Console]::In.ReadLine())) {
  $part = $line.Split('|')
  switch ($part[0]) {
    'glide' { [Hand]::Glide([int]$part[1], [int]$part[2], [int]$part[3]) }
    'down' { [Hand]::mouse_event(2, 0, 0, 0, $none) }
    'up' { [Hand]::mouse_event(4, 0, 0, 0, $none) }
    'key' { [Hand]::keybd_event([int]$part[1], 0, 0, $none); [Hand]::keybd_event([int]$part[1], 0, 2, $none) }
    'type' { foreach ($letter in $part[1].ToCharArray()) { [Windows.Forms.SendKeys]::SendWait([string]$letter); Start-Sleep -Milliseconds 110 } }
    'keys' { [Windows.Forms.SendKeys]::SendWait($part[1]) }
    'wall' { [void][Hand]::SystemParametersInfo(20, 0, $part[1], 3) }
    'open' { (New-Object -ComObject Shell.Application).UndoMinimizeALL() }
    'shut' { $window = [Hand]::FindWindow([NullString]::Value, $part[1]); if ($window -ne [IntPtr]::Zero) { [void][Hand]::PostMessage($window, 16, [IntPtr]::Zero, [IntPtr]::Zero) } }
    'clear' { (New-Object -ComObject Shell.Application).MinimizeAll() }
    'size' { $size = [Windows.Forms.Screen]::PrimaryScreen.Bounds; [Console]::Out.WriteLine("$($size.Width) $($size.Height)"); continue }
  }
  [Console]::Out.WriteLine('ok')
}
