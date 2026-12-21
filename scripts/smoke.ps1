# rexplorer smoke test. Windows PowerShell 5.1. Prints one PASS/FAIL/SKIP line per check; exits 1 on any FAIL
# (and, with -NoSkip, on any SKIP), else 0.
#   -Exe <path>    the rexplorer.exe to test (default target\release\rexplorer.exe)
#   -Only <regex>  runs just the checks whose names match
#   -NoSkip        a SKIP counts as a failure (the release run)
#   -UserState     lets 'pin' and 'home-open' change this user's Quick Access, Recent list and an HKCU file class
#                  (each restored afterwards); without it they SKIP. Use it on CI or a test account.
#   -Screenshots   also writes docs\screenshots\dark.png, light.png and home.png (rendered with PrintWindow)
#   -Hosted        a hosted CI runner: SKIPs the checks in $DesktopOnly below (real input, the foreground, the user's
#                  Explorer shell, timings budgeted for a known machine); every other check is driven by window
#                  messages to the app's own windows and runs as usual
# To run it while you use the PC: scripts\headless.ps1 scripts\smoke.ps1 (a hidden desktop; -Hosted is implied there).
# Safety: the app runs on a scratch %APPDATA% and %LOCALAPPDATA% (so the crash check's minidump lands there),
# scratch install folder, Start menu and Startup folders and scratch registry base, all removed and the environment
# restored at the end; it is driven by window messages to its own windows. The scratch profiles say language=en,
# since the checks read English text. The one real input (the dnd check's mouse drag) is sent only after 5 s with
# no keyboard or mouse input, only while the foreground window belongs to the process this script started, and the
# button is pressed and released only over that process's window. The
# clipboard is restored after the checks that use it, only Explorer windows showing a folder this script created
# are closed, and the share check closes only a sheet that rexplorer or the share host owns.
param([switch]$Screenshots, [string]$Only, [string]$Exe = (Join-Path (Split-Path $PSScriptRoot -Parent) 'target\release\rexplorer.exe'),
  [switch]$NoSkip, [switch]$UserState, [switch]$Hosted)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, Microsoft.VisualBasic, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class W {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string cls, string title);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr result);
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageW")] public static extern IntPtr SendText(IntPtr h, uint m, IntPtr w, string l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern int GetWindowTextLength(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr p, EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  // The first visible window of `pid` with no owner, as Process.MainWindowHandle, but never the touch keyboard's
  // "UAC Input Indicator" windows, which Windows puts into every program on a hidden desktop (headless.ps1).
  public static IntPtr MainOf(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p != pid || !IsWindowVisible(h) || GetWindow(h, 4) != IntPtr.Zero) return true;
      var s = new StringBuilder(64); GetClassName(h, s, 64);
      if (s.ToString().StartsWith("UAC")) return true;
      found = h; return false;
    }, IntPtr.Zero);
    return found;
  }
  public static IntPtr GetAncestorParent(IntPtr h) { return GetAncestor(h, 1); }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr GetProp(IntPtr h, string name);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("gdi32.dll")] public static extern IntPtr CreateRectRgn(int l, int t, int r, int b);
  [DllImport("gdi32.dll")] public static extern bool DeleteObject(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowRgn(IntPtr h, IntPtr rgn);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RECT r, int size);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  // Which of `dlg`'s push buttons is styled BS_DEFPUSHBUTTON, Enter's button: "1 of 2 (&Yes)"; "none of 2" when none
  // is. By place: a task dialog's buttons have no control id and read in the Windows display language.
  public static string DefaultButton(IntPtr dlg) {
    int n = 0; string d = null;
    EnumChildWindows(dlg, (h, l) => {
      var c = new StringBuilder(16); GetClassName(h, c, 16);
      int type = GetWindowLong(h, -16) & 0xF;
      // BS_PUSHBUTTON 0, BS_DEFPUSHBUTTON 1; a check box that is a window of its own does not count.
      if (c.ToString() != "Button" || type > 1) return true;
      n++;
      if (d == null && type == 1) { var s = new StringBuilder(64); GetWindowText(h, s, 64); d = n + " of {0} (" + s + ")"; }
      return true;
    }, IntPtr.Zero);
    return d == null ? "none of " + n : string.Format(d, n);
  }
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] public static extern int GetApplicationRestartSettings(IntPtr p, StringBuilder cmd, ref uint size, out uint flags);
  // The direct child of `parent` with window class `cls` that answers SendMessage(msg, w) with >= 0.
  public static IntPtr ChildAnswering(IntPtr parent, string cls, uint msg, int w) {
    IntPtr h = IntPtr.Zero;
    while ((h = FindWindowEx(parent, h, cls, null)) != IntPtr.Zero) { if ((long)SendMessage(h, msg, (IntPtr)w, IntPtr.Zero) >= 0) return h; }
    return IntPtr.Zero;
  }
  // Region type of a window's region: 0 none (ERROR), 1 NULLREGION, 2 SIMPLEREGION, 3 COMPLEXREGION (rounded).
  public static int RegionType(IntPtr h) { IntPtr r = CreateRectRgn(0, 0, 0, 0); int t = GetWindowRgn(h, r); DeleteObject(r); return t; }
  public static int Width(IntPtr h) { RECT r; GetWindowRect(h, out r); return r.R - r.L; }
  // First descendant of `parent` whose window class contains `cls`.
  public static IntPtr FindDescendant(IntPtr parent, string cls) {
    IntPtr found = IntPtr.Zero;
    EnumChildWindows(parent, (h, l) => {
      var sb = new StringBuilder(128); GetClassName(h, sb, 128);
      if (sb.ToString().Contains(cls)) { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static int Left(IntPtr h) { RECT r; GetWindowRect(h, out r); return r.L; }
  // The visible direct child Edit of `parent` (the search box; the address Edit stays hidden until Ctrl+L).
  public static IntPtr VisibleEdit(IntPtr parent) {
    IntPtr h = IntPtr.Zero;
    while ((h = FindWindowEx(parent, h, "Edit", null)) != IntPtr.Zero) { if (IsWindowVisible(h)) return h; }
    return IntPtr.Zero;
  }
  // The RAR5 fixture of crates/core/src/archive.rs tests: one file docs/a.txt holding "hello".
  static uint Crc32(byte[] d) {
    uint c = 0xFFFFFFFF;
    foreach (byte b in d) { c ^= b; for (int k = 0; k < 8; k++) c = (c & 1) != 0 ? (c >> 1) ^ 0xEDB88320 : c >> 1; }
    return ~c;
  }
  static void Vint(List<byte> o, ulong v) {
    while (true) { byte b = (byte)(v & 0x7F); v >>= 7; if (v == 0) { o.Add(b); return; } o.Add((byte)(b | 0x80)); }
  }
  static byte[] Header(byte[] body) {
    var after = new List<byte>(); Vint(after, (ulong)body.Length); after.AddRange(body);
    var h = new List<byte>(BitConverter.GetBytes(Crc32(after.ToArray()))); h.AddRange(after); return h.ToArray();
  }
  public static byte[] Rar5() {
    byte[] name = Encoding.ASCII.GetBytes("docs/a.txt");
    var f = new List<byte> { 2, 0x02 };
    foreach (ulong v in new ulong[] { 5, 0, 5, 0x20, 0, 0, (ulong)name.Length }) Vint(f, v);
    f.AddRange(name);
    var rar = new List<byte> { 0x52, 0x61, 0x72, 0x21, 0x1A, 0x07, 0x01, 0x00 };
    rar.AddRange(Header(new byte[] { 1, 0, 0 }));
    rar.AddRange(Header(f.ToArray()));
    rar.AddRange(Encoding.ASCII.GetBytes("hello"));
    rar.AddRange(Header(new byte[] { 5, 0, 0 }));
    return rar.ToArray();
  }
  [DllImport("shell32.dll", CharSet=CharSet.Unicode)] public static extern void SHAddToRecentDocs(uint flags, string path);
  [DllImport("dwmapi.dll", EntryPoint="DwmGetWindowAttribute")] static extern int DwmGetInt(IntPtr h, int attr, out int v, int size);
  // DWMWA_CLOAKED: the shell keeps hidden app frames "visible" but cloaked.
  public static bool Cloaked(IntPtr h) { int v; return DwmGetInt(h, 14, out v, 4) == 0 && v != 0; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [StructLayout(LayoutKind.Sequential)] struct MOUSEINPUT { public int dx, dy; public uint data, flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public MOUSEINPUT mi; }  // 40 bytes on x64, as SendInput checks
  [DllImport("user32.dll")] static extern uint SendInput(uint n, INPUT[] inputs, int size);
  static void Mouse(uint flags, int x, int y) {
    // Absolute coordinates over the virtual desktop, 0..65535.
    int vx = GetSystemMetrics(76), vy = GetSystemMetrics(77), vw = GetSystemMetrics(78), vh = GetSystemMetrics(79);
    var i = new INPUT { type = 0, mi = new MOUSEINPUT { dx = (int)((x - vx) * 65535L / (vw - 1)), dy = (int)((y - vy) * 65535L / (vh - 1)), flags = flags | 0x8000 | 0x4000 | 0x0001 } };
    SendInput(1, new[] { i }, Marshal.SizeOf(typeof(INPUT)));
  }
  [StructLayout(LayoutKind.Sequential)] struct LASTINPUTINFO { public uint cbSize, dwTime; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LASTINPUTINFO i);
  // Milliseconds since the last keyboard or mouse input on this desktop (anyone's).
  public static uint IdleMs() { var i = new LASTINPUTINFO { cbSize = 8 }; GetLastInputInfo(ref i); return unchecked((uint)Environment.TickCount - i.dwTime); }
  // True when the foreground window belongs to process `pid`.
  public static bool OwnsForeground(uint pid) { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); return p == pid; }
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint flags);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint cmd);
  // True when the top-level window (GA_ROOT) under screen point (x, y) belongs to process `pid`.
  public static bool Ours(uint pid, int x, int y) {
    IntPtr h = GetAncestor(WindowFromPoint(new POINT { X = x, Y = y }), 2);
    uint p = 0; if (h != IntPtr.Zero) GetWindowThreadProcessId(h, out p);
    return h != IntPtr.Zero && p == pid;
  }
  // Set by Drag when it was cut short and had nowhere of `pid`'s to release: the button is still down.
  public static bool Stuck;
  // A real mouse drag (SendInput): press at (x1, y1), `steps` moves over `ms` to (x2, y2), release. Every event is
  // sent only while process `pid` owns the foreground, and the press and every release only where Ours is true;
  // false when that stopped. A drag cut short is released at the last point it passed that was over `pid`'s window
  // (re-checked there), so a drop lands only in rexplorer; if that point is no longer ours it is not released at
  // all and Stuck is set.
  public static bool Drag(uint pid, int x1, int y1, int x2, int y2, int steps, int ms) {
    Stuck = false;
    if (!OwnsForeground(pid) || !Ours(pid, x1, y1)) return false;
    Mouse(0, x1, y1); System.Threading.Thread.Sleep(50);
    if (!OwnsForeground(pid) || !Ours(pid, x1, y1)) return false;
    Mouse(0x0002, x1, y1);
    int lx = x1, ly = y1;
    for (int k = 1; k <= steps; k++) {
      System.Threading.Thread.Sleep(ms / steps);
      if (!OwnsForeground(pid)) return Abort(pid, lx, ly);
      int x = x1 + (x2 - x1) * k / steps, y = y1 + (y2 - y1) * k / steps;
      Mouse(0, x, y);
      if (Ours(pid, x, y)) { lx = x; ly = y; }
    }
    System.Threading.Thread.Sleep(100);
    if (!OwnsForeground(pid) || !Ours(pid, x2, y2)) return Abort(pid, lx, ly);
    Mouse(0x0004, x2, y2);
    return true;
  }
  static bool Abort(uint pid, int x, int y) {
    Mouse(0, x, y);
    if (Ours(pid, x, y)) Mouse(0x0004, x, y); else Stuck = true;
    return false;
  }
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
  [DllImport("kernel32.dll")] static extern IntPtr VirtualAllocEx(IntPtr p, IntPtr a, UIntPtr size, uint type, uint protect);
  [DllImport("kernel32.dll")] static extern bool VirtualFreeEx(IntPtr p, IntPtr a, UIntPtr size, uint type);
  [DllImport("kernel32.dll")] static extern bool WriteProcessMemory(IntPtr p, IntPtr a, int[] buf, UIntPtr n, out UIntPtr done);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr p, IntPtr a, int[] buf, UIntPtr n, out UIntPtr done);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);
  // Row i's bounds in screen pixels: LVM_GETITEMRECT (LVIR_BOUNDS) with the RECT in the list's own process.
  public static RECT ItemRect(IntPtr list, int i) {
    uint pid; GetWindowThreadProcessId(list, out pid);
    IntPtr p = OpenProcess(0x0008 | 0x0010 | 0x0020, false, pid);
    IntPtr mem = VirtualAllocEx(p, IntPtr.Zero, (UIntPtr)16, 0x3000, 0x04);
    int[] buf = { 0, 0, 0, 0 }; UIntPtr n;
    WriteProcessMemory(p, mem, buf, (UIntPtr)16, out n);
    SendMessage(list, 0x100E, (IntPtr)i, mem);
    ReadProcessMemory(p, mem, buf, (UIntPtr)16, out n);
    VirtualFreeEx(p, mem, UIntPtr.Zero, 0x8000); CloseHandle(p);
    var a = new POINT { X = buf[0], Y = buf[1] }; ClientToScreen(list, ref a);
    return new RECT { L = a.X, T = a.Y, R = a.X + buf[2] - buf[0], B = a.Y + buf[3] - buf[1] };
  }
  // First top-level window of process `pid` with window class `cls`.
  public static IntPtr FindOfProcess(uint pid, string cls) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      var sb = new StringBuilder(64); GetClassName(h, sb, 64);
      if (p == pid && sb.ToString() == cls) { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  // Like FindOfProcess, only a visible window (a popup menu's #32768 stays around hidden after it closes).
  public static IntPtr VisibleOfProcess(uint pid, string cls) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      var sb = new StringBuilder(64); GetClassName(h, sb, 64);
      if (p == pid && sb.ToString() == cls && IsWindowVisible(h)) { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  [DllImport("kernel32.dll", EntryPoint="WriteProcessMemory")] static extern bool WriteBytes(IntPtr p, IntPtr a, byte[] buf, UIntPtr n, out UIntPtr done);
  [DllImport("kernel32.dll", EntryPoint="ReadProcessMemory")] static extern bool ReadBytes(IntPtr p, IntPtr a, byte[] buf, UIntPtr n, out UIntPtr done);
  // Sends list message `msg` for row `i` with an LVITEMW built in the list's own process (x64 layout: mask, iItem,
  // iSubItem, state at 12, stateMask at 16, pszText at 24 pointing at a 520-character buffer after the 88-byte item,
  // cchTextMax at 32); returns the text the list wrote to that buffer.
  static string ItemCall(IntPtr list, uint msg, int i, int state, int mask) {
    uint pid; GetWindowThreadProcessId(list, out pid);
    IntPtr p = OpenProcess(0x0008 | 0x0010 | 0x0020, false, pid);
    IntPtr mem = VirtualAllocEx(p, IntPtr.Zero, (UIntPtr)(88 + 1040), 0x3000, 0x04);
    var b = new byte[88 + 1040]; UIntPtr n;
    BitConverter.GetBytes(1).CopyTo(b, 0);  // LVIF_TEXT
    BitConverter.GetBytes(i).CopyTo(b, 4);
    BitConverter.GetBytes(state).CopyTo(b, 12);
    BitConverter.GetBytes(mask).CopyTo(b, 16);
    BitConverter.GetBytes((long)mem + 88).CopyTo(b, 24);
    BitConverter.GetBytes(520).CopyTo(b, 32);
    WriteBytes(p, mem, b, (UIntPtr)b.Length, out n);
    SendMessage(list, msg, (IntPtr)i, mem);
    ReadBytes(p, mem, b, (UIntPtr)b.Length, out n);
    VirtualFreeEx(p, mem, UIntPtr.Zero, 0x8000); CloseHandle(p);
    string s = Encoding.Unicode.GetString(b, 88, 1040); int z = s.IndexOf('\0');
    return z < 0 ? s : s.Substring(0, z);
  }
  // Row i's Name (LVM_GETITEMTEXTW).
  public static string ItemText(IntPtr list, int i) { return ItemCall(list, 0x1073, i, 0, 0); }
  // LVM_SETITEMSTATE: row i (-1 every row) takes `state` in the bits of `mask` (LVIS_FOCUSED 1, LVIS_SELECTED 2).
  public static void SetItemState(IntPtr list, int i, int state, int mask) { ItemCall(list, 0x102B, i, state, mask); }
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetMenuString(IntPtr m, uint item, StringBuilder s, int n, uint flags);
  [DllImport("user32.dll")] static extern uint GetMenuState(IntPtr m, uint item, uint flags);
  // The entries of popup menu window `menu` (#32768), read from its HMENU (MN_GETHMENU): "-" for a separator, else
  // the text without & and accelerator; "*" before the highlighted one.
  public static string[] MenuEntries(IntPtr menu) {
    IntPtr m = SendMessage(menu, 0x1E1, IntPtr.Zero, IntPtr.Zero);
    var r = new List<string>();
    int n = GetMenuItemCount(m);
    for (int i = 0; i < n; i++) {
      uint st = GetMenuState(m, (uint)i, 0x400);
      var sb = new StringBuilder(256); GetMenuString(m, (uint)i, sb, 256, 0x400);
      // MF_SEPARATOR (0x800) only off a submenu, whose high byte is its item count; MF_HILITE 0x80.
      bool sep = (st & 0x10) == 0 && (st & 0x800) != 0;
      r.Add(((st & 0x80) != 0 ? "*" : "") + (sep ? "-" : sb.ToString().Split('\t')[0].Replace("&", "")));
    }
    return r.ToArray();
  }
  [DllImport("shell32.dll", CharSet=CharSet.Unicode)] static extern int SHParseDisplayName(string name, IntPtr bc, out IntPtr pidl, uint sfgao, out uint attrs);
  [DllImport("shell32.dll")] static extern int SHOpenFolderAndSelectItems(IntPtr folder, uint n, IntPtr[] items, uint flags);
  [DllImport("shell32.dll")] static extern uint ILGetSize(IntPtr pidl);
  [DllImport("shell32.dll")] static extern IntPtr ILFindLastID(IntPtr pidl);
  [DllImport("ole32.dll")] static extern void CoTaskMemFree(IntPtr p);
  [ComImport, Guid("85CB6900-4D95-11CF-960C-0080C7F4EE85"), InterfaceType(ComInterfaceType.InterfaceIsDual)]
  interface IShellWindows {
    int Count { get; }
    [return: MarshalAs(UnmanagedType.IDispatch)] object Item(object index);
    [return: MarshalAs(UnmanagedType.IUnknown)] object NewEnum();
    int Register([MarshalAs(UnmanagedType.IDispatch)] object disp, int hwnd, int swClass);
    int RegisterPending(int thread, ref object loc, ref object root, int swClass);
    void Revoke(int cookie);
    void OnNavigate(int cookie, ref object loc);
    void OnActivated(int cookie, [MarshalAs(UnmanagedType.VariantBool)] bool active);
    [return: MarshalAs(UnmanagedType.IDispatch)] object FindWindowSW(ref object loc, ref object root, int swClass, out int hwnd, int options);
  }
  static IntPtr Pidl(string path) { IntPtr p; uint a; return SHParseDisplayName(path, IntPtr.Zero, out p, 0, out a) == 0 ? p : IntPtr.Zero; }
  // The window the shell's window list (IShellWindows) has at folder `path` (SWC_BROWSER), or zero. Asks nothing of it.
  public static IntPtr ShownAt(string path) {
    IntPtr p = Pidl(path); if (p == IntPtr.Zero) return IntPtr.Zero;
    var bytes = new byte[ILGetSize(p)]; Marshal.Copy(p, bytes, 0, bytes.Length); CoTaskMemFree(p);
    var sw = (IShellWindows)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("9BA05972-F6A8-11CF-A442-00A0C90A8F39")));
    object loc = bytes, root = null; int hwnd = 0;
    try { sw.FindWindowSW(ref loc, ref root, 1, out hwnd, 0); } catch {} finally { Marshal.ReleaseComObject(sw); }
    return (IntPtr)hwnd;
  }
  // "Show in folder" as programs ask it: SHOpenFolderAndSelectItems on `names` in folder `dir`; the HRESULT.
  public static int ShowItems(string dir, string[] names) {
    IntPtr folder = Pidl(dir); var full = new IntPtr[names.Length]; var kids = new IntPtr[names.Length];
    for (int i = 0; i < names.Length; i++) { full[i] = Pidl(System.IO.Path.Combine(dir, names[i])); kids[i] = ILFindLastID(full[i]); }
    int hr = SHOpenFolderAndSelectItems(folder, (uint)kids.Length, kids, 0);
    CoTaskMemFree(folder); foreach (var f in full) CoTaskMemFree(f);
    return hr;
  }
}
'@

# Window rects in physical pixels, like the app's own layout.
$null = [W]::SetProcessDPIAware()
if (-not (Test-Path $Exe)) { Write-Output "FAIL startup exe missing: $Exe"; exit 1 }
$Exe = (Resolve-Path $Exe).Path
# %TEMP% can be a short name (RUNNER~1 on CI); the app shows and stores long ones, and the checks compare with them.
Add-Type -Namespace RexSmoke -Name Long -MemberDefinition '[DllImport("kernel32.dll", CharSet = CharSet.Unicode)] public static extern int GetLongPathNameW(string path, System.Text.StringBuilder buffer, int size);'
$longTemp = New-Object System.Text.StringBuilder 1024
if ([RexSmoke.Long]::GetLongPathNameW($env:TEMP, $longTemp, 1024) -gt 0) { $env:TEMP = $longTemp.ToString() }
# Every variable this script sets, as found, put back in the finally at the end.
$SavedEnv = @{}
foreach ($n in 'APPDATA', 'LOCALAPPDATA', 'REXPLORER_INSTALL_DIR', 'REXPLORER_REG_BASE', 'REXPLORER_PROGRAMS_DIR', 'REXPLORER_STARTUP_DIR', 'REXPLORER_CRASH_AFTER_MS', 'REXPLORER_TEXT_SCALE', 'REXPLORER_FOLDER_HANDLER') { $SavedEnv[$n] = [Environment]::GetEnvironmentVariable($n) }
$RealLocalAppData = $env:LOCALAPPDATA
# A settings folder for a run: `rexplorer\settings.ini` with language=en, since the checks match English text.
function New-Profile($path) {
  Remove-Item $path -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Path (Join-Path $path 'rexplorer') -Force | Out-Null
  Set-Content -Path (Join-Path $path 'rexplorer\settings.ini') -Value "[general]`r`nlanguage=en`r`n"
}
# Every launch runs on a scratch %APPDATA%: the user's settings and window.txt stay untouched, and the single-instance
# hand-off (one instance per settings folder) never reaches a rexplorer the user has open. A scratch %LOCALAPPDATA%
# takes the crash check's minidump. Each scratch path holds 'rexplorer-smoke-', which the cleanup requires.
$ScratchAppData = Join-Path $env:TEMP "rexplorer-smoke-profile-$PID"
$ScratchLocal = Join-Path $env:TEMP "rexplorer-smoke-local-$PID"
# Any install or register flow a launch reaches writes here, never to the real install folder or HKCU\Software.
$ScratchInstall = Join-Path $env:TEMP "rexplorer-smoke-install-$PID"
$ScratchReg = "Software\rexplorer-test\$PID"
$TestRootExisted = Test-Path 'HKCU:\Software\rexplorer-test'
$script:fails = 0; $script:skips = 0
try {
# The whole run, unindented: the finally at the end restores the environment and removes the scratch state.
New-Profile $ScratchAppData
New-Item -ItemType Directory -Path $ScratchLocal -Force | Out-Null
$env:APPDATA = $ScratchAppData; $env:LOCALAPPDATA = $ScratchLocal
$env:REXPLORER_INSTALL_DIR = Join-Path $ScratchInstall 'app'; $env:REXPLORER_REG_BASE = $ScratchReg
# The Start menu and Startup shortcuts, so the install checks see them made and removed (never the real folders).
$env:REXPLORER_PROGRAMS_DIR = Join-Path $ScratchInstall 'Programs'; $env:REXPLORER_STARTUP_DIR = Join-Path $ScratchInstall 'Startup'
New-Item -ItemType Directory -Path $env:REXPLORER_PROGRAMS_DIR, $env:REXPLORER_STARTUP_DIR -Force | Out-Null
function Out-Check($status, $name, $detail) {
  if ($status -eq 'FAIL') { $script:fails++ } elseif ($status -eq 'SKIP') { $script:skips++ }
  Write-Output ("{0} {1} {2}" -f $status, $name, ($detail -replace '\s+', ' '))
}
# The clipboard's formats as a detached copy (Windows PowerShell runs STA, as the clipboard needs).
# shortcut: formats .NET cannot read back (some private ones) are lost; fine for a test session's clipboard.
function Save-Clipboard {
  $d = New-Object System.Windows.Forms.DataObject
  try {
    $src = [System.Windows.Forms.Clipboard]::GetDataObject()
    if ($src) { foreach ($f in $src.GetFormats($false)) { try { $v = $src.GetData($f, $false); if ($null -ne $v) { $d.SetData($f, $false, $v) } } catch {} } }
  } catch {}
  $d
}
function Restore-Clipboard($d) {
  try { if (@($d.GetFormats()).Count) { [System.Windows.Forms.Clipboard]::SetDataObject($d, $true) } else { [System.Windows.Forms.Clipboard]::Clear() } } catch {}
}
function Start-App($arg) {
  if ($arg) { $p = Start-Process -FilePath $Exe -ArgumentList ('"{0}"' -f $arg) -PassThru } else { $p = Start-Process -FilePath $Exe -PassThru }
  $null = $p.Handle  # cache handle so ExitCode works after exit
  $p
}
function Get-Main($p) {
  for ($i = 0; $i -lt 100; $i++) {
    $p.Refresh(); if ($p.HasExited) { return [IntPtr]::Zero }
    $m = [W]::MainOf([uint32]$p.Id); if ($m -ne [IntPtr]::Zero) { return $m }
    Start-Sleep -Milliseconds 50
  }
  [IntPtr]::Zero
}
function Get-Title($h) {
  $n = [W]::GetWindowTextLength($h); $sb = New-Object System.Text.StringBuilder ($n + 2)
  $null = [W]::GetWindowText($h, $sb, $sb.Capacity); $sb.ToString()
}
function Get-List($m) { [W]::FindWindowEx($m, [IntPtr]::Zero, 'SysListView32', $null) }
function Get-Count($m) {
  $l = Get-List $m; if ($l -eq [IntPtr]::Zero) { return -1 }
  [int][W]::SendMessage($l, 0x1004, [IntPtr]::Zero, [IntPtr]::Zero)
}
function Wait-Until([scriptblock]$cond, $ms) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  while ($sw.ElapsedMilliseconds -lt $ms) { if (& $cond) { return $true }; Start-Sleep -Milliseconds 50 }
  [bool](& $cond)
}
function Set-Foreground($m) {
  for ($i = 0; $i -lt 3; $i++) {
    try { [Microsoft.VisualBasic.Interaction]::AppActivate($script:cur.Id) } catch {}
    $null = [W]::SetForegroundWindow($m); Start-Sleep -Milliseconds 300
    if ([W]::GetForegroundWindow() -eq $m) { return $true }
  }
  $false
}
# PrintWindow of `h` (the window itself, nothing else on screen) as a Bitmap; the caller disposes it.
function Get-WindowBitmap($h) {
  $r = New-Object W+RECT; $null = [W]::GetWindowRect($h, [ref]$r)
  $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $hdc = $g.GetHdc(); $null = [W]::PrintWindow($h, $hdc, 2); $g.ReleaseHdc($hdc); $g.Dispose()  # PW_RENDERFULLCONTENT
  $bmp
}
# `child`'s window rect relative to `parent`'s window rect.
function Get-RelativeRect($child, $parent) {
  $c = New-Object W+RECT; $p = New-Object W+RECT
  $null = [W]::GetWindowRect($child, [ref]$c); $null = [W]::GetWindowRect($parent, [ref]$p)
  @{ L = $c.L - $p.L; T = $c.T - $p.T; R = $c.R - $p.L; B = $c.B - $p.T }
}
function Stop-App($p) { if ($p) { try { if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit(2000) | Out-Null } } catch {} } }
function Get-Explorers { $r = @{}; foreach ($w in (New-Object -ComObject Shell.Application).Windows()) { try { $r[[int64]$w.HWND] = $w } catch {} }; $r }
# Explorer windows new since `before` that show `path`, a folder this script created: no other window is ours to close.
# Compared by the folder's own name, unique to this run ($PID), since %TEMP% may be spelled with 8.3 names.
function Get-NewExplorersAt($before, $path) {
  $leaf = Split-Path $path.TrimEnd('\') -Leaf
  @((Get-Explorers).GetEnumerator() | Where-Object { -not $before.ContainsKey($_.Key) -and $(try { (Split-Path $_.Value.Document.Folder.Self.Path.TrimEnd('\') -Leaf) -eq $leaf } catch { $false }) })
}
function Close-NewExplorers($before, $path) { foreach ($k in (Get-NewExplorersAt $before $path)) { try { $k.Value.Quit() } catch {} } }

# The checks that need an interactive desktop someone could be using, with why; -Hosted skips them.
$DesktopOnly = @{
  'perf'            = 'a time budget for a known machine (scripts\bench-results.md), not a shared runner'
  'handoff'         = 'a time budget for a known machine, not a shared runner'
  'explorer-hotkey' = "opens a window in the user's Explorer shell"
  'share'           = 'takes the foreground and needs the shell''s share sheet'
  'dnd'             = 'real mouse input over the foreground window'
  'views-tip'       = 'moves the real pointer over the foreground window'
  'desktop-send-to-zip' = "needs the session's Explorer desktop"
}
if ($env:REXPLORER_HEADLESS) {
  $Hosted = $true
  foreach ($n in 'show-in-folder', 'show-in-folder-folded', 'show-in-folder-filtered') { $DesktopOnly[$n] = "the shell's window list holds only windows of the normal desktop" }
}
# Runs one check: $body returns @(status, detail). Process in $script:cur is always killed.
function Run-Check($name, [scriptblock]$body) {
  if ($Only -and $name -notmatch $Only) { return }
  if ($Hosted -and $DesktopOnly.ContainsKey($name)) { Out-Check 'SKIP' $name "-Hosted: $($DesktopOnly[$name])"; return }
  $script:cur = $null
  try { $r = & $body; Out-Check $r[0] $name $r[1] }
  catch { Out-Check 'FAIL' $name ("exception: " + $_.Exception.Message) }
  finally { Stop-App $script:cur }
}
function Launch($arg) {
  $script:cur = Start-App $arg
  $script:main = Get-Main $script:cur
  $script:main -ne [IntPtr]::Zero
}

# Launches with APPDATA pointed at a fresh scratch folder: a first run on profile defaults (settings.ini holds only
# language=en), real settings untouched. %LOCALAPPDATA% stays the run's scratch one.
function Launch-Fresh($arg) {
  $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
  New-Profile $script:fake
  $appdata = $env:APPDATA
  try { $env:APPDATA = $script:fake; Launch $arg } finally { $env:APPDATA = $appdata }
}
function Remove-Fresh { Stop-App $script:cur; Start-Sleep -Milliseconds 200; Remove-Item $script:fake -Recurse -Force -ErrorAction SilentlyContinue }
# Like Launch-Fresh, with a raw argument string (several arguments).
function Launch-FreshArgs($argline) {
  $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
  New-Profile $script:fake
  $appdata = $env:APPDATA
  try {
    $env:APPDATA = $script:fake
    $script:cur = Start-Process -FilePath $Exe -ArgumentList $argline -PassThru; $null = $script:cur.Handle
    $script:main = Get-Main $script:cur
  } finally { $env:APPDATA = $appdata }
  $script:main -ne [IntPtr]::Zero
}
# Sidebar rows: WM_APP+0x41 puts row i's target in the sidebar's window text (-1 past the last row), WM_APP+0x40
# answers row i's client top. Rows fill in from a worker thread.
# [NullString]: PowerShell passes $null to a string parameter as "", which only matches windows without text.
function Get-Sidebar { [W]::FindWindowEx($script:main, [IntPtr]::Zero, 'RexSidebar', [NullString]::Value) }
function Get-RowTargets($sb) {
  $out = @()
  for ($i = 0; $i -lt 200; $i++) { if ([int][W]::SendMessage($sb, 0x8041, [IntPtr]$i, [IntPtr]::Zero) -lt 0) { break }; $out += (Get-Title $sb) }
  , $out
}
# Index of the first row whose target is $target (case-insensitive), waiting up to $ms for it; -1 if none.
function Find-Row($sb, $target, $ms) {
  $script:rowIndex = -1
  $null = Wait-Until { $t = Get-RowTargets $sb; for ($i = 0; $i -lt $t.Count; $i++) { if ($t[$i] -eq $target) { $script:rowIndex = $i; return $true } }; $false } $ms
  $script:rowIndex
}
# Posts a click (or, with -Right, a right-click) in the middle of sidebar row $i.
function Click-Row($sb, $i, [switch]$Right) {
  $top = [int][W]::SendMessage($sb, 0x8040, [IntPtr]$i, [IntPtr]::Zero)
  $at = [IntPtr]((($top + 10) -shl 16) -bor [int]([W]::Width($sb) / 2))
  if ($Right) { $null = [W]::PostMessage($sb, 0x205, [IntPtr]::Zero, $at) }
  else { $null = [W]::PostMessage($sb, 0x201, [IntPtr]1, $at); $null = [W]::PostMessage($sb, 0x202, [IntPtr]0, $at) }
  $top
}
function Get-Status { Get-Title ([W]::FindWindowEx($script:main, [IntPtr]::Zero, 'RexStatus', [NullString]::Value)) }
$QuickAccess = 'shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}'
function Get-QuickAccess { @((New-Object -ComObject Shell.Application).NameSpace($QuickAccess).Items() | ForEach-Object { $_.Path }) }
# Home's name, or $null where the shell has no Home (the Windows 10 generation, #32). There the app starts at This PC
# (nav.rs fallback_of) and its Home page shows Quick Access, so the checks that start on Home start on that.
$HomeName = try { (New-Object -ComObject Shell.Application).NameSpace('shell:::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}').Self.Name } catch { $null }
$StartName = if ($HomeName) { $HomeName } else { (New-Object -ComObject Shell.Application).NameSpace('shell:MyComputerFolder').Self.Name }
$HomeStart = if ($HomeName) { $null } else { $QuickAccess }

# The command a shortcut sends (main.rs CMD_*), posted as WM_COMMAND: no real keys, no foreground needed.
function Send-Command($cmd) { $null = [W]::PostMessage($script:main, 0x111, [IntPtr]$cmd, [IntPtr]::Zero); 'WM_COMMAND' }
# Ctrl+L, the path into the address Edit (ID_ADDR 100) and Enter, as the commands they send.
function Go-Address($path) {
  $null = Send-Command 5; Start-Sleep -Milliseconds 300
  $null = [W]::SendText([W]::GetDlgItem($script:main, 100), 0x0C, [IntPtr]::Zero, $path)
  $null = Send-Command 7
}

# perf, preview and search list this folder of 100,000 empty files; made once if missing.
$Bench = Join-Path $env:TEMP 'rexplorer-bench'
if (-not (Test-Path $Bench)) {
  New-Item -ItemType Directory -Path $Bench -Force | Out-Null
  for ($i = 0; $i -lt 100000; $i++) { [IO.File]::WriteAllText((Join-Path $Bench ('file{0:D6}.txt' -f $i)), '') }
}

# Every machine that runs this has the Visual C++ runtime, so only the exe's import names show that it needs it.
Run-Check 'no-vc-runtime' {
  $s = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($Exe))
  $dlls = @([regex]::Matches($s, '(?i)(msvcp|vcruntime|concrt|ucrtbase|api-ms-win-crt)[\w-]*\.dll') | ForEach-Object { $_.Value } | Sort-Object -Unique)
  if ($dlls) { @('FAIL', "the exe needs $($dlls -join ', ')") } else { @('PASS', 'the exe needs no Visual C++ runtime DLL') }
}

Run-Check 'startup' {
  if (-not (Launch $null)) { return @('FAIL', 'no main window within 5 s') }
  # A cold first start lists Home after more than 3 s on a hosted arm64 runner (seen once): waited for.
  Start-Sleep -Seconds 3; $null = Wait-Until { (Get-Count $script:main) -ge 1 } 12000; $script:cur.Refresh()
  $t = Get-Title $script:main; $c = Get-Count $script:main
  if ($script:cur.HasExited) { return @('FAIL', 'process exited') }
  if ($t.EndsWith(' - rexplorer') -and $c -ge 1) { @('PASS', "title='$t' count=$c") } else { @('FAIL', "title='$t' count=$c") }
}

Run-Check 'perf' {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $script:cur = Start-App (Join-Path $env:TEMP 'rexplorer-bench')
  $last = -1; $main = [IntPtr]::Zero
  while ($sw.ElapsedMilliseconds -lt 10000) {
    if ($main -eq [IntPtr]::Zero) { $main = [W]::MainOf([uint32]$script:cur.Id) }
    else { $last = Get-Count $main; if ($last -eq 100000) { break } }
    Start-Sleep -Milliseconds 50
  }
  $ms = $sw.ElapsedMilliseconds
  if ($last -ne 100000) { return @('FAIL', "count never reached 100000, last=$last") }
  if ($ms -lt 2500) { @('PASS', "${ms} ms") } else { @('FAIL', "${ms} ms (limit 2500)") }
}

Run-Check 'columns' {
  if (-not (Launch 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
  $ok = Wait-Until { (Get-Count $script:main) -ge 1 } 3000
  $hdr = [W]::FindWindowEx((Get-List $script:main), [IntPtr]::Zero, 'SysHeader32', $null)
  $h = if ($hdr -eq [IntPtr]::Zero) { -1 } else { [int][W]::SendMessage($hdr, 0x1200, [IntPtr]::Zero, [IntPtr]::Zero) }
  $c = Get-Count $script:main
  if ($ok -and $h -ge 4) { @('PASS', "columns=$h count=$c") } else { @('FAIL', "columns=$h count=$c") }
}

Run-Check 'keyboard-nav' {
  if (-not (Launch 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
  Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
  $orig = Get-Title $script:main
  # Backspace and Alt+Left, as the commands they send (CMD_UP, CMD_BACK).
  $null = Send-Command 3
  $a = Wait-Until { (Get-Title $script:main) -ne $orig } 2000
  $up = Get-Title $script:main
  $null = Send-Command 1
  $b = Wait-Until { (Get-Title $script:main) -eq $orig } 2000
  if ($a -and $b) { @('PASS', "'$orig' -> up '$up' -> back") }
  else { @('FAIL', "A(up)=$a B(back)=$b orig='$orig' now='$(Get-Title $script:main)'") }
}

Run-Check 'address-nav' {
  if (-not (Launch 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
  Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
  $orig = Get-Title $script:main
  # The address Edit stays hidden behind the breadcrumb until Ctrl+L.
  Go-Address 'C:\Users'
  $ok = Wait-Until { (Get-Title $script:main) -ne $orig -and (Get-Count $script:main) -ge 1 } 2000
  $t = Get-Title $script:main; $c = Get-Count $script:main
  if ($ok) { @('PASS', "Ctrl+L, 'C:\Users', Enter: '$orig' -> '$t' count=$c") }
  else { @('FAIL', "title='$t' count=$c") }
}

Run-Check 'live-update' {
  $dir = Join-Path $env:TEMP "rexplorer-smoke-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  try {
    if (-not (Launch $dir)) { return @('FAIL', 'no main window within 5 s') }
    Start-Sleep -Seconds 2; $c0 = Get-Count $script:main
    if ($c0 -ne 0) { return @('FAIL', "initial count=$c0, expected 0") }
    Set-Content -Path (Join-Path $dir 'a.txt') -Value 'x'
    $ok = Wait-Until { (Get-Count $script:main) -eq 1 } 2000
    $c1 = Get-Count $script:main
    if ($ok) { @('PASS', "count 0 -> $c1") } else { @('FAIL', "count after create=$c1") }
  } finally { Stop-App $script:cur; Start-Sleep -Milliseconds 200; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'fallback-embedded' {
  # A name that does not resolve: an error box and no Explorer window (folders that exist but cannot be
  # listed open in the embedded Explorer view instead of explorer.exe).
  $before = Get-Explorers
  try {
    if (-not (Launch-Fresh 'shell:::{11111111-2222-3333-4444-555555555555}')) { return @('FAIL', 'no main window within 5 s') }
    Start-Sleep -Seconds 3; $script:cur.Refresh()
    $alive = -not $script:cur.HasExited
    $newExp = @((Get-Explorers).Keys | Where-Object { -not $before.ContainsKey($_) }).Count
    $dlg = [W]::FindOfProcess([uint32]$script:cur.Id, '#32770')
    if ($dlg -ne [IntPtr]::Zero) { $null = [W]::PostMessage($dlg, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
    $d = "explorer windows new=$newExp; rexplorer dialog appeared=$($dlg -ne [IntPtr]::Zero)"
    if ($alive -and $newExp -eq 0) { @('PASS', "alive after 3 s; $d") } else { @('FAIL', "alive=$alive; $d") }
  } finally { Remove-Fresh }
}

Run-Check 'explorer-hotkey' {
  # A folder of its own, so the Explorer window it opens is known to be this check's.
  $dir = Join-Path $env:TEMP "rexplorer-smoke-hotkey-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  $before = Get-Explorers
  try {
    if (-not (Launch $dir)) { return @('FAIL', 'no main window within 5 s') }
    Start-Sleep -Milliseconds 500
    # Ctrl+Shift+E, as the command it sends (CMD_EXPLORER).
    $null = Send-Command 6
    $ok = Wait-Until { @(Get-NewExplorersAt $before $dir).Count -gt 0 } 4000
  } finally { Close-NewExplorers $before $dir; Stop-App $script:cur; Start-Sleep -Milliseconds 200; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
  if ($ok) { @('PASS', "Ctrl+Shift+E opened an Explorer window on $dir") }
  else { @('FAIL', "no new Explorer window on $dir within 4 s") }
}

Run-Check 'tabs' {
  if (-not (Launch 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
  Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
  $orig = Get-Title $script:main; $c0 = Get-Count $script:main
  $strip = [W]::FindWindowEx($script:main, [IntPtr]::Zero, 'RexTabs', $null)
  if ($strip -eq [IntPtr]::Zero) { return @('FAIL', 'no RexTabs child window') }
  # Ctrl+T (CMD_NEW_TAB) opens the start place (Home on a scratch profile; its name is localized: ask the shell), not a copy.
  $want = $StartName
  $null = Send-Command 10
  Start-Sleep -Milliseconds 300
  $ok = Wait-Until { (Get-Title $script:main) -eq "$want - rexplorer" -and (Get-Count $script:main) -gt 0 } 2000
  $t = Get-Title $script:main; $c = Get-Count $script:main
  $alive = -not $script:cur.HasExited
  if ($alive -and $ok) { @('PASS', "RexTabs present; after Ctrl+T title '$orig' -> '$t' (want '$want - rexplorer') count=$c") }
  else { @('FAIL', "alive=$alive title '$orig' -> '$t' count $c0 -> $c") }
}

Run-Check 'tabs-win-e-window' {
  # A launch that names no place (Win+E, the taskbar icon, Start) while a window is open: a tab there by default, a
  # window of its own with "Open Win+E in a new window". A folder named on the command line stays a tab either way.
  $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
  $out = @(); $ok = $true
  foreach ($on in 'false', 'true') {
    New-Profile $script:fake
    Set-Content -Path (Join-Path $script:fake 'rexplorer\settings.ini') -Value "[general]`r`nprofile=default`r`nlanguage=en`r`n[profile default]`r`nwin_e_window=$on`r`n"
    $appdata = $env:APPDATA; $bare = $null; $named = $null
    try {
      $env:APPDATA = $script:fake
      if (-not (Launch $env:TEMP)) { return @('FAIL', "on=${on}: no first window within 5 s") }
      $null = Wait-Until { (Get-Title $script:main) -ne '' } 3000
      $bare = Start-Process -FilePath $Exe -PassThru; $null = $bare.Handle
      $bareGone = $bare.WaitForExit(5000)
      $bareWindow = (-not $bareGone) -and (Get-Main $bare) -ne [IntPtr]::Zero
      $named = Start-Process -FilePath $Exe -ArgumentList ('"{0}"' -f $env:TEMP) -PassThru; $null = $named.Handle
      $namedGone = $named.WaitForExit(5000)
    } finally { $env:APPDATA = $appdata; Stop-App $bare; Stop-App $named; Stop-App $script:cur }
    $out += "win_e_window=${on}: no place handed off=$bareGone own window=$bareWindow; a folder handed off=$namedGone"
    if ($on -eq 'false') { $ok = $ok -and $bareGone -and $namedGone } else { $ok = $ok -and $bareWindow -and $namedGone }
  }
  Start-Sleep -Milliseconds 200; Remove-Item $script:fake -Recurse -Force -ErrorAction SilentlyContinue
  if ($ok) { @('PASS', ($out -join '; ')) } else { @('FAIL', ($out -join '; ')) }
}

Run-Check 'single-instance' {
  if (-not (Launch 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
  Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
  $orig = Get-Title $script:main
  $second = Start-App 'C:\Users'
  try {
    $exited = $second.WaitForExit(3000)
    $script:cur.Refresh(); $alive = -not $script:cur.HasExited
    # While the new tab loads its title is the typed path; once loaded, the shell's name for it.
    $changed = Wait-Until { $n = Get-Title $script:main; $n -ne $orig -and $n -ne 'C:\Users - rexplorer' -and $n -ne 'rexplorer' } 3000
    $t = Get-Title $script:main
    if ($exited -and $alive -and $changed) { @('PASS', "second exited, first alive, title '$orig' -> '$t' (new tab)") }
    else { @('FAIL', "second exited=$exited first alive=$alive title '$orig' -> '$t'") }
  } finally { Stop-App $second }
}

Run-Check 'theme' {
  # A first run: point APPDATA at an empty folder so the real settings are untouched.
  $appdata = $env:APPDATA
  $fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
  Remove-Item $fake -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Path $fake -Force | Out-Null
  $dir = Join-Path $fake 'rexplorer'
  try {
    $env:APPDATA = $fake
    if (-not (Launch 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    $env:APPDATA = $appdata
    Start-Sleep -Seconds 1
    $missing = @('settings.ini', 'themes\dark.ini', 'themes\light.ini', 'icons\default\folder.png') | Where-Object { -not (Test-Path (Join-Path $dir $_)) }
    $null = [W]::PostMessage($script:main, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
    if (-not $script:cur.WaitForExit(3000)) { return @('FAIL', 'did not exit within 3 s of WM_CLOSE') }
    $win = Test-Path (Join-Path $dir 'window.txt'); $ses = Test-Path (Join-Path $dir 'session.txt')
    if (@($missing).Count -eq 0 -and $win -and $ses) { @('PASS', 'first run wrote settings.ini, themes\dark.ini, themes\light.ini, icons\default\*.png; exit wrote window.txt, session.txt') }
    else { @('FAIL', "missing=$($missing -join ',') window.txt=$win session.txt=$ses") }
  } finally { $env:APPDATA = $appdata; Stop-App $script:cur; Remove-Item $fake -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'cli-help' {
  $script:cur = Start-Process -FilePath $Exe -ArgumentList '--help' -PassThru
  $null = $script:cur.Handle
  $script:dlg = [IntPtr]::Zero
  Wait-Until { $script:dlg = [W]::FindOfProcess([uint32]$script:cur.Id, '#32770'); $script:dlg -ne [IntPtr]::Zero } 3000 | Out-Null
  if ($script:dlg -eq [IntPtr]::Zero) { return @('FAIL', 'no #32770 dialog within 3 s') }
  $title = Get-Title $script:dlg
  $null = [W]::PostMessage($script:dlg, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  if ($script:cur.WaitForExit(3000)) { @('PASS', "dialog '$title' shown; process exited after it closed") }
  else { @('FAIL', "dialog '$title' shown; process still running 3 s after closing it") }
}

Run-Check 'placement' {
  $f = Join-Path $env:APPDATA 'rexplorer\window.txt'
  $prev = if (Test-Path $f) { (Get-Item $f).LastWriteTimeUtc } else { [datetime]::MinValue }
  if (-not (Launch 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
  Start-Sleep -Seconds 2
  $null = [W]::PostMessage($script:main, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  if (-not $script:cur.WaitForExit(3000)) { return @('FAIL', 'did not exit within 3 s of WM_CLOSE') }
  $code = $script:cur.ExitCode
  if (-not (Test-Path $f)) { return @('FAIL', "exit=$code, window.txt missing") }
  $raw = (Get-Content $f -Raw).Trim()
  $tok = @($raw -split '[\s,;]+' | Where-Object { $_ })
  $fresh = (Get-Item $f).LastWriteTimeUtc -gt $prev
  $good = ($tok.Count -eq 5) -and (@($tok | Where-Object { $_ -notmatch '^-?\d+$' }).Count -eq 0)
  if ($code -eq 0 -and $good -and $fresh) { @('PASS', "exit=0 window.txt='$raw'") }
  else { @('FAIL', "exit=$code ints=$($tok.Count) wellformed=$good freshly written=$fresh content='$raw'") }
}
Run-Check 'tree' {
  try {
    if (-not (Launch-Fresh 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
    # More > Folder tree (command 30) shows the tree right of the sidebar.
    $null = [W]::PostMessage($script:main, 0x111, [IntPtr]30, [IntPtr]::Zero)
    # The control creates its inner SysTreeView32 a moment after itself.
    $found = Wait-Until { $script:nstc = [W]::FindDescendant($script:main, 'NamespaceTreeControl'); $script:nstc -ne [IntPtr]::Zero -and [W]::FindDescendant($script:main, 'SysTreeView32') -ne [IntPtr]::Zero } 3000
    $tv = [W]::FindDescendant($script:main, 'SysTreeView32')
    if (-not $found -or $tv -eq [IntPtr]::Zero) { return @('FAIL', "NamespaceTreeControl found=$found SysTreeView32=$($tv -ne [IntPtr]::Zero)") }
    # Drag the splitter right of the tree 100 px with posted mouse messages. The sidebar starts at the client's left
    # edge, so client x = screen x - sidebar's left.
    $list = Get-List $script:main; $side = Get-Sidebar
    # The tree is created once the first listing is on screen, then laid out right of the sidebar.
    Wait-Until { ([W]::Left($script:nstc) - [W]::Left($side)) -gt 100 -and ([W]::Left($list) - [W]::Left($script:nstc)) -gt 100 } 2000 | Out-Null
    $x0 = [W]::Left($list) - [W]::Left($side); $y = 200
    $lp = { param($x) [IntPtr](($y -shl 16) -bor ($x -band 0xFFFF)) }
    $null = [W]::PostMessage($script:main, 0x201, [IntPtr]1, (& $lp ($x0 - 2)))
    $null = [W]::PostMessage($script:main, 0x200, [IntPtr]1, (& $lp ($x0 + 98)))
    $null = [W]::PostMessage($script:main, 0x202, [IntPtr]0, (& $lp ($x0 + 98)))
    Start-Sleep -Milliseconds 300
    $moved = ([W]::Left($list) - [W]::Left($side)) - $x0
    # Ctrl+B hides only the sidebar; More > Folder tree again hides the tree.
    $how = Send-Command 23
    $sideGone = Wait-Until { -not [W]::IsWindowVisible($side) } 2000
    $treeStays = [W]::IsWindowVisible($script:nstc)
    $null = Send-Command 30
    $hidden = Wait-Until { -not [W]::IsWindowVisible($script:nstc) } 2000
    $drop = [W]::GetProp($list, 'OleDropTargetInterface') -ne [IntPtr]::Zero
    $d = "More > Folder tree showed it beside the sidebar; splitter drag moved the list $moved px; Ctrl+B ($how) hid the sidebar=$sideGone and left the tree=$treeStays; More > Folder tree hid it=$hidden; list drop target registered=$drop"
    if ($moved -ge 90 -and $moved -le 115 -and $sideGone -and $treeStays -and $hidden -and $drop) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'preview' {
  $bench = (Join-Path $env:TEMP 'rexplorer-bench')
  $first = Join-Path $bench 'file000000.txt'
  # The bench files are empty; the first one gets a line so the preview has something to show.
  if ((Get-Item $first).Length -eq 0) { Set-Content -Path $first -Value 'rexplorer preview smoke' }
  try {
    if (-not (Launch-Fresh $bench)) { return @('FAIL', 'no main window within 5 s') }
    if (-not (Wait-Until { (Get-Count $script:main) -eq 100000 } 5000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    $how = Send-Command 24
    $pane = [W]::FindWindowEx($script:main, [IntPtr]::Zero, 'RexPreview', $null)
    $shown = Wait-Until { $pane -ne [IntPtr]::Zero -and [W]::IsWindowVisible($pane) } 2000
    if (-not $shown) { return @('FAIL', "Alt+P ($how): RexPreview present=$($pane -ne [IntPtr]::Zero) visible=$shown") }
    # Home selects file000000.txt; the pane updates 150 ms after the selection settles.
    $null = [W]::PostMessage((Get-List $script:main), 0x100, [IntPtr]0x24, [IntPtr]::Zero)
    $edit = [W]::FindWindowEx($pane, [IntPtr]::Zero, 'Edit', $null)
    $ok = Wait-Until { [int][W]::SendMessage($edit, 0x0E, [IntPtr]::Zero, [IntPtr]::Zero) -gt 0 } 3000
    $n = [int][W]::SendMessage($edit, 0x0E, [IntPtr]::Zero, [IntPtr]::Zero)
    if ($ok) { @('PASS', "Alt+P ($how) showed RexPreview; file000000.txt previewed, Edit holds $n chars") }
    else { @('FAIL', "Alt+P ($how) showed RexPreview; Edit text length=$n after selecting file000000.txt") }
  } finally { Remove-Fresh }
}

Run-Check 'home-preview' {
  # The preview pane on Home with a row selected in the list behind it: a Home entry with no detail line crashed the
  # window (an empty string handed to DrawTextW, 2026-11-11).
  try {
    if (-not (Launch-Fresh $HomeStart)) { return @('FAIL', 'no main window within 5 s') }
    Start-Sleep -Milliseconds 1500
    $how = Send-Command 24
    foreach ($k in 0x24, 0x28, 0x28) { $null = [W]::PostMessage((Get-List $script:main), 0x100, [IntPtr]$k, [IntPtr]::Zero); Start-Sleep -Milliseconds 300 }
    Start-Sleep -Milliseconds 1500; $script:cur.Refresh()
    if ($script:cur.HasExited) {
      # Its crash handler started a --recover copy: that one is this check's too.
      Get-CimInstance Win32_Process -Filter "ParentProcessId=$($script:cur.Id)" | Where-Object { $_.ExecutablePath -eq $Exe } | ForEach-Object { Stop-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }
      return @('FAIL', ('Alt+P ({0}) and Home, Down, Down on Home: the process exited with 0x{1:X}' -f $how, $script:cur.ExitCode))
    }
    @('PASS', "Alt+P ($how) and Home, Down, Down on Home: alive after 2 s")
  } finally { Remove-Fresh }
}

Run-Check 'views' {
  try {
    if (-not (Launch-Fresh 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
    $list = Get-List $script:main
    $view = { [int][W]::SendMessage($list, 0x108F, [IntPtr]::Zero, [IntPtr]::Zero) }  # LVM_GETVIEW
    $v0 = & $view
    $how = Send-Command 26
    $icon = Wait-Until { (& $view) -eq 0 } 2000
    $ini = Get-Content (Join-Path $script:fake 'rexplorer\settings.ini') -Raw
    $saved = $ini -match '(?m)^view=icons\s*$'
    $null = Send-Command 25
    $details = Wait-Until { (& $view) -eq 1 } 2000
    $d = "LVM_GETVIEW $v0 -> Ctrl+Shift+2 ($how) icon=$icon (profile view=icons saved=$saved) -> Ctrl+Shift+6 details=$details"
    if ($v0 -eq 1 -and $icon -and $saved -and $details) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'archive' {
  $dir = Join-Path $env:TEMP "rexplorer-smoke-rar-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  $rar = Join-Path $dir 'smoke.rar'
  [IO.File]::WriteAllBytes($rar, [W]::Rar5())
  try {
    if (-not (Launch-Fresh $rar)) { return @('FAIL', 'no main window within 5 s') }
    $ok = Wait-Until { (Get-Title $script:main) -like '*smoke.rar*' -and (Get-Count $script:main) -eq 1 } 4000
    $t0 = Get-Title $script:main; $c0 = Get-Count $script:main
    if (-not $ok) { return @('FAIL', "title='$t0' count=$c0") }
    # Home + Enter opens the archive's 'docs' directory; Backspace returns to the archive root.
    $list = Get-List $script:main
    $null = [W]::PostMessage($list, 0x100, [IntPtr]0x24, [IntPtr]::Zero)
    $null = [W]::PostMessage($list, 0x100, [IntPtr]0x0D, [IntPtr]::Zero)
    $in = Wait-Until { (Get-Title $script:main) -like 'docs*' -and (Get-Count $script:main) -eq 1 } 2000
    $t1 = Get-Title $script:main
    $null = [W]::PostMessage($list, 0x100, [IntPtr]0x08, [IntPtr]::Zero)
    $out = Wait-Until { (Get-Title $script:main) -like '*smoke.rar*' } 2000
    $d = "'$t0' count=$c0; Enter -> '$t1' ($in); Backspace -> '$(Get-Title $script:main)' ($out)"
    if ($in -and $out) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'search' {
  $bench = (Join-Path $env:TEMP 'rexplorer-bench')
  try {
    if (-not (Launch-Fresh $bench)) { return @('FAIL', 'no main window within 5 s') }
    if (-not (Wait-Until { (Get-Count $script:main) -eq 100000 } 5000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    $box = [W]::VisibleEdit($script:main)
    if ($box -eq [IntPtr]::Zero) { return @('FAIL', 'no visible search Edit') }
    $null = [W]::SendText($box, 0x0C, [IntPtr]::Zero, 'file00012')
    $null = [W]::PostMessage($box, 0x100, [IntPtr]0x0D, [IntPtr]::Zero)
    Start-Sleep -Seconds 3
    $t = Get-Title $script:main; $c = Get-Count $script:main
    $d = "WM_SETTEXT 'file00012' + Enter: title='$t' count=$c"
    if ($t.StartsWith('Search') -and $c -ge 1 -and $c -le 100000) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'search-cli' {
  $bench = (Join-Path $env:TEMP 'rexplorer-bench')
  try {
    if (-not (Launch-FreshArgs "--search file00012 `"$bench`"")) { return @('FAIL', 'no main window within 5 s') }
    $ok = Wait-Until { (Get-Title $script:main).StartsWith('Search') -and (Get-Count $script:main) -ge 1 } 5000
    $d = "--search file00012: title='$(Get-Title $script:main)' count=$(Get-Count $script:main)"
    if ($ok) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'look' {
  try {
    if (-not (Launch-Fresh 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
    $sb = [W]::FindWindowEx($script:main, [IntPtr]::Zero, 'RexSidebar', $null)
    if ($sb -eq [IntPtr]::Zero -or -not [W]::IsWindowVisible($sb)) { return @('FAIL', "RexSidebar present=$($sb -ne [IntPtr]::Zero), visible=false") }
    # The list card's corners are painted in the frame color (no window region): its corner pixels match the frame
    # beside the card, the card's inside differs.
    $lr = Get-RelativeRect (Get-List $script:main) $script:main
    $bmp = Get-WindowBitmap $script:main
    $px = { param($x, $y) '{0:X6}' -f ($bmp.GetPixel($x, $y).ToArgb() -band 0xFFFFFF) }
    $frame = & $px ($lr.L - 3) ($lr.T + 40); $tl = & $px $lr.L $lr.T; $br = & $px ($lr.R - 1) ($lr.B - 1); $inside = & $px ($lr.L + 40) ($lr.T + 40)
    $bmp.Dispose()
    $rgn = "corners TL=$tl BR=$br frame=$frame inside=$inside"
    $round = $tl -eq $frame -and $br -eq $frame -and $inside -ne $frame
    # Favorites come from Quick Access, which pins Downloads by default.
    $dl = (New-Object -ComObject Shell.Application).NameSpace('shell:Downloads').Self
    $i = Find-Row $sb $dl.Path 5000
    if ($i -lt 0) { return @('FAIL', "list $rgn; no sidebar row for $($dl.Path) after 5 s") }
    $want = $dl.Name
    $top = Click-Row $sb $i
    $went = Wait-Until { (Get-Title $script:main) -eq "$want - rexplorer" } 3000
    $t = Get-Title $script:main
    $how = Send-Command 23
    $hidden = Wait-Until { -not [W]::IsWindowVisible($sb) } 2000
    $d = "RexSidebar shown; list $rgn; click on Downloads row $i (y=$top) -> '$t' (want '$want'); Ctrl+B ($how) hid the sidebar=$hidden"
    if ($round -and $went -and $hidden) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'home' {
  $homeId = '::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}'
  try {
    # A first run without folders starts at Home (its name is localized: ask the shell).
    if (-not (Launch-Fresh $null)) { return @('FAIL', 'no main window within 5 s') }
    $want = $StartName
    $ok = Wait-Until { (Get-Title $script:main) -eq "$want - rexplorer" -and (Get-Count $script:main) -gt 0 } 3000
    $t = Get-Title $script:main; $c = Get-Count $script:main
    $sb = Get-Sidebar
    $null = Wait-Until { [int][W]::SendMessage($sb, 0x8041, [IntPtr]0, [IntPtr]::Zero) -ge 0 } 5000
    $first = Get-Title $sb
    $d = "title='$t' (want '$want - rexplorer') count=$c; first sidebar row target='$first'"
    # Home is the first sidebar row exactly where the shell has a Home.
    if ($ok -and $first -and (($first -eq $homeId) -eq [bool]$HomeName)) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'sidebar-shell' {
  $bin = '::{645FF040-5081-101B-9F08-00AA002F954E}'
  try {
    if (-not (Launch-Fresh 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    $sb = Get-Sidebar
    $c = Find-Row $sb 'C:\' 5000
    $t = Get-RowTargets $sb
    $b = [array]::IndexOf([string[]]$t, $bin)
    # Favorites (Quick Access) come before This PC; This PC's own row heads its drives, and a click opens it.
    $pc = [array]::IndexOf([string[]]$t, '::{20D04FE0-3AEA-1069-A2D8-08002B30309D}')
    $want = (New-Object -ComObject Shell.Application).NameSpace('shell:MyComputerFolder').Self.Name
    if ($pc -ge 0) { $null = Click-Row $sb $pc }
    $opened = ($pc -ge 0) -and (Wait-Until { (Get-Title $script:main) -eq "$want - rexplorer" -and (Get-Count $script:main) -gt 0 } 5000)
    $d = "Recycle Bin row=$b, This PC row=$pc (click opened '$want'=$opened), C:\ row=$c, $($t.Count) rows"
    if ($b -gt 0 -and $pc -gt $b -and $c -gt $pc -and $opened) { @('PASS', $d) } else { @('FAIL', "$d; targets: $($t -join ' | ')") }
  } finally { Remove-Fresh }
}

Run-Check 'loading' {
  $red = '::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}'
  try {
    if (-not (Launch-Fresh 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
    $sb = Get-Sidebar
    $i = Find-Row $sb $red 5000
    if ($i -lt 0) { return @('FAIL', 'no Network row in the sidebar after 5 s') }
    $want = (New-Object -ComObject Shell.Application).NameSpace("shell:$red").Self.Name
    $null = Click-Row $sb $i
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $seen = $false; $t = ''; $st = ''
    while ($sw.ElapsedMilliseconds -lt 150) {
      $t = Get-Title $script:main; $st = Get-Status
      if ($t -eq "$want - rexplorer" -and $st -like '*Loading*') { $seen = $true; break }
      Start-Sleep -Milliseconds 5
    }
    $ms = $sw.ElapsedMilliseconds
    # Past 120 ms the list is emptied for the skeleton while the status still says Loading.
    $skeleton = Wait-Until { (Get-Count $script:main) -eq 0 -and (Get-Status) -like '*Loading*' } 600
    $d = "click on Network row $i -> title='$t' status='$st' after $ms ms; list emptied for the skeleton=$skeleton"
    if ($seen) { @('PASS', $d) }
    elseif ($t -eq "$want - rexplorer") { @('SKIP', "enumeration finished first: $d") }
    else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'pin' {
  # Quick Access is the user's own store (the shell ignores the scratch %APPDATA%).
  if (-not $UserState) { return @('SKIP', "changes this user's Quick Access; run with -UserState") }
  $dir = Join-Path $env:TEMP "rexplorer-smoke-pin-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  try {
    if (-not (Launch-FreshArgs "--select `"$dir`"")) { return @('FAIL', 'no main window within 5 s') }
    $selected = Wait-Until { [int][W]::SendMessage((Get-List $script:main), 0x1032, [IntPtr]::Zero, [IntPtr]::Zero) -ge 1 } 4000
    if (-not $selected) { return @('FAIL', "--select did not select $dir") }
    $how = Send-Command 40
    $pinned = Wait-Until { (Get-QuickAccess) -contains $dir } 4000
    if (-not $pinned) { return @('FAIL', "Ctrl+D ($how): $dir not in Quick Access") }
    # Unpin through the sidebar: right-click the folder's Favorites row; Down four times (the separators are skipped) lands on its own entry
    # after Open, Open in new tab and Open in new window.
    $sb = Get-Sidebar
    $i = Find-Row $sb $dir 4000
    if ($i -lt 0) { return @('FAIL', "Ctrl+D ($how) pinned it, but no sidebar row for it after 4 s") }
    $null = Click-Row $sb $i -Right
    $script:menu = [IntPtr]::Zero
    $null = Wait-Until { $script:menu = [W]::FindOfProcess([uint32]$script:cur.Id, '#32768'); $script:menu -ne [IntPtr]::Zero } 2000
    if ($script:menu -eq [IntPtr]::Zero) { return @('FAIL', "pinned; right-click on row $i showed no popup menu") }
    foreach ($k in 1..4) { $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x28, [IntPtr]::Zero) }
    $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x0D, [IntPtr]::Zero)
    $gone = Wait-Until { -not ((Get-QuickAccess) -contains $dir) } 4000
    $d = "Ctrl+D ($how) pinned $dir (in Quick Access, sidebar row $i); its Unpin from Home removed it=$gone"
    if ($gone) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally {
    # Leave Quick Access as found, whatever happened above.
    foreach ($it in (New-Object -ComObject Shell.Application).NameSpace($QuickAccess).Items()) { if ($it.Path -eq $dir) { try { $it.InvokeVerb('unpinfromhome') } catch {} } }
    Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
  }
}

# The command bar is the RexToolbar that has a Cut button (command 42). WM_APP+0x44 answers a button's state
# (-1 none, 1 enabled, +2 checked), WM_APP+0x45 its center x.
function Get-CmdBar { [W]::ChildAnswering($script:main, 'RexToolbar', 0x8044, 42) }
function Get-ButtonState($bar, $cmd) { [int][W]::SendMessage($bar, 0x8044, [IntPtr]$cmd, [IntPtr]::Zero) }
function Click-Button($bar, $cmd) {
  $x = [int][W]::SendMessage($bar, 0x8045, [IntPtr]$cmd, [IntPtr]::Zero)
  $r = New-Object W+RECT; $null = [W]::GetClientRect($bar, [ref]$r)
  $at = [IntPtr]((([int]($r.B / 2)) -shl 16) -bor $x)
  $null = [W]::PostMessage($bar, 0x201, [IntPtr]1, $at); $null = [W]::PostMessage($bar, 0x202, [IntPtr]0, $at)
}

Run-Check 'commandbar' {
  $dir = Join-Path $env:TEMP "rexplorer-smoke-cmd-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  Set-Content -Path (Join-Path $dir 'file000000.txt') -Value 'x'
  # Copy puts the file on the clipboard: put back what was there.
  $clip = Save-Clipboard
  try {
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window within 5 s') }
    if (-not (Wait-Until { (Get-Count $script:main) -eq 1 } 4000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    $bar = Get-CmdBar
    if ($bar -eq [IntPtr]::Zero) { return @('FAIL', 'no RexToolbar with a Cut button') }
    $cut0 = Get-ButtonState $bar 42
    # Home selects file000000.txt; the buttons follow the selection.
    $null = [W]::PostMessage((Get-List $script:main), 0x100, [IntPtr]0x24, [IntPtr]::Zero)
    $on = Wait-Until { @(42, 43, 45, 46 | Where-Object { ((Get-ButtonState $bar $_) -band 1) -eq 0 }).Count -eq 0 } 2000
    Click-Button $bar 43
    $paste = Wait-Until { ((Get-ButtonState $bar 44) -band 1) -eq 1 } 3000
    Click-Button $bar 44
    $copied = Wait-Until { (Get-Count $script:main) -eq 2 } 3000
    $d = "Cut with no selection=$cut0 (0 = disabled); after Home Cut/Copy/Rename/Delete enabled=$on; Copy click -> Paste enabled=$paste; Paste click -> count $(Get-Count $script:main) (want 2)"
    if ($cut0 -eq 0 -and $on -and $paste -and $copied) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Restore-Clipboard $clip; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'home-page' {
  try {
    if (-not (Launch-Fresh $HomeStart)) { return @('FAIL', 'no main window within 5 s') }
    $script:homePage = [IntPtr]::Zero
    $shown = Wait-Until { $script:homePage = [W]::FindWindowEx($script:main, [IntPtr]::Zero, 'RexHome', [NullString]::Value); $script:homePage -ne [IntPtr]::Zero -and [W]::IsWindowVisible($script:homePage) } 4000
    if (-not $shown) { return @('FAIL', "RexHome present=$($script:homePage -ne [IntPtr]::Zero), not visible after 4 s") }
    # WM_APP+0x52: tiles << 16 | rows.
    $n = [int64][W]::SendMessage($script:homePage, 0x8052, [IntPtr]::Zero, [IntPtr]::Zero)
    $tiles = $n -shr 16; $rows = $n -band 0xFFFF
    $listHidden = -not [W]::IsWindowVisible((Get-List $script:main))
    $sb = Get-Sidebar
    $i = Find-Row $sb 'C:\' 5000
    if ($i -lt 0) { return @('FAIL', "tiles=$tiles rows=$rows; no C:\ sidebar row") }
    $null = Click-Row $sb $i
    $back = Wait-Until { -not [W]::IsWindowVisible($script:homePage) -and [W]::IsWindowVisible((Get-List $script:main)) -and (Get-Count $script:main) -gt 0 } 4000
    $d = "RexHome visible with tiles=$tiles rows=$rows, ListView hidden=$listHidden; C:\ row -> list back, RexHome hidden=$back"
    if ($tiles -gt 0 -and $rows -ge 0 -and $listHidden -and $back) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'view-menu' {
  try {
    if (-not (Launch-Fresh 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
    $bar = Get-CmdBar
    if ($bar -eq [IntPtr]::Zero) { return @('FAIL', 'no command bar') }
    Click-Button $bar 48
    $script:menu = [IntPtr]::Zero
    $open = Wait-Until { $script:menu = [W]::FindOfProcess([uint32]$script:cur.Id, '#32768'); $script:menu -ne [IntPtr]::Zero -and [W]::IsWindowVisible($script:menu) } 2000
    if (-not $open) { return @('FAIL', 'View click showed no popup menu') }
    $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x1B, [IntPtr]::Zero)
    $closed = Wait-Until { $m = [W]::FindOfProcess([uint32]$script:cur.Id, '#32768'); $m -eq [IntPtr]::Zero -or -not [W]::IsWindowVisible($m) } 2000
    $alive = -not $script:cur.HasExited
    $d = "View click -> popup menu; Escape closed it=$closed; alive=$alive"
    if ($closed -and $alive) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

# Home's own hooks: WM_APP+0x53 selects the entry named by RexHome's window text (display or parsing name) and
# answers its position (-1 none); WM_APP+0x54 answers a rect packed as four int16 (left, top, right, bottom).
function Get-HomePage { [W]::FindWindowEx($script:main, [IntPtr]::Zero, 'RexHome', [NullString]::Value) }
function Select-HomeNamed($hp, $name) { $null = [W]::SendText($hp, 0x000C, [IntPtr]::Zero, $name); [int][W]::SendMessage($hp, 0x8053, [IntPtr]::Zero, [IntPtr]::Zero) }
function Get-HomeRect($hp, $i) {
  $v = [int64][W]::SendMessage($hp, 0x8054, [IntPtr]$i, [IntPtr]::Zero)
  if ($v -le 0) { return $v }
  $w = { param($k) $x = ($v -shr (16 * $k)) -band 0xFFFF; if ($x -ge 0x8000) { $x - 0x10000 } else { $x } }
  @{ L = (& $w 0); T = (& $w 1); R = (& $w 2); B = (& $w 3) }
}

Run-Check 'home-open' {
  # A recent file Home lists, opened with Enter. Its extension is registered for this check only (HKCU) with an open
  # command that writes a marker, so nothing visible opens. Under the real %LOCALAPPDATA% (the run's scratch one is
  # in %TEMP%): Recent ignores %TEMP%.
  if (-not $UserState) { return @('SKIP', "changes this user's Recent list and HKCU file classes; run with -UserState") }
  $dir = Join-Path $RealLocalAppData 'rexplorer-smoke'
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  $file = Join-Path $dir "home-open-$PID.rexsmoke"; $marker = Join-Path $dir "home-open-$PID.opened"
  Set-Content -Path $file -Value 'x'; Remove-Item $marker -ErrorAction SilentlyContinue
  $cls = 'HKCU:\Software\Classes'
  New-Item -Path "$cls\.rexsmoke" -Value 'rexplorer.smokefile' -Force | Out-Null
  New-Item -Path "$cls\rexplorer.smokefile\shell\open\command" -Value ('cmd.exe /c type nul > "' + $marker + '"') -Force | Out-Null
  $recent = Join-Path ([Environment]::GetFolderPath('Recent')) ("home-open-$PID.rexsmoke.lnk")
  try {
    [W]::SHAddToRecentDocs(3, $file)  # SHARD_PATHW
    if (-not (Launch-Fresh $HomeStart)) { return @('FAIL', 'no main window within 5 s') }
    $hp = [IntPtr]::Zero
    $null = Wait-Until { $script:hp = Get-HomePage; $script:hp -ne [IntPtr]::Zero -and [W]::IsWindowVisible($script:hp) } 4000
    $hp = $script:hp
    if ($hp -eq [IntPtr]::Zero) { return @('FAIL', 'no RexHome') }
    $script:at = -1
    $null = Wait-Until { $script:at = Select-HomeNamed $hp $file; $script:at -ge 0 } 5000
    if ($script:at -lt 0) { return @('FAIL', "Home does not list the recent file $file after 5 s") }
    $null = [W]::PostMessage($hp, 0x100, [IntPtr]0x0D, [IntPtr]::Zero)
    $opened = Wait-Until { Test-Path $marker } 5000
    $d = "recent $file is Home entry $($script:at); Enter opened it with its registered app=$opened"
    if ($opened) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally {
    Remove-Fresh
    # Off Home's list (its own "remove" verb), then the shortcut, the association and the files.
    try { foreach ($it in (New-Object -ComObject Shell.Application).NameSpace('shell:::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}').Items()) { if ($it.Path -eq $file) { $it.InvokeVerb('remove') } } } catch {}
    # Windows also adds the file's folder to Recent.
    Remove-Item $recent, (Join-Path ([Environment]::GetFolderPath('Recent')) 'rexplorer-smoke.lnk') -ErrorAction SilentlyContinue
    Remove-Item "$cls\.rexsmoke", "$cls\rexplorer.smokefile" -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item $file, $marker -ErrorAction SilentlyContinue
    if (-not (Get-ChildItem $dir -Force)) { Remove-Item $dir -ErrorAction SilentlyContinue }
  }
}

Run-Check 'remove-bookmark' {
  $dir = Join-Path $env:TEMP "rexplorer-smoke-bookmark-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  try {
    # A scratch profile with one bookmark, removed through the sidebar's popup.
    $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
    Remove-Item $script:fake -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Path (Join-Path $script:fake 'rexplorer') -Force | Out-Null
    $ini = Join-Path $script:fake 'rexplorer\settings.ini'
    Set-Content -Path $ini -Value "[general]`r`nprofile=default`r`nlanguage=en`r`n[profile default]`r`nbookmark.Repo=$dir`r`n"
    $appdata = $env:APPDATA
    try { $env:APPDATA = $script:fake; $up = Launch 'C:\Windows' } finally { $env:APPDATA = $appdata }
    if (-not $up) { return @('FAIL', 'no main window within 5 s') }
    $sb = Get-Sidebar
    $i = Find-Row $sb $dir 5000
    if ($i -lt 0) { return @('FAIL', "no sidebar row for the bookmark $dir") }
    $null = Click-Row $sb $i -Right
    $script:menu = [IntPtr]::Zero
    $null = Wait-Until { $script:menu = [W]::FindOfProcess([uint32]$script:cur.Id, '#32768'); $script:menu -ne [IntPtr]::Zero } 6000
    if ($script:menu -eq [IntPtr]::Zero) { return @('FAIL', "right-click on row $i showed no popup menu") }
    foreach ($k in 1..4) { $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x28, [IntPtr]::Zero) }
    $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x0D, [IntPtr]::Zero)
    $rowGone = Wait-Until { (Get-RowTargets $sb) -notcontains $dir } 3000
    $lineGone = -not (Select-String -Path $ini -Pattern '^bookmark\.Repo=' -Quiet)
    $d = "bookmark row $i; Remove bookmark -> row gone=$rowGone, settings.ini line gone=$lineGone"
    if ($rowGone -and $lineGone) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

# The list's Name texts, and the selected rows' indices (LVM_GETNEXTITEM, LVNI_SELECTED).
function Get-RowNames($list) { $n = [int][W]::SendMessage($list, 0x1004, [IntPtr]::Zero, [IntPtr]::Zero); , @(for ($i = 0; $i -lt $n; $i++) { [W]::ItemText($list, $i) }) }
function Get-SelectedRows($list) { $out = @(); $i = -1; while (($i = [int][W]::SendMessage($list, 0x100C, [IntPtr]$i, [IntPtr]2)) -ge 0) { $out += $i }; , $out }
# Selects exactly the rows named in $names, the focus on the one named $focus.
function Select-Rows($list, $names, $focus) {
  [W]::SetItemState($list, -1, 0, 3)
  $rows = Get-RowNames $list
  for ($i = 0; $i -lt $rows.Count; $i++) { if ($names -contains $rows[$i]) { [W]::SetItemState($list, $i, $(if ($rows[$i] -eq $focus) { 3 } else { 2 }), 3) } }
}
# F2 (CMD_RENAME) on the focused row, $text into its label edit (WM_SETTEXT) and $key posted to it (Enter 0x0D,
# Esc 0x1B, Tab 0x09; none: left open); the edit, or zero when none opened within 3 s.
function Rename-Focused($list, $text, $key) {
  $null = Send-Command 45
  $script:edit = [IntPtr]::Zero
  $null = Wait-Until { $script:edit = [W]::SendMessage($list, 0x1018, [IntPtr]::Zero, [IntPtr]::Zero); $script:edit -ne [IntPtr]::Zero } 3000
  if ($script:edit -ne [IntPtr]::Zero -and $null -ne $text) { $null = [W]::SendText($script:edit, 0x0C, [IntPtr]::Zero, $text) }
  if ($script:edit -ne [IntPtr]::Zero -and $key) { $null = [W]::PostMessage($script:edit, 0x100, [IntPtr]$key, [IntPtr]::Zero) }
  $script:edit
}
# Name -> content of every file in $dir (one renamed away while it is read is left out: the callers wait and retry).
function Get-Contents($dir) { $h = @{}; foreach ($f in Get-ChildItem -LiteralPath $dir -File -Force) { try { $h[$f.Name] = [IO.File]::ReadAllText($f.FullName) } catch {} }; $h }
function Show-Contents($h) { (@($h.Keys | Sort-Object | ForEach-Object { if ($_ -eq $h[$_]) { $_ } else { "$_<$($h[$_])>" } }) -join ', ') }
function Test-Contents($h, $want) { $h.Count -eq $want.Count -and @($want.Keys | Where-Object { $h[$_] -cne $want[$_] }).Count -eq 0 }

Run-Check 'multi-rename' {
  # Seven files, each holding its own name. Four are selected and renamed through the label edit of b.jpg: each takes
  # 'new (n)' and keeps its extension, b.jpg first, then the others in list order; 'new (2).txt' is not selected,
  # so its number is skipped and it keeps its content. One Ctrl+Z puts all four names back. Then '..\x.jpg' typed the
  # same way gets the shell's refusal for the edited file alone, and nothing moves, here or in the parent folder.
  $root = Join-Path $env:TEMP "rexplorer-smoke-rename-$PID"
  $dir = Join-Path $root 'files'
  Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  $files = 'a.txt', 'b.jpg', 'c.md', 'd.log', 'e.csv', 'f.ini', 'new (2).txt'
  foreach ($f in $files) { [IO.File]::WriteAllText((Join-Path $dir $f), $f) }
  $before = @{}; foreach ($f in $files) { $before[$f] = $f }
  $want = @{ 'new (1).jpg' = 'b.jpg'; 'new (3).txt' = 'a.txt'; 'new (4).md' = 'c.md'; 'new (5).log' = 'd.log'; 'e.csv' = 'e.csv'; 'f.ini' = 'f.ini'; 'new (2).txt' = 'new (2).txt' }
  try {
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window within 5 s') }
    $list = Get-List $script:main
    if (-not (Wait-Until { (Get-Count $script:main) -eq $files.Count } 4000)) { return @('FAIL', "count=$(Get-Count $script:main), want $($files.Count)") }
    Select-Rows $list @('a.txt', 'b.jpg', 'c.md', 'd.log') 'b.jpg'
    $sel = (Get-SelectedRows $list).Count
    # The edited file's own extension typed back, as a user keeps it.
    if ((Rename-Focused $list 'new.jpg' 0x0D) -eq [IntPtr]::Zero) { return @('FAIL', "F2 with $sel rows selected opened no label edit") }
    $renamed = Wait-Until { Test-Contents (Get-Contents $dir) $want } 5000
    $after = Get-Contents $dir
    if (-not $renamed) { return @('FAIL', "$sel selected, typed 'new.jpg' on b.jpg + Enter: files now $(Show-Contents $after)") }
    # The rows show the new names (after the refresh) and the four stay selected.
    $newNames = 'new (1).jpg', 'new (3).txt', 'new (4).md', 'new (5).log'
    $rows = Wait-Until { $r = Get-RowNames $list; $s = @(Get-SelectedRows $list | ForEach-Object { $r[$_] }); $s.Count -eq 4 -and @($newNames | Where-Object { $s -notcontains $_ }).Count -eq 0 } 3000
    $null = Send-Command 63
    $undone = Wait-Until { Test-Contents (Get-Contents $dir) $before } 5000
    $d = "$sel selected, 'new.jpg' + Enter -> $(Show-Contents $after); rows show and keep selected the new names=$rows; one Ctrl+Z -> $(Show-Contents (Get-Contents $dir))"
    if (-not ($rows -and $undone)) { return @('FAIL', $d) }
    $null = Wait-Until { (Get-RowNames $list) -contains 'b.jpg' } 3000
    Select-Rows $list @('a.txt', 'b.jpg', 'c.md', 'd.log') 'b.jpg'
    $null = Rename-Focused $list '..\x.jpg' 0x0D
    # The refusal is a task dialog of this process: TDM_CLICK_BUTTON IDOK closes it.
    $script:dlg = [IntPtr]::Zero
    $refused = Wait-Until { $script:dlg = [W]::VisibleOfProcess([uint32]$script:cur.Id, '#32770'); $script:dlg -ne [IntPtr]::Zero } 5000
    if ($refused) { $null = [W]::PostMessage($script:dlg, 0x466, [IntPtr]1, [IntPtr]::Zero); $null = Wait-Until { [W]::VisibleOfProcess([uint32]$script:cur.Id, '#32770') -eq [IntPtr]::Zero } 3000 }
    Start-Sleep -Milliseconds 500
    $kept = Test-Contents (Get-Contents $dir) $before
    $parent = @(Get-ChildItem -LiteralPath $root -Force | ForEach-Object Name)
    $d += "; '..\x.jpg' + Enter -> refusal dialog=$refused, files $(Show-Contents (Get-Contents $dir)), parent holds $($parent -join ', ')"
    if (-not ($kept -and $refused -and $parent.Count -eq 1)) { return @('FAIL', $d) }
    # Tab commits the four, and the next row's edit it opens is for that row alone, though comctl32 narrows the
    # selection only after it opened: the second name typed there goes to one file.
    Select-Rows $list @('a.txt', 'b.jpg', 'c.md', 'd.log') 'b.jpg'
    $first = Rename-Focused $list 'tab.jpg' 0x09
    $script:next = [IntPtr]::Zero
    $opened = Wait-Until { $script:next = [W]::SendMessage($list, 0x1018, [IntPtr]::Zero, [IntPtr]::Zero); $script:next -ne [IntPtr]::Zero -and $script:next -ne $first } 5000
    if ($opened) { $null = [W]::SendText($script:next, 0x0C, [IntPtr]::Zero, 'second.md'); $null = [W]::PostMessage($script:next, 0x100, [IntPtr]0x0D, [IntPtr]::Zero) }
    $one = Wait-Until { $c = Get-Contents $dir; @($c.Keys -like 'second*').Count -ge 1 } 5000
    Start-Sleep -Milliseconds 1000
    $c = Get-Contents $dir
    $tabbed = @($c.Keys -like 'tab (*').Count
    $d += "; 4 selected, 'tab.jpg' + Tab, next edit opened=$opened, 'second.md' + Enter -> $(Show-Contents $c)"
    if ($one -and @($c.Keys -like 'second*').Count -eq 1 -and $tabbed -eq 3 -and $c.Count -eq $files.Count) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue }
}

# The process's popup menu once it shows (a visible #32768), or zero after $ms; and Esc to close it.
function Wait-Menu($ms) { $script:menu = [IntPtr]::Zero; $null = Wait-Until { $script:menu = [W]::VisibleOfProcess([uint32]$script:cur.Id, '#32768'); $script:menu -ne [IntPtr]::Zero } $ms; $script:menu }
function Close-Menu { $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x1B, [IntPtr]::Zero); $null = Wait-Until { [W]::VisibleOfProcess([uint32]$script:cur.Id, '#32768') -eq [IntPtr]::Zero } 2000 }

Run-Check 'sidebar-scroll-bar' {
  # Rows that do not fit get a scroll bar as the list has, gone when they fit. With the bar shown and scrolled, a
  # click lands on the row drawn there (the row tops the clicks use come from the same scroll).
  if (-not ('RexSmoke.Move' -as [type])) { Add-Type -Namespace RexSmoke -Name Move -MemberDefinition '[DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool repaint);' }
  try {
    if (-not (Launch-Fresh $env:TEMP)) { return @('FAIL', 'no main window within 5 s') }
    $sb = Get-Sidebar
    $null = Wait-Until { (Get-RowTargets $sb).Count -ge 6 } 5000
    $targets = Get-RowTargets $sb
    $bar = { $c = New-Object W+RECT; $w = New-Object W+RECT; $null = [W]::GetClientRect($sb, [ref]$c); $null = [W]::GetWindowRect($sb, [ref]$w); ($w.R - $w.L) - ($c.R - $c.L) }
    $null = [RexSmoke.Move]::MoveWindow($script:main, 20, 10, 900, 330, $true); Start-Sleep -Milliseconds 600
    $small = & $bar
    $top0 = [int][W]::SendMessage($sb, 0x8040, [IntPtr]0, [IntPtr]::Zero)
    $null = [W]::SendMessage($sb, 0x115, [IntPtr]3, [IntPtr]::Zero)  # WM_VSCROLL SB_PAGEDOWN
    $moved = [int][W]::SendMessage($sb, 0x8040, [IntPtr]0, [IntPtr]::Zero)
    # The first row fully shown now, clicked: its place opens.
    $c = New-Object W+RECT; $null = [W]::GetClientRect($sb, [ref]$c)
    $pick = -1; for ($i = 0; $i -lt $targets.Count; $i++) { $t = [int][W]::SendMessage($sb, 0x8040, [IntPtr]$i, [IntPtr]::Zero); if ($t -ge 0 -and $t + 30 -lt $c.B -and $targets[$i] -match '^[A-Za-z]:\\|^\\\\') { $pick = $i; break } }
    $went = $false
    if ($pick -ge 0) {
      $null = Click-Row $sb $pick
      $want = Split-Path $targets[$pick].TrimEnd('\') -Leaf; if (-not $want) { $want = $targets[$pick] }
      $went = Wait-Until { (Get-Title $script:main) -like "*$($want.TrimEnd('\'))* - rexplorer" -or (Get-Status) -match 'item' } 5000
    }
    $null = [RexSmoke.Move]::MoveWindow($script:main, 20, 10, 900, 2000, $true); Start-Sleep -Milliseconds 600
    $last = [int][W]::SendMessage($sb, 0x8040, [IntPtr]($targets.Count - 1), [IntPtr]::Zero)
    $null = [W]::GetClientRect($sb, [ref]$c)
    $fits = $last + 40 -le $c.B
    $tall = & $bar
    $d = "rows=$($targets.Count); 330 px high: bar width=$small, page down moved row 0 from $top0 to $moved, click on row $pick '$(if ($pick -ge 0) { $targets[$pick] })' opened=$went title '$(Get-Title $script:main)'; tall: rows fit=$fits bar width=$tall"
    if ($small -gt 0 -and $moved -lt $top0 -and $pick -ge 0 -and $went -and (-not $fits -or $tall -eq 0)) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'sidebar-dead-bookmark' {
  # Bookmarks to shares that do not answer, to a folder that is gone and to a file keep their rows, and the other rows
  # show at once: two dead shares do not add up, and rebuilding the rows does not start a thread per dead share each time.
  $dir = Join-Path $env:TEMP "rexplorer-smoke-deadmark-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  $file = Join-Path $dir 'note.txt'; [IO.File]::WriteAllText($file, 'x')
  $gone = Join-Path $dir 'gone'
  $marks = [ordered]@{ Dead1 = '\\10.255.255.1\x'; Dead2 = '\\10.255.255.2\y'; Gone = $gone; Note = $file; Here = $dir }
  try {
    $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
    New-Profile $script:fake
    $ini = "[general]`r`nprofile=default`r`nlanguage=en`r`n[profile default]`r`n" + (($marks.GetEnumerator() | ForEach-Object { "bookmark.$($_.Key)=$($_.Value)" }) -join "`r`n") + "`r`n"
    Set-Content -Path (Join-Path $script:fake 'rexplorer\settings.ini') -Value $ini
    $appdata = $env:APPDATA
    $t0 = [Diagnostics.Stopwatch]::StartNew()
    try { $env:APPDATA = $script:fake; $up = Launch $dir } finally { $env:APPDATA = $appdata }
    if (-not $up) { return @('FAIL', 'no main window within 5 s') }
    $sb = Get-Sidebar
    $null = Wait-Until { [int][W]::SendMessage($sb, 0x8041, [IntPtr]0, [IntPtr]::Zero) -ge 0 } 60000; $first = $t0.ElapsedMilliseconds
    $null = Wait-Until { $t = Get-RowTargets $sb; $t.Count -gt 0 -and $t[-1] -like '::{*}' -and ($t -contains $marks.Dead1) } 60000; $all = $t0.ElapsedMilliseconds
    $targets = Get-RowTargets $sb
    $missing = @($marks.Values | Where-Object { $targets -notcontains $_ -and $_ -ne $dir })
    $here = $targets -contains $dir
    $before = (Get-Process -Id $script:cur.Id).Threads.Count
    for ($i = 0; $i -lt 10; $i++) { $null = [W]::PostMessage($script:main, 0x8011, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep -Milliseconds 300 }
    Start-Sleep -Milliseconds 500
    $after = (Get-Process -Id $script:cur.Id).Threads.Count
    $d = "first rows after $first ms, all rows after $all ms; missing bookmark rows: [$($missing -join ', ')]; live one listed=$here; threads $before before 10 rebuilds, $after after"
    if ($all -lt 3000 -and $missing.Count -eq 0 -and $here -and $after -le $before + 3) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'sidebar-menu' {
  # A right-click on the C: and This PC rows: Open, Open in new tab and Open in new window first, then the shell's
  # own menu for the item (read from the HMENU, in the shell's language) without its Open, and with its Properties.
  # Open in new tab on C: adds a background tab there.
  $pc = '::{20D04FE0-3AEA-1069-A2D8-08002B30309D}'
  $sh = New-Object -ComObject Shell.Application
  try {
    if (-not (Launch-Fresh 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    $sb = Get-Sidebar
    $seen = @()
    foreach ($t in 'C:\', $pc) {
      $i = Find-Row $sb $t 5000
      if ($i -lt 0) { return @('FAIL', "no sidebar row for $t") }
      $null = Click-Row $sb $i -Right
      if ((Wait-Menu 5000) -eq [IntPtr]::Zero) { return @('FAIL', "right-click on the $t row showed no popup menu") }
      $e = @([W]::MenuEntries($script:menu))
      Close-Menu
      # The shell's verbs for the item as Explorer names them: Open first, Properties last.
      $verbs = @($sh.NameSpace($(if ($t -eq $pc) { 'shell:MyComputerFolder' } else { $t })).Self.Verbs() | ForEach-Object { $_.Name.Replace('&', '') } | Where-Object { $_ })
      $shell = @($e | Select-Object -Skip 4 | Where-Object { $_ -ne '-' } | ForEach-Object { $_.TrimStart('*') })
      $ours = ($e[0..3] -join '|') -eq 'Open|Open in new tab|Open in new window|-'
      $ok = $ours -and $shell.Count -gt 0 -and $shell -notcontains $verbs[0] -and $shell -contains $verbs[-1]
      $seen += "$t [$($e -join ' | ')] ours first=$ours, shell Open '$($verbs[0])' absent=$($shell -notcontains $verbs[0]), Properties '$($verbs[-1])' present=$($shell -contains $verbs[-1])"
      if (-not $ok) { return @('FAIL', ($seen -join '; ')) }
    }
    # Open in new tab: the second entry, highlighted before Enter; the window stays on C:\Windows until Ctrl+Tab.
    $orig = Get-Title $script:main
    $want = $sh.NameSpace('C:\').Self.Name
    $i = Find-Row $sb 'C:\' 1000
    $null = Click-Row $sb $i -Right
    if ((Wait-Menu 5000) -eq [IntPtr]::Zero) { return @('FAIL', 'second right-click on the C:\ row showed no popup menu') }
    # Down until it is highlighted, one key at a time (a key posted as the menu opens can be lost).
    $script:hl = ''
    foreach ($k in 1..4) {
      if ($script:hl -eq '*Open in new tab') { break }
      $was = $script:hl
      $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x28, [IntPtr]::Zero)
      $null = Wait-Until { $script:hl = (@([W]::MenuEntries($script:menu)) -like '[*]*') -join ','; $script:hl -ne $was } 1000
    }
    if ($script:hl -ne '*Open in new tab') { Close-Menu; return @('FAIL', "Down keys highlighted '$($script:hl)', not Open in new tab") }
    $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x0D, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 800
    $stayed = (Get-Title $script:main) -eq $orig
    $null = Send-Command 12
    $tab = Wait-Until { (Get-Title $script:main) -eq "$want - rexplorer" } 3000
    $d = "$($seen -join '; '); Open in new tab: stayed on '$orig'=$stayed, Ctrl+Tab -> '$(Get-Title $script:main)' (want '$want')=$tab"
    if ($stayed -and $tab) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'share' {
  $dir = Join-Path $env:TEMP "rexplorer-smoke-share-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  $file = Join-Path $dir 'share-me.txt'; Set-Content -Path $file -Value 'x'
  $sheet = [IntPtr]::Zero
  try {
    if (-not (Launch-FreshArgs "--select `"$file`"")) { return @('FAIL', 'no main window within 5 s') }
    $bar = Get-CmdBar
    $off = Get-ButtonState $bar 49
    $on = Wait-Until { ((Get-ButtonState $bar 49) -band 1) -eq 1 } 4000
    if (-not $on) { return @('FAIL', "Share state=$(Get-ButtonState $bar 49) with $file selected") }
    # The share sheet only opens over the foreground window.
    if (-not (Set-Foreground $script:main)) { return @('SKIP', 'could not activate') }
    # The sheet is a top-level window created by the click that takes the foreground (owned by the shell; its title
    # is localized, e.g. "Compartir"). Windows that existed before do not count.
    $before = @{}; $null = [W]::EnumWindows({ param($h, $l) $before[[int64]$h] = 1; $true }, [IntPtr]::Zero)
    Click-Button $bar 49
    $script:sheet = [IntPtr]::Zero
    $null = Wait-Until { $f = [W]::GetForegroundWindow(); if ($f -ne $script:main -and -not $before.ContainsKey([int64]$f) -and -not [W]::Cloaked($f)) { $script:sheet = $f }; $script:sheet -ne [IntPtr]::Zero } 4000
    $sheet = $script:sheet
    if ($sheet -eq [IntPtr]::Zero) {
      if ($before.ContainsKey([int64][W]::GetForegroundWindow())) { return @('SKIP', 'focus moved to another window during the check') }
      return @('FAIL', 'Share click: no new window came to the foreground within 4 s')
    }
    $cls = New-Object System.Text.StringBuilder 128; $null = [W]::GetClassName($sheet, $cls, 128)
    [uint32]$spid = 0; $null = [W]::GetWindowThreadProcessId($sheet, [ref]$spid)
    $sproc = (Get-Process -Id $spid -ErrorAction SilentlyContinue).ProcessName
    $title = "$(Get-Title $sheet)' class $cls of $sproc"
    # Only the sheet is closed: a window rexplorer owns (GW_OWNER), one of its process, or the share host's
    # (SharePickerUI lives in ShellExperienceHost; on Windows Server it is a frame window of Explorer made by this
    # click). Any other new window is left as it is.
    $serverSheet = $sproc -eq 'explorer' -and "$cls" -eq 'ApplicationFrameWindow'
    if ([W]::GetWindow($sheet, 4) -ne $script:main -and $spid -ne $script:cur.Id -and $sproc -ne 'ShellExperienceHost' -and -not $serverSheet) {
      $sheet = [IntPtr]::Zero
      return @('SKIP', "Share click: the new foreground window '$title' is not rexplorer's or the share host's; left open")
    }
    # WM_CLOSE to that one window (the sheet this click opened), not a key to whatever is in front.
    $null = [W]::PostMessage($sheet, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
    $closed = Wait-Until { [W]::GetForegroundWindow() -ne $sheet } 2000
    @('PASS', "Share enabled with a file selected; click -> share sheet '$title' in the foreground; WM_CLOSE closed it=$closed")
  } finally {
    if ($sheet -ne [IntPtr]::Zero) { $null = [W]::PostMessage($sheet, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
    Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
  }
}

Run-Check 'access-denied' {
  $sv = 'C:\System Volume Information'
  try {
    if (-not (Launch-Fresh $sv)) { return @('FAIL', 'no main window within 5 s') }
    $ok = Wait-Until { (Get-Status) -like 'Access denied:*' } 3000
    $d = "status='$(Get-Status)' count=$(Get-Count $script:main)"
    if ($ok) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'crash-recovery' {
  $script:rec = $null
  try {
    $env:REXPLORER_CRASH_AFTER_MS = '1500'
    try { $up = Launch-Fresh 'C:\Windows' } finally { Remove-Item Env:REXPLORER_CRASH_AFTER_MS -ErrorAction SilentlyContinue }
    if (-not $up) { return @('FAIL', 'no main window within 5 s') }
    $first = $script:cur.Id
    # The crash handler relaunches the exe with --recover on the folder it was showing: a child of the crashed pid,
    # from this exe, so a rexplorer the user runs is never picked (or stopped).
    $null = Wait-Until {
      $p = Get-CimInstance Win32_Process -Filter "ParentProcessId=$first" | Where-Object { $_.ExecutablePath -eq $Exe -and $_.CommandLine -like '*--recover*' } | Select-Object -First 1
      if ($p) { $script:rec = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue }
      $null -ne $script:rec
    } 6000
    if (-not $script:rec) { return @('FAIL', "no rexplorer.exe --recover within 6 s; first exited=$($script:cur.HasExited)") }
    $script:recMain = [IntPtr]::Zero
    $titled = Wait-Until { $script:recMain = [W]::FindOfProcess([uint32]$script:rec.Id, 'RexplorerMain'); $script:recMain -ne [IntPtr]::Zero -and (Get-Title $script:recMain) -eq 'Windows - rexplorer' } 4000
    $t = if ($script:recMain -ne [IntPtr]::Zero) { Get-Title $script:recMain } else { '' }
    $d = "crashed pid $first exited=$($script:cur.HasExited); recovery pid $($script:rec.Id) titled '$t'"
    if ($titled) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Stop-App $script:rec; Remove-Fresh }
}

Run-Check 'views-tip' {
  # The info tip of a row follows the rows: resting on row 0 of A (a folder), then opening B (row 0 a text file) with
  # the pointer still there and nudging it inside the row shows B's tip, not A's. The pointer moves (no button, no key)
  # only after 5 s without input, while this run's window is in front and under the point; it is put back after.
  $root = Join-Path $env:TEMP "rexplorer-smoke-tip-$PID"
  $a = Join-Path $root 'A'; $b = Join-Path $root 'B'
  New-Item -ItemType Directory -Path (Join-Path $a 'afolder'), $b -Force | Out-Null
  [IO.File]::WriteAllText((Join-Path $b 'bfile.txt'), 'x')
  $shell = New-Object -ComObject Shell.Application
  $want = @($shell.NameSpace($a).ParseName('afolder').Type, $shell.NameSpace($b).ParseName('bfile.txt').Type)
  $old = New-Object W+POINT; $null = [W]::GetCursorPos([ref]$old)
  try {
    if (-not (Launch-Fresh $a)) { return @('FAIL', 'no main window within 5 s') }
    $list = Get-List $script:main
    if (-not (Wait-Until { (Get-Count $script:main) -eq 1 } 5000)) { return @('FAIL', 'A did not list') }
    $id = [uint32]$script:cur.Id
    $tt = [W]::SendMessage($list, 0x104E, [IntPtr]::Zero, [IntPtr]::Zero)
    $tip = { if ([W]::IsWindowVisible($tt)) { try { [System.Windows.Automation.AutomationElement]::FromHandle($tt).Current.Name -replace "`r?`n", ' / ' } catch { '?' } } else { '<none>' } }
    $null = Wait-Until { [W]::IdleMs() -ge 5000 } 60000
    if ([W]::IdleMs() -lt 5000) { return @('SKIP', 'the PC is in use: no 5 s without input in 60 s') }
    if (-not (Set-Foreground $script:main)) { return @('SKIP', 'the window could not come to the front') }
    $r = [W]::ItemRect($list, 0); $x = $r.L + 30; $y = [int](($r.T + $r.B) / 2)
    $move = { param($px, $py) if (-not [W]::OwnsForeground($id) -or -not [W]::Ours($id, $px, $py)) { throw 'the window is not in front under the point any more' }; $null = [W]::SetCursorPos($px, $py) }
    & $move ($x - 20) $y; Start-Sleep -Milliseconds 100; & $move $x $y
    $null = Wait-Until { [W]::IsWindowVisible($tt) } 4000; Start-Sleep -Milliseconds 200
    $first = & $tip
    Go-Address $b
    $null = Wait-Until { (Get-Title $script:main) -like 'B - *' -and (Get-Count $script:main) -eq 1 } 5000; Start-Sleep -Milliseconds 300
    & $move ($x + 2) $y
    $null = Wait-Until { [W]::IsWindowVisible($tt) } 4000; Start-Sleep -Milliseconds 200
    $second = & $tip
    $d = "A row 0: [$first] (want $($want[0])); B row 0 with the pointer still there: [$second] (want $($want[1]))"
    if ($first -like "*$($want[0])*" -and $second -like "*$($want[1])*" -and $second -notlike "*$($want[0])*") { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { $null = [W]::SetCursorPos($old.X, $old.Y); Remove-Fresh; Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'dnd' {
  $dir = Join-Path $env:TEMP "rexplorer-smoke-dnd-$PID"
  New-Item -ItemType Directory -Path (Join-Path $dir 'target') -Force | Out-Null
  $file = Join-Path $dir 'drag-me.txt'; $moved = Join-Path $dir 'target\drag-me.txt'
  Set-Content -Path $file -Value 'x'
  $cursor = New-Object W+POINT; $null = [W]::GetCursorPos([ref]$cursor)
  try {
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window within 5 s') }
    if (-not (Wait-Until { (Get-Count $script:main) -eq 2 } 4000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    # Real input only on a PC nobody is using: the user's own clicks would fight the drag.
    if ([W]::IdleMs() -lt 5000) { return @('SKIP', "someone used the keyboard or mouse $([W]::IdleMs()) ms ago; no input sent") }
    if (-not (Set-Foreground $script:main)) { return @('SKIP', 'could not activate') }
    # Row rects with LVM_GETITEMRECT through a buffer in the app's process (UI Automation sees no rows in this
    # list). Folders sort first: row 0 is the folder "target", row 1 the file.
    $list = Get-List $script:main
    $dst = [W]::ItemRect($list, 0); $src = [W]::ItemRect($list, 1)
    if ($src.B -le $src.T -or $dst.B -le $dst.T) { return @('FAIL', 'LVM_GETITEMRECT gave no row rects') }
    $x1 = $src.L + 40; $y1 = [int](($src.T + $src.B) / 2); $x2 = $dst.L + 40; $y2 = [int](($dst.T + $dst.B) / 2)
    # The only real input in the script: sent event by event while this process owns the foreground, pressed and
    # released only over its window.
    if (-not [W]::Drag([uint32]$script:cur.Id, $x1, $y1, $x2, $y2, 8, 400)) {
      if ([W]::Stuck) { return @('FAIL', 'DRAG CUT SHORT WITH THE MOUSE BUTTON STILL DOWN: no point of the drag is over rexplorer any more, so it was not released anywhere; rexplorer is closed to end the drag, then click once to release the button') }
      return @('SKIP', 'foreground or the window under the cursor left rexplorer; the drag stopped and, if pressed, was released over rexplorer')
    }
    $ok = Wait-Until { (Test-Path $moved) -and -not (Test-Path $file) } 3000
    $at = New-Object W+POINT; $null = [W]::GetCursorPos([ref]$at)
    $d = "SendInput drag of drag-me.txt ($x1,$y1) onto the folder row target ($x2,$y2): moved into it=$ok (cursor ended at $($at.X),$($at.Y), selected rows $([int][W]::SendMessage($list, 0x1032, [IntPtr]::Zero, [IntPtr]::Zero)))"
    if ($ok) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally {
    # With the button still down, moving the cursor back would carry the drag to wherever the user's cursor was.
    if (-not [W]::Stuck) { $null = [W]::SetCursorPos($cursor.X, $cursor.Y) }
    Remove-Fresh
    if (Test-Path $moved) { Move-Item $moved $file -Force -ErrorAction SilentlyContinue }
    Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
  }
}

Run-Check 'handoff' {
  # Hand-off latency: from the second process's creation (timed by this script, so process creation is in it) to
  # the running window's title naming the new tab.
  $dir = Join-Path $env:TEMP "rexplorer-smoke-handoff-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  $second = $null
  try {
    if (-not (Launch 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
    Start-Sleep -Milliseconds 300
    $leaf = Split-Path $dir -Leaf
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $second = Start-Process -FilePath $Exe -ArgumentList ('"{0}"' -f $dir) -PassThru
    $ms = -1
    while ($sw.ElapsedMilliseconds -lt 3000) { if ((Get-Title $script:main) -like "*$leaf*") { $ms = $sw.ElapsedMilliseconds; break } }
    $t = Get-Title $script:main
    $exited = $second.WaitForExit(3000)
    $d = "second launch to new tab title: $ms ms (title '$t'; second exited=$exited)"
    if ($ms -ge 0 -and $ms -lt 300 -and $exited) { @('PASS', $d) } else { @('FAIL', "$d; limit 300 ms") }
  } finally { Stop-App $second; Stop-App $script:cur; Start-Sleep -Milliseconds 200; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

# Native UIA through Windows' MSAA proxy, read in a child powershell with a time limit: once a process has used the
# managed System.Windows.Automation client (views-tip does), that client's proxies replace Windows' own there, so its
# native UIA calls lose the "3 of 12" annotation, or, after a first call from script, every item (#118).
# One object per child of window $h: Type (ControlType), Pos, Size, Sel, Toggle (ToggleState), Name.
$UiaKids = @'
$ProgressPreference = 'SilentlyContinue'
Add-Type @"
using System; using System.Runtime.InteropServices;
[ComImport, Guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUia { void A1(); void A2(); void A3(); IUiaEl ElementFromHandle(IntPtr h); void A5(); void A6(); void A7(); void A8(); void A9(); void A10(); void A11(); void A12(); void A13(); IUiaWalk RawViewWalker(); }
[ComImport, Guid("d22108aa-8ac5-49a5-837b-37bbb3d7591e"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaEl { void B1(); void B2(); void B3(); void B4(); void B5(); void B6(); void B7(); [return: MarshalAs(UnmanagedType.Struct)] object GetCurrentPropertyValue(int id); }
[ComImport, Guid("4042c624-389c-4afc-a630-9df854a541fc"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaWalk { void C1(); IUiaEl First(IUiaEl e); void C3(); IUiaEl Next(IUiaEl e); }
public static class UiaKids {
  static string P(IUiaEl e, int id) { try { object v = e.GetCurrentPropertyValue(id); return v == null ? "" : v.ToString(); } catch { return "?"; } }
  public static void Read(IntPtr h) {
    var u = (IUia)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("ff48dba4-60ef-4201-aa87-54103eef594e")));
    IUiaWalk w = u.RawViewWalker(); IUiaEl k = null;
    try { k = w.First(u.ElementFromHandle(h)); } catch {}
    // ControlType 30003, PositionInSet 30152, SizeOfSet 30153, SelectionItem.IsSelected 30079, Toggle.ToggleState 30086, Name 30005.
    while (k != null) { Console.WriteLine(P(k, 30003) + "|" + P(k, 30152) + "|" + P(k, 30153) + "|" + P(k, 30079) + "|" + P(k, 30086) + "|" + P(k, 30005).Replace("\n", " ")); try { k = w.Next(k); } catch { k = null; } }
  }
}
"@
'@
# The names of window $h's children read by the managed client, scroll bars left out. Compiled code makes the child's
# first UIA call: from script, .NET Framework's UIAutomationClient fails to load its proxies (#118, ProxyManager
# LoadDefaultProxies throws on PowerShell's dynamic call site) and reads every control as a bare pane.
$ManagedKids = @'
$ProgressPreference = 'SilentlyContinue'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -ReferencedAssemblies UIAutomationClient, UIAutomationTypes, WindowsBase @"
using System; using System.Windows.Automation;
public static class ManagedKids {
  public static void Read(IntPtr h) {
    // UTF-8 whatever the console's code page: a name in another script must compare equal to MSAA's.
    var o = new System.IO.StreamWriter(Console.OpenStandardOutput(), new System.Text.UTF8Encoding(false));
    var w = TreeWalker.RawViewWalker;
    for (var k = w.GetFirstChild(AutomationElement.FromHandle(h)); k != null; k = w.GetNextSibling(k))
      if (k.Current.ControlType != ControlType.ScrollBar) o.WriteLine("|" + k.Current.Name.Replace("\n", " "));
    o.Flush();
  }
}
"@
'@
function Get-ManagedKids($h) {
  @(Read-Child ($ManagedKids + "`n[ManagedKids]::Read([IntPtr]$([long]$h))") -Utf8 | Where-Object { $_ -like '|*' } | ForEach-Object { $_.Substring(1) })
}
# The lines child powershell `code` prints. With a time limit: a UI Automation call that hangs fails the check, not
# the run.
function Read-Child($code, [switch]$Utf8) {
  $si = New-Object Diagnostics.ProcessStartInfo 'powershell', ('-NoProfile -EncodedCommand ' + [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code)))
  $si.UseShellExecute = $false; $si.RedirectStandardOutput = $true; $si.CreateNoWindow = $true
  if ($Utf8) { $si.StandardOutputEncoding = [Text.Encoding]::UTF8 }
  $p = [Diagnostics.Process]::Start($si); $out = $p.StandardOutput.ReadToEndAsync()
  if (-not $p.WaitForExit(30000)) { try { $p.Kill() } catch {}; throw 'no UI Automation answer within 30 s' }
  $out.Result -split "`r?`n"
}
function Get-UiaKids($h) {
  @(Read-Child ($UiaKids + "`n[UiaKids]::Read([IntPtr]$([long]$h))") | Where-Object { $_ -match '^\d+\|' } | ForEach-Object {
    $f = $_ -split '\|', 6; [pscustomobject]@{ Type = [int]$f[0]; Pos = [int]$f[1]; Size = [int]$f[2]; Sel = $f[3] -eq 'True'; Toggle = $f[4]; Name = $f[5] } })
}
# WM_GETTEXT (ANSI: [W]::SendMessage binds SendMessageA), since GetWindowText reads nothing from another
# process's controls. [NullString]: a $null title would reach FindWindowEx as "" and match only untitled statics.
function Box-Text($dlg) {
  $t = ''
  $buf = [Runtime.InteropServices.Marshal]::AllocHGlobal(8192)
  try {
    for ($h = [W]::FindWindowEx($dlg, [IntPtr]::Zero, 'Static', [NullString]::Value); $h -ne [IntPtr]::Zero; $h = [W]::FindWindowEx($dlg, $h, 'Static', [NullString]::Value)) {
      $null = [W]::SendMessage($h, 0x0D, [IntPtr]8192, $buf)
      $t += [Runtime.InteropServices.Marshal]::PtrToStringAnsi($buf) + ' '
    }
  } finally { [Runtime.InteropServices.Marshal]::FreeHGlobal($buf) }
  $t
}

# Runs the exe with `$arg`, which ends in a message box: returns @(exit code, box text) once the box is closed.
# `$confirm`: a question box comes first, whose text must match it; it is answered Yes. `$exe`: another copy to run.
# The install question is a task dialog, whose text is not in Static controls: read through UI Automation, it must
# match `$confirm`, have one "Look for new versions" box, unchecked, and Yes (the first of its two buttons) as Enter's
# button; then it is answered Yes (TDM_CLICK_BUTTON), the box ticked first (TDM_CLICK_VERIFICATION) when -Tick.
# `$script:question` says what it read.
function Run-WithBox($arg, $confirm, $exe = $Exe, [switch]$Tick) {
  $script:cur = Start-Process -FilePath $exe -ArgumentList $arg -PassThru; $null = $script:cur.Handle
  $script:dlg = [IntPtr]::Zero
  $asked = [IntPtr]::Zero
  if ($confirm) {
    Wait-Until { $script:dlg = [W]::FindOfProcess([uint32]$script:cur.Id, '#32770'); $script:dlg -ne [IntPtr]::Zero } 5000 | Out-Null
    if ($script:dlg -eq [IntPtr]::Zero) { return @(-1, 'no question box within 5 s') }
    if (Wait-Until { [W]::FindWindowEx($script:dlg, [IntPtr]::Zero, 'DirectUIHWND', [NullString]::Value) -ne [IntPtr]::Zero } 1000) {
      $asked = $script:dlg
      $ui = [W]::FindWindowEx($script:dlg, [IntPtr]::Zero, 'DirectUIHWND', [NullString]::Value)
      # UIA ControlType ids: Text 50020, CheckBox 50002. ToggleState 0 is Off.
      $script:kids = @()
      $null = Wait-Until { $script:kids = @(Get-UiaKids $ui); @($script:kids | Where-Object Type -eq 50020).Count -gt 0 } 3000
      $text = @($script:kids | Where-Object Type -eq 50020 | ForEach-Object Name) -join ' '
      $box = @($script:kids | Where-Object Type -eq 50002)
      $def = [W]::DefaultButton($script:dlg)
      $script:question = "text matches '$confirm'=$($text -match $confirm); check boxes=$($box.Count) state=$(@($box | ForEach-Object Toggle) -join ',') ('$(@($box | ForEach-Object Name) -join ',')'); Enter's button: $def"
      if ($text -notmatch $confirm -or $box.Count -ne 1 -or $box[0].Toggle -ne '0' -or $def -notmatch '^1 of 2 ') {
        $null = [W]::PostMessage($script:dlg, 0x466, [IntPtr]7, [IntPtr]::Zero)  # TDM_CLICK_BUTTON IDNO
        return @(-3, "install question: $script:question; its text: $text")
      }
      if ($Tick) { $null = [W]::PostMessage($script:dlg, 0x471, [IntPtr]1, [IntPtr]::Zero) }
      $null = [W]::PostMessage($script:dlg, 0x466, [IntPtr]6, [IntPtr]::Zero)
      $confirm = $null
    }
  }
  if ($confirm) {
    # The box can be found before its text is set.
    Wait-Until { (Box-Text $script:dlg) -match $confirm } 2000 | Out-Null
    $q = Box-Text $script:dlg
    if ($q -notmatch $confirm) { $null = [W]::PostMessage($script:dlg, 0x111, [IntPtr]7, [IntPtr]::Zero); return @(-3, "question box without '$confirm': $q") }
    $asked = $script:dlg
    $null = [W]::PostMessage($script:dlg, 0x111, [IntPtr]6, [IntPtr]::Zero)  # WM_COMMAND IDYES
  }
  Wait-Until { $script:dlg = [W]::FindOfProcess([uint32]$script:cur.Id, '#32770'); $script:dlg -ne [IntPtr]::Zero -and $script:dlg -ne $asked } 5000 | Out-Null
  if ($script:dlg -eq [IntPtr]::Zero -or $script:dlg -eq $asked) { return @(-1, 'no message box within 5 s') }
  $text = Box-Text $script:dlg
  $null = [W]::PostMessage($script:dlg, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  if (-not $script:cur.WaitForExit(3000)) { return @(-2, "still running after its box closed; box: $text") }
  @($script:cur.ExitCode, $text)
}

# A link's text never starts a program: an unregistered scheme (`rexprobe-none:`, nothing on any PC opens it) from the
# command line and from the address bar ends in "Cannot open ... This is not a folder" in rexplorer's own window, with
# no process started by it and no new Explorer window (1.0.0 handed both to Explorer or to the embedded Explorer view).
function Wait-Refusal {
  $script:dlg = [IntPtr]::Zero
  $null = Wait-Until { $script:dlg = [W]::FindOfProcess([uint32]$script:cur.Id, '#32770'); $script:dlg -ne [IntPtr]::Zero -and (Box-Text $script:dlg) -match 'not a folder' } 5000
  $t = if ($script:dlg -ne [IntPtr]::Zero) { Box-Text $script:dlg } else { '' }
  if ($script:dlg -ne [IntPtr]::Zero) { $null = [W]::PostMessage($script:dlg, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
  $t
}
Run-Check 'address-scheme-refused' {
  $link = 'rexprobe-none:/id x'
  $before = Get-Explorers; $openWith = @(Get-Process OpenWith -ErrorAction SilentlyContinue).Count
  try {
    if (-not (Launch-Fresh $link)) { return @('FAIL', 'command line: no main window within 5 s (handed to Explorer?)') }
    $cli = Wait-Refusal
    $null = Wait-Until { [W]::FindOfProcess([uint32]$script:cur.Id, '#32770') -eq [IntPtr]::Zero } 2000
    $null = Wait-Until { (Get-Title $script:main) -ne '' } 2000
    Go-Address $link
    $typed = Wait-Refusal
    Start-Sleep -Milliseconds 500
    $children = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($script:cur.Id)")
    $opened = @((Get-Explorers).Keys | Where-Object { -not $before.ContainsKey($_) }).Count
    $asked = @(Get-Process OpenWith -ErrorAction SilentlyContinue).Count - $openWith
    $alive = -not $script:cur.HasExited
    $d = "command line: '$cli'; address bar: '$typed'; children=$($children.Count) new Explorer windows=$opened new OpenWith=$asked alive=$alive"
    if ($cli -match 'Cannot open' -and $typed -match 'Cannot open' -and $children.Count -eq 0 -and $opened -eq 0 -and $asked -le 0 -and $alive) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

# A link or an `/idlist` beside other arguments starts nothing (1.0.0 handed the whole line to Explorer, which
# started the link): the window opens and says it cannot open them, no process is started and no Explorer window opens.
Run-Check 'cli-link-beside' {
  $before = Get-Explorers
  try {
    if (-not (Launch-FreshArgs 'rexprobe-none:g2 /idlist,:0:0')) { return @('FAIL', 'no main window within 5 s (handed to Explorer?)') }
    $box = Wait-Refusal
    Start-Sleep -Milliseconds 500
    $children = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($script:cur.Id)")
    $opened = @((Get-Explorers).Keys | Where-Object { -not $before.ContainsKey($_) }).Count
    $alive = -not $script:cur.HasExited
    $d = "box: '$box'; children=$($children.Count) new Explorer windows=$opened alive=$alive"
    if ($box -match 'Cannot open' -and $children.Count -eq 0 -and $opened -eq 0 -and $alive) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

# Like Launch-Fresh, for an elevated script (a hosted runner's account): the app gets this account's token as a
# standard user's (Administrators deny-only, privileges removed, medium integrity), so an ACL for administrators
# applies to it. $script:token says what the token holds.
function Launch-FreshRestricted($arg) {
  if (-not ('RexSmoke.Restricted' -as [type])) {
    Add-Type @'
using System; using System.ComponentModel; using System.Runtime.InteropServices; using System.Text;
namespace RexSmoke { public static class Restricted {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct STARTUPINFO {
    public int cb; public string reserved, desktop, title; public int x, y, w, h, cx, cy, fill, flags; public short show, cb2; public IntPtr p2, stdin, stdout, stderr; }
  [StructLayout(LayoutKind.Sequential)] struct PROCESS_INFORMATION { public IntPtr process, thread; public int pid, tid; }
  [StructLayout(LayoutKind.Sequential)] struct LABEL { public IntPtr sid; public uint attr; }
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool SaferCreateLevel(uint scope, uint level, uint flags, out IntPtr h, IntPtr reserved);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool SaferComputeTokenFromLevel(IntPtr level, IntPtr inToken, out IntPtr outToken, uint flags, IntPtr reserved);
  [DllImport("advapi32.dll")] static extern bool SaferCloseLevel(IntPtr h);
  [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool ConvertStringSidToSidW(string s, out IntPtr sid);
  [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool ConvertSidToStringSidW(IntPtr sid, out IntPtr s);
  [DllImport("advapi32.dll")] static extern int GetLengthSid(IntPtr sid);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool SetTokenInformation(IntPtr t, int cls, ref LABEL info, int size);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool GetTokenInformation(IntPtr t, int cls, IntPtr info, int size, out int ret);
  [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool CreateProcessAsUserW(IntPtr t, string app, StringBuilder cmd, IntPtr pa, IntPtr ta, bool inherit, uint flags, IntPtr env, string dir, ref STARTUPINFO si, out PROCESS_INFORMATION pi);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr h);
  static IntPtr Query(IntPtr t, int cls) {
    int n; GetTokenInformation(t, cls, IntPtr.Zero, 0, out n);
    IntPtr b = Marshal.AllocHGlobal(n); if (!GetTokenInformation(t, cls, b, n, out n)) throw new Win32Exception(); return b;
  }
  static string Sid(IntPtr p) { IntPtr s; ConvertSidToStringSidW(p, out s); string r = Marshal.PtrToStringUni(s); LocalFree(s); return r; }
  public static string Info;
  // Starts `cmd` with the current token at the Safer "normal user" level, at medium integrity; answers the pid.
  public static int Start(string exe, string cmd) {
    IntPtr level, token;
    if (!SaferCreateLevel(2 /* USER */, 0x20000 /* NORMALUSER */, 1 /* OPEN */, out level, IntPtr.Zero)) throw new Win32Exception();
    try { if (!SaferComputeTokenFromLevel(level, IntPtr.Zero, out token, 0, IntPtr.Zero)) throw new Win32Exception(); } finally { SaferCloseLevel(level); }
    try {
      // The Safer token keeps the elevated integrity level; medium is a standard user's.
      IntPtr medium; if (!ConvertStringSidToSidW("S-1-16-8192", out medium)) throw new Win32Exception();
      LABEL l = new LABEL { sid = medium, attr = 0x20 /* SE_GROUP_INTEGRITY */ };
      bool set = SetTokenInformation(token, 25 /* TokenIntegrityLevel */, ref l, Marshal.SizeOf(typeof(LABEL)) + GetLengthSid(medium));
      int err = Marshal.GetLastWin32Error(); LocalFree(medium); if (!set) throw new Win32Exception(err);
      IntPtr p = Query(token, 3 /* TokenPrivileges */); int privileges = Marshal.ReadInt32(p); Marshal.FreeHGlobal(p);
      IntPtr g = Query(token, 2 /* TokenGroups */); string admins = "absent";
      for (int i = 0, n = Marshal.ReadInt32(g); i < n; i++) {
        IntPtr e = g + IntPtr.Size + i * 2 * IntPtr.Size;
        if (Sid(Marshal.ReadIntPtr(e)) == "S-1-5-32-544") admins = "0x" + Marshal.ReadInt32(e + IntPtr.Size).ToString("x");
      }
      Marshal.FreeHGlobal(g);
      IntPtr il = Query(token, 25); string integrity = Sid(Marshal.ReadIntPtr(il)); Marshal.FreeHGlobal(il);
      Info = "privileges=" + privileges + " Administrators attributes=" + admins + " (0x10 deny-only) integrity " + integrity;
      STARTUPINFO si = new STARTUPINFO(); si.cb = Marshal.SizeOf(typeof(STARTUPINFO)); PROCESS_INFORMATION pi;
      if (!CreateProcessAsUserW(token, exe, new StringBuilder(cmd), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref si, out pi)) throw new Win32Exception();
      CloseHandle(pi.thread); CloseHandle(pi.process); return pi.pid;
    } finally { CloseHandle(token); }
  }
} }
'@
  }
  $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
  New-Profile $script:fake
  $appdata = $env:APPDATA
  try { $env:APPDATA = $script:fake; $id = [RexSmoke.Restricted]::Start($Exe, ('"{0}" "{1}"' -f $Exe, $arg)) } finally { $env:APPDATA = $appdata }
  $script:token = [RexSmoke.Restricted]::Info
  # An app that exited already is a FAIL (no main window), not a SKIP.
  $script:cur = Get-Process -Id $id -ErrorAction SilentlyContinue; if (-not $script:cur) { return $false }
  $null = $script:cur.Handle
  $script:main = Get-Main $script:cur
  $script:main -ne [IntPtr]::Zero
}

Run-Check 'address-asks-permission' {
  # A folder only administrators may read (a scratch one, its ACL put back at the end). Opened at start, as a restored
  # tab would be, nothing asks; typed in the address bar, Windows' own question comes up over the window, which waits
  # disabled. It is cancelled (never Continue, which would change the folder's permissions), the window comes back with
  # today's "Access denied", and F5 asks nothing. An account that reads the folder anyway (elevated, as on a hosted
  # runner) starts the app with its token as a standard user's.
  $dir = Join-Path $env:TEMP "rexplorer-smoke-ask-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  Set-Content -Path (Join-Path $dir 'a.txt') -Value 'x'
  # On a hosted runner the folder also holds an explicit entry for this user, which /grant:r keeps (measured): it goes too.
  $null = icacls $dir /inheritance:r /grant:r '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-18:(OI)(CI)F'
  $null = icacls $dir /remove:g "*$([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)"
  $script:token = ''
  try {
    if (Test-Path -LiteralPath (Join-Path $dir 'a.txt') -ErrorAction SilentlyContinue) {
      # A FAIL, not a SKIP: CI runs this way, and a route that breaks on a new image must not go back to skipping.
      try { $started = Launch-FreshRestricted $dir } catch { return @('FAIL', "this account reads the folder anyway and no standard user's token could start the app: $($_.Exception.Message)") }
    } else { $started = Launch-Fresh $dir }
    if (-not $started) { return @('FAIL', "no main window within 5 s $script:token") }
    $box = { [W]::VisibleOfProcess([uint32]$script:cur.Id, '#32770') }
    $null = Wait-Until { (Get-Status) -match 'denied' } 5000
    $atStart = Wait-Until { (& $box) -ne [IntPtr]::Zero } 1500
    # Typing the place shown is a refresh: away first.
    Go-Address $env:TEMP
    $null = Wait-Until { (Get-Title $script:main) -eq "$(Split-Path $env:TEMP -Leaf) - rexplorer" } 5000
    Go-Address $dir
    $asked = Wait-Until { (& $box) -ne [IntPtr]::Zero } 5000
    $dlg = & $box
    $owner = [W]::GetWindow($dlg, 4) -eq $script:main
    $disabled = -not [W]::IsWindowEnabled($script:main)
    # Windows' box is titled with the folder's name (measured), in Windows' language.
    $title = Get-Title $dlg
    if ($asked) { $null = [W]::PostMessage($dlg, 0x111, [IntPtr]2, [IntPtr]::Zero) }  # IDCANCEL
    $closed = Wait-Until { (& $box) -eq [IntPtr]::Zero } 3000
    $enabled = Wait-Until { [W]::IsWindowEnabled($script:main) } 3000
    $status = ''; $null = Wait-Until { ($script:status = Get-Status) -match 'denied' } 3000; $status = $script:status
    $null = Send-Command 4
    $onRefresh = Wait-Until { (& $box) -ne [IntPtr]::Zero } 2000
    if ($onRefresh) { $null = [W]::PostMessage((& $box), 0x111, [IntPtr]2, [IntPtr]::Zero) }
    $d = "at start asked=$atStart; typed: asked=$asked owned by the window=$owner window disabled=$disabled title '$title'; Cancel: closed=$closed window enabled=$enabled status '$status'; F5 asked=$onRefresh alive=$(-not $script:cur.HasExited)$(if ($script:token) { "; standard user's token: $script:token" })"
    if (-not $atStart -and $asked -and $owner -and $disabled -and $title -eq (Split-Path $dir -Leaf) -and $closed -and $enabled -and $status -match 'denied' -and -not $onRefresh -and -not $script:cur.HasExited) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; $null = icacls $dir /reset /t /q; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'live-update-folder-gone' {
  # The folder shown is deleted elsewhere: the tab goes to its nearest parent that exists (a change notification, as
  # F5 and a removed drive would), and Back still holds the place.
  $dir = Join-Path $env:TEMP "rexplorer-smoke-gone-$PID"
  $dead = Join-Path $dir 'a\b'
  New-Item -ItemType Directory -Path $dead -Force | Out-Null
  try {
    if (-not (Launch-Fresh $dead)) { return @('FAIL', 'no main window within 5 s') }
    if (-not (Wait-Until { (Get-Title $script:main) -eq 'b - rexplorer' } 5000)) { return @('FAIL', "not on the folder: '$(Get-Title $script:main)'") }
    Start-Sleep -Milliseconds 500
    Remove-Item (Join-Path $dir 'a') -Recurse -Force
    $leaf = Split-Path $dir -Leaf
    $moved = Wait-Until { (Get-Title $script:main) -eq "$leaf - rexplorer" } 5000
    $byWatch = $moved
    # F5 leads to the same code.
    if (-not $moved) { $null = Send-Command 4; $moved = Wait-Until { (Get-Title $script:main) -eq "$leaf - rexplorer" } 5000 }
    $box = [W]::FindOfProcess([uint32]$script:cur.Id, '#32770')
    $d = "after deleting a\b and a: by the change watch=$byWatch; title '$(Get-Title $script:main)', status '$(Get-Status)', message box=$($box -ne [IntPtr]::Zero)"
    if ($moved -and $box -eq [IntPtr]::Zero) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'session-restart-flag' {
  # Windows starts the app with --restart after a restart for an update (RegisterApplicationRestart): the saved tabs
  # come back, the active one active, though restore_tabs is off (a fresh profile's default). A run on a scratch
  # registry (this script's) never registers, so no smoke process can come back after a restart.
  $a = Join-Path $env:TEMP "rexplorer-smoke-restart-a-$PID"; $b = Join-Path $env:TEMP "rexplorer-smoke-restart-b-$PID"
  New-Item -ItemType Directory -Path $a, $b -Force | Out-Null
  $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
  New-Profile $script:fake
  $ses = Join-Path $script:fake 'rexplorer\session.txt'
  Set-Content -Path $ses -Value "tab=$a`r`ntab=$b`r`nactive=1`r`n"
  $appdata = $env:APPDATA
  try {
    $env:APPDATA = $script:fake
    $script:cur = Start-Process -FilePath $Exe -ArgumentList '--restart' -PassThru; $null = $script:cur.Handle
    $script:main = Get-Main $script:cur
  } finally { $env:APPDATA = $appdata }
  try {
    if ($script:main -eq [IntPtr]::Zero) { return @('FAIL', 'no main window within 5 s') }
    $active = Wait-Until { (Get-Title $script:main) -eq "$(Split-Path $b -Leaf) - rexplorer" } 5000
    $null = Send-Command 31  # Ctrl+1
    $first = Wait-Until { (Get-Title $script:main) -eq "$(Split-Path $a -Leaf) - rexplorer" } 3000
    # A tab switch saves the session, which is where a window registers.
    $saved = Wait-Until { (Get-Content -LiteralPath $ses -Raw) -match 'format=' } 5000
    $sb = New-Object System.Text.StringBuilder 1100; [uint32]$size = 1100; [uint32]$flags = 0
    $hr = [W]::GetApplicationRestartSettings($script:cur.Handle, $sb, [ref]$size, [ref]$flags)
    $d = "second tab active=$active, first tab there=$first; session saved=$saved; restart registration 0x{0:X8} (want not found)" -f $hr
    if ($active -and $first -and $saved -and $hr -ne 0) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $a, $b -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'session-damaged-settings' {
  # A settings.ini that is not text: rexplorer starts with the defaults, says so once, and leaves the file as it was
  # with a copy in settings.ini.bad. A setting changed then (Compact view) is saved and there after a restart; the copy
  # stays.
  $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
  New-Profile $script:fake
  $ini = Join-Path $script:fake 'rexplorer\settings.ini'
  $bytes = [byte[]](0xFF, 0x00, 0x13, 0x37, 0xC3, 0x28, 0x0A)
  [IO.File]::WriteAllBytes($ini, $bytes)
  $appdata = $env:APPDATA
  try {
    $env:APPDATA = $script:fake
    try { $up = Launch 'C:\Windows' } finally { $env:APPDATA = $appdata }
    if (-not $up) { return @('FAIL', 'no main window within 5 s') }
    $script:dlg = [IntPtr]::Zero
    $null = Wait-Until { $script:dlg = [W]::FindOfProcess([uint32]$script:cur.Id, '#32770'); $script:dlg -ne [IntPtr]::Zero -and (Box-Text $script:dlg) -match 'settings\.ini\.bad' } 5000
    $text = if ($script:dlg -ne [IntPtr]::Zero) { Box-Text $script:dlg } else { '' }
    if ($script:dlg -ne [IntPtr]::Zero) { $null = [W]::PostMessage($script:dlg, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
    $null = Wait-Until { (Get-Title $script:main) -eq 'Windows - rexplorer' } 5000
    Stop-App $script:cur; Start-Sleep -Milliseconds 300
    $kept = [Convert]::ToBase64String([IO.File]::ReadAllBytes($ini)) -eq [Convert]::ToBase64String($bytes)
    $copy = (Test-Path "$ini.bad") -and [Convert]::ToBase64String([IO.File]::ReadAllBytes("$ini.bad")) -eq [Convert]::ToBase64String($bytes)
    # A second start says nothing: the copy is already there.
    $env:APPDATA = $script:fake
    try { $null = Launch 'C:\Windows' } finally { $env:APPDATA = $appdata }
    $again = Wait-Until { [W]::FindOfProcess([uint32]$script:cur.Id, '#32770') -ne [IntPtr]::Zero } 2500
    $title = Get-Title $script:main
    $null = Send-Command 77
    $saved = Wait-Until { [IO.File]::ReadAllText($ini) -match '(?m)^compact_view=true' } 3000
    Stop-App $script:cur; Start-Sleep -Milliseconds 300
    $env:APPDATA = $script:fake
    try { $null = Launch 'C:\Windows' } finally { $env:APPDATA = $appdata }
    $null = Wait-Until { (Get-Title $script:main) -eq 'Windows - rexplorer' } 5000
    $saved = $saved -and [IO.File]::ReadAllText($ini) -match '(?m)^compact_view=true'
    $still = [Convert]::ToBase64String([IO.File]::ReadAllBytes("$ini.bad")) -eq [Convert]::ToBase64String($bytes)
    $d = "box: '$text'; file kept=$kept; settings.ini.bad=$copy; a box on the second start=$again; title '$title'; a changed setting saved and kept by a restart=$saved, the copy still there=$still"
    if ($text -match 'settings\.ini\.bad' -and $kept -and $copy -and -not $again -and $saved -and $still) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'address-control-panel' {
  # Control Panel's CompareIDs is not a total order: the standard sort panicked on it (exit 0xC0000409). The shared sort
  # (core folder.rs stable_sort_by) takes any answer. Its All Items view sorts the most rows.
  try {
    $out = @()
    foreach ($place in 'shell:ControlPanelFolder', 'shell:::{21EC2020-3AEA-1069-A2DD-08002B30309D}') {
      if (-not (Launch-Fresh $place)) { return @('FAIL', "${place}: no main window within 5 s") }
      $null = Wait-Until { (Get-Count $script:main) -ge 1 } 5000
      Start-Sleep -Seconds 2; $script:cur.Refresh()
      $alive = -not $script:cur.HasExited
      $out += "$place alive=$alive count=$(if ($alive) { Get-Count $script:main } else { "exit 0x{0:X8}" -f $script:cur.ExitCode })"
      if (-not $alive) { return @('FAIL', ($out -join '; ')) }
      Remove-Fresh
    }
    @('PASS', ($out -join '; '))
  } finally { Remove-Fresh }
}

Run-Check 'install-scratch' {
  # --install, --register by the installed copy, then --uninstall against a scratch install folder and a scratch
  # registry base (never the real HKCU Classes, App Paths, Uninstall key or Start menu): the undocumented
  # REXPLORER_INSTALL_DIR / REXPLORER_REG_BASE overrides.
  # The overrides are set for the whole run (top of the script); an exe that does not know them would write the
  # real ones, so it is not run at all.
  if (-not [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($Exe)).Contains('REXPLORER_REG_BASE')) { return @('FAIL', "$Exe has no REXPLORER_REG_BASE override; not run against the real registry") }
  $root = $ScratchInstall
  $dir = $env:REXPLORER_INSTALL_DIR
  $hk = "HKCU:\$ScratchReg"
  $clsid = '{52205fd8-5dfb-447d-801a-d0b52f2e83e1}'
  $keys = @('Classes\Folder\shell\open\command', 'Classes\Directory\shell\open\command', 'Classes\Drive\shell\open\command',
    "Classes\CLSID\$clsid\shell\open\command", "Classes\CLSID\$clsid\shell\opennewwindow\command",
    'Microsoft\Windows\CurrentVersion\App Paths\explorer.exe')
  $arp = "$hk\Microsoft\Windows\CurrentVersion\Uninstall\rexplorer"
  $startLnk = Join-Path $env:REXPLORER_PROGRAMS_DIR 'rexplorer.lnk'; $deskLnk = Join-Path $env:REXPLORER_STARTUP_DIR 'rexplorer desktop menu.lnk'
  Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Path $env:REXPLORER_PROGRAMS_DIR, $env:REXPLORER_STARTUP_DIR -Force | Out-Null
  try {
    # The standalone install: the program, its Start menu shortcut and Apps and Features entry, no association. Its
    # question's "Look for new versions" box, ticked, turns the check on in the profile.
    $ini = Join-Path $env:APPDATA 'rexplorer\settings.ini'
    $was = (Test-Path $ini) -and (Get-Content -Raw $ini) -match '(?m)^check_updates=true'
    $script:question = ''
    $r = Run-WithBox '--install' 'the running copy is replaced' -Tick
    # Nothing installed: the steps below have no copy to run.
    if ($r[0] -ne 0) { return @('FAIL', "install exit=$($r[0]): $($r[1])") }
    $asked = -not $was -and (Get-Content -Raw $ini) -match '(?m)^check_updates=true'
    $early = @($keys | Where-Object { Test-Path -LiteralPath "$hk\$_" })
    $u0 = (Get-ItemProperty -LiteralPath $arp -ErrorAction SilentlyContinue).UninstallString
    $files = (Test-Path (Join-Path $dir 'rexplorer.exe')) -and (Test-Path (Join-Path $dir 'install.txt')) -and (Test-Path $startLnk)
    $desk0 = Test-Path $deskLnk
    # Then the take-over, run by the installed copy as master-install.ps1 does.
    $g = Run-WithBox '--register' 'Make rexplorer the default file manager' (Join-Path $dir 'rexplorer.exe')
    $missing = @($keys | Where-Object { -not ((Get-ItemProperty -LiteralPath "$hk\$_" -ErrorAction SilentlyContinue).'(default)' -like "*$dir*") })
    $desk = Test-Path $deskLnk
    $u = Run-WithBox '--uninstall' 'Uninstall rexplorer'
    $left = @(@($hk, $dir, $startLnk, $deskLnk) | Where-Object { Test-Path -LiteralPath $_ })
    if (-not $TestRootExisted -and (Test-Path 'HKCU:\Software\rexplorer-test')) { $left += 'HKCU:\Software\rexplorer-test' }
    $d = "install exit=$($r[0]) question: [$script:question] exe+install.txt+Start shortcut=$files check_updates turned on by its question=$asked desktop shortcut=$desk0 association keys after install=[$($early -join ', ')] UninstallString=$u0; register exit=$($g[0]) missing keys=[$($missing -join ', ')] desktop shortcut=$desk; uninstall exit=$($u[0]) left=[$($left -join ', ')]"
    if ($r[0] -eq 0 -and $files -and $asked -and -not $desk0 -and $early.Count -eq 0 -and $u0 -like '*--uninstall --quiet' -and $g[0] -eq 0 -and $missing.Count -eq 0 -and $desk -and $u[0] -eq 0 -and $left.Count -eq 0) { @('PASS', "install: exe + Start shortcut + Apps entry only; --register: 6 keys + desktop shortcut; all gone after --uninstall; $d") }
    else { @('FAIL', "$d; install box: $($r[1]); register box: $($g[1]); uninstall box: $($u[1])") }
  } finally {
    # The ticked box turned the check on in the shared scratch profile: off again, so no later launch asks GitHub.
    if ($ini -and (Test-Path $ini)) { [IO.File]::WriteAllText($ini, ((Get-Content -Raw $ini) -replace '(?m)^check_updates=true', 'check_updates=false')) }
    Remove-Item -LiteralPath $hk -Recurse -Force -ErrorAction SilentlyContinue
    if (-not $TestRootExisted) { Remove-Item 'HKCU:\Software\rexplorer-test' -Recurse -Force -ErrorAction SilentlyContinue }
    Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Path $env:REXPLORER_PROGRAMS_DIR, $env:REXPLORER_STARTUP_DIR -Force | Out-Null
  }
}

Run-Check 'install-scripts' {
  # The two installers the user runs: master-install.ps1 (install.ps1, a .reg backup, then --register) and
  # restore-explorer.ps1 -RemoveProgram, which needs no working exe. Same scratch folders and registry base as above,
  # passed as parameters; they run in a child PowerShell so their environment changes stay there.
  $root = $ScratchInstall; $dir = $env:REXPLORER_INSTALL_DIR; $hk = "HKCU:\$ScratchReg"
  if ($ScratchReg -notlike 'Software\rexplorer-test\*' -or $dir -notlike '*rexplorer-smoke-*') { return @('FAIL', "not a scratch target: $ScratchReg $dir") }
  $startLnk = Join-Path $env:REXPLORER_PROGRAMS_DIR 'rexplorer.lnk'; $deskLnk = Join-Path $env:REXPLORER_STARTUP_DIR 'rexplorer desktop menu.lnk'
  $ps = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
  $common = @('-InstallDir', "`"$dir`"", '-RegBase', "`"$ScratchReg`"", '-ProgramsDir', "`"$env:REXPLORER_PROGRAMS_DIR`"", '-StartupDir', "`"$env:REXPLORER_STARTUP_DIR`"", '-Quiet')
  $run = { param($script, $more) $p = Start-Process -FilePath $ps -ArgumentList (@('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$(Join-Path $PSScriptRoot $script)`"") + $more + $common) -WindowStyle Hidden -Wait -PassThru; $p.ExitCode }
  Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Path $env:REXPLORER_PROGRAMS_DIR, $env:REXPLORER_STARTUP_DIR -Force | Out-Null
  $backups = Join-Path $env:LOCALAPPDATA 'rexplorer\backup'
  $before = @(Get-ChildItem $backups -Filter '*.reg' -ErrorAction SilentlyContinue).Count
  try {
    # -NoCheckUpdates reaches the exe through install.ps1: check_updates=false in the profile, whatever it was.
    $ini = Join-Path $env:APPDATA 'rexplorer\settings.ini'
    if (Test-Path $ini) { [IO.File]::WriteAllText($ini, ((Get-Content -Raw $ini) -replace '(?m)^check_updates=false', 'check_updates=true')) }
    $m = & $run 'master-install.ps1' @('-Exe', "`"$Exe`"", '-NoImport', '-NoCheckUpdates')
    $off = (Test-Path $ini) -and (Get-Content -Raw $ini) -match '(?m)^check_updates=false'
    $keys = @('Classes\Folder\shell\open\command', 'Classes\Directory\shell\open\command', 'Classes\Drive\shell\open\command') | Where-Object { (Get-ItemProperty -LiteralPath "$hk\$_" -ErrorAction SilentlyContinue).'(default)' -like "*$dir*" }
    $made = (Test-Path (Join-Path $dir 'rexplorer.exe')) -and (Test-Path $startLnk) -and (Test-Path $deskLnk) -and (Test-Path "$hk\Microsoft\Windows\CurrentVersion\Uninstall\rexplorer")
    $bak = @(Get-ChildItem $backups -Filter '*.reg' -ErrorAction SilentlyContinue).Count -gt $before
    $r = & $run 'restore-explorer.ps1' @('-RemoveProgram')
    # The base key itself stays (on the real base it is HKCU\Software): only something under it counts.
    $base = Get-Item -LiteralPath $hk -ErrorAction SilentlyContinue
    $left = @(@($dir, $startLnk, $deskLnk) | Where-Object { Test-Path -LiteralPath $_ })
    if ($base -and ($base.SubKeyCount -or $base.ValueCount)) { $left += "$hk (not empty)" }
    $d = "master-install exit=$m (exe, both shortcuts, Apps entry=$made; $(@($keys).Count)/3 folder keys; .reg backup=$bak; check_updates=false=$off); restore-explorer -RemoveProgram exit=$r left=[$($left -join ', ')]"
    if ($m -eq 0 -and $made -and @($keys).Count -eq 3 -and $bak -and $off -and $r -eq 0 -and $left.Count -eq 0) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally {
    # A failed install leaves the check on: no later smoke check may ask GitHub for a version.
    if ($ini -and (Test-Path $ini)) { [IO.File]::WriteAllText($ini, ((Get-Content -Raw $ini) -replace '(?m)^check_updates=true', 'check_updates=false')) }
    Remove-Item -LiteralPath $hk -Recurse -Force -ErrorAction SilentlyContinue
    if (-not $TestRootExisted) { Remove-Item 'HKCU:\Software\rexplorer-test' -Recurse -Force -ErrorAction SilentlyContinue }
    Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Path $env:REXPLORER_PROGRAMS_DIR, $env:REXPLORER_STARTUP_DIR -Force | Out-Null
  }
}

Run-Check 'explorer-args' {
  # explorer.exe's own argument forms, as programs pass them once rexplorer answers for explorer.exe.
  $dir = Join-Path $env:TEMP "rexplorer-smoke-args-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  $file = Join-Path $dir 'pick.txt'; Set-Content -Path $file -Value 'x'
  $want = "$(Split-Path $dir -Leaf) - rexplorer"
  $out = @(); $ok = $true
  try {
    # Start-App quotes the argument: "<dir>\" reaches the exe as <dir>" (the trailing-quote artefact).
    # An unknown switch is skipped, and an /idlist that names a path is that path, as Windows' own commands write it.
    $before = (Get-Explorers).Count
    foreach ($arg in @("/select,$file", "/e,$dir", "$dir\", "/zzz,$dir", "/separate,/idlist,:0:0,$dir")) {
      if (-not (Launch $arg)) { $ok = $false; $out += "'$arg': no window"; continue }
      $titled = Wait-Until { (Get-Title $script:main) -eq $want -and (Get-Count $script:main) -eq 1 } 4000
      if ($arg -like '/select,*') { $titled = $titled -and (Wait-Until { [int][W]::SendMessage((Get-List $script:main), 0x1032, [IntPtr]::Zero, [IntPtr]::Zero) -eq 1 } 2000) }
      $sel = [int][W]::SendMessage((Get-List $script:main), 0x1032, [IntPtr]::Zero, [IntPtr]::Zero)
      if (-not $titled) { $ok = $false }
      $out += "'$arg' -> '$(Get-Title $script:main)' selected=$sel"
      Stop-App $script:cur; Start-Sleep -Milliseconds 200
    }
    $opened = (Get-Explorers).Count - $before
    $out += "new Explorer windows=$opened"
    if ($opened -gt 0) { $ok = $false }
    if ($ok) { @('PASS', ($out -join '; ')) } else { @('FAIL', ($out -join '; ')) }
  } finally {
    Stop-App $script:cur; Start-Sleep -Milliseconds 200; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
  }
}

# "Show in folder" (SHOpenFolderAndSelectItems) as other programs ask it. REXPLORER_FOLDER_HANDLER=1, read only for
# tests, makes the window answer as if rexplorer were the registered folder handler: it is listed in the shell's
# window list at its folder; one file, then three, end up selected; after WM_CLOSE nothing is listed there. The API is
# called only while that listing is this process's window: with none it would start the user's folder handler.
Run-Check 'show-in-folder' {
  $dir = Join-Path $env:TEMP "rexplorer-smoke-show-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  foreach ($n in 'a.txt', 'b.txt', 'c.txt', 'd.txt') { Set-Content -Path (Join-Path $dir $n) -Value $n }
  try {
    $env:REXPLORER_FOLDER_HANDLER = '1'
    try { $up = Launch $dir } finally { Remove-Item Env:REXPLORER_FOLDER_HANDLER -ErrorAction SilentlyContinue }
    if (-not $up) { return @('FAIL', 'no window') }
    $list = Get-List $script:main
    $null = Wait-Until { (Get-Count $script:main) -eq 4 } 5000
    $listed = { [W]::ShownAt($dir) -eq $script:main }
    if (-not (Wait-Until $listed 5000)) { return @('FAIL', "not listed at its folder (listed: $([W]::ShownAt($dir)))") }
    $picked = { $rows = Get-RowNames $list; $sel = Get-SelectedRows $list; ($sel | ForEach-Object { [IO.Path]::GetFileNameWithoutExtension($rows[$_]) }) -join ',' }
    $out = @()
    foreach ($ask in @('b.txt'), @('a.txt', 'c.txt', 'd.txt')) {
      if (-not (& $listed)) { return @('FAIL', (($out + 'no longer listed') -join '; ')) }
      $want = ($ask | ForEach-Object { [IO.Path]::GetFileNameWithoutExtension($_) }) -join ','
      $sw = [Diagnostics.Stopwatch]::StartNew(); $hr = [W]::ShowItems($dir, [string[]]$ask); $ms = $sw.ElapsedMilliseconds
      $ok = Wait-Until { (& $picked) -eq $want } 3000
      $out += "asked $want hr=$hr in $ms ms, selected $(& $picked)"
      if (-not $ok -or $hr -ne 0) { return @('FAIL', ($out -join '; ')) }
    }
    # A rename being typed is dropped, not saved half done.
    $edit = [W]::SendMessage($list, 0x1076, [IntPtr]0, [IntPtr]::Zero)
    if ($edit -eq [IntPtr]::Zero) { return @('FAIL', (($out + 'no rename box') -join '; ')) }
    $null = [W]::SendText($edit, 0x0C, [IntPtr]::Zero, 'half.txt')
    $null = [W]::ShowItems($dir, [string[]]@('d.txt'))
    $ok = (Wait-Until { (& $picked) -eq 'd' } 3000) -and (Test-Path (Join-Path $dir 'a.txt')) -and -not (Test-Path (Join-Path $dir 'half.txt'))
    $out += "asked d while a rename was typed: selected $(& $picked), nothing renamed=$ok"
    if (-not $ok) { return @('FAIL', ($out -join '; ')) }
    $null = [W]::PostMessage($script:main, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
    $closed = $script:cur.WaitForExit(5000)
    $gone = [W]::ShownAt($dir) -eq [IntPtr]::Zero
    $out += "closed=$closed unlisted=$gone"
    if ($closed -and $gone) { @('PASS', ($out -join '; ')) } else { @('FAIL', ($out -join '; ')) }
  } finally {
    Stop-App $script:cur; Start-Sleep -Milliseconds 200; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
  }
}

# Accessibility walk (#25): every focusable or interactive object must have a name. It reads MSAA (what UIA's MSAA
# proxy and screen readers get from these controls): the managed System.Windows.Automation client, called from this
# script, sees no control's children (#118, see $ManagedKids), so a walk through it passes on an empty tree.
# Excluded, by window class, with the reason:
$A11yExclude = @{
  'ScrollBar'        = 'native scroll bars: Windows names their parts, not the bar'
  'SHELLDLL_DefView' = 'the embedded Explorer view, for folders rexplorer cannot list'
  'DirectUIHWND'     = 'the inside of that Explorer view'
}
Add-Type -AssemblyName Accessibility
Add-Type -ReferencedAssemblies Accessibility @'
using System; using System.Runtime.InteropServices; using System.Collections.Generic; using Accessibility;
public static class Msaa {
  [DllImport("oleacc.dll")] static extern int AccessibleObjectFromWindow(IntPtr h, uint id, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out object o);
  [DllImport("oleacc.dll")] static extern int AccessibleChildren(IAccessible p, int start, int n, [Out] object[] kids, out int got);
  static string Name(IAccessible a, object id) { try { return a.get_accName(id) ?? ""; } catch { return ""; } }
  static int State(IAccessible a, object id) { try { return Convert.ToInt32(a.get_accState(id)); } catch { return 0; } }
  static int Role(IAccessible a, object id) { try { return Convert.ToInt32(a.get_accRole(id)); } catch { return 0; } }
  // Roles a user acts on: buttons, menu buttons, check and radio boxes, combo, list / tab / tree items, text, menu items.
  static readonly HashSet<int> Interactive = new HashSet<int> { 43, 57, 56, 44, 45, 46, 34, 37, 36, 42, 12, 25 };
  // "name | description | value" of each child of the window's own object (a list's rows).
  public static List<string> Rows(IntPtr h) {
    var rows = new List<string>();
    Guid g = new Guid("618736E0-3C3D-11CF-810C-00AA00389B71"); object o;
    if (AccessibleObjectFromWindow(h, 0xFFFFFFFC, ref g, out o) != 0 || o == null) return rows;
    var a = (IAccessible)o;
    int n = 0; try { n = a.accChildCount; } catch {}
    var kids = new object[Math.Min(n, 500)]; int got; AccessibleChildren(a, 0, kids.Length, kids, out got);
    for (int i = 0; i < got; i++) {
      var ka = kids[i] as IAccessible; object id = ka != null ? (object)0 : kids[i]; var owner = ka ?? a;
      string d = ""; try { d = owner.get_accDescription(id) ?? ""; } catch {}
      string v = ""; try { v = owner.get_accValue(id) ?? ""; } catch {}
      rows.Add(Name(owner, id) + " | " + d + " | " + v);
    }
    return rows;
  }
  // How many children of the window's own object are objects of their own (IAccessible), not child ids: NVDA reads a
  // position ("3 of 12") only from an object's IAccessible2, which a child id cannot have.
  public static int Objects(IntPtr h) {
    Guid g = new Guid("618736E0-3C3D-11CF-810C-00AA00389B71"); object o;
    if (AccessibleObjectFromWindow(h, 0xFFFFFFFC, ref g, out o) != 0 || o == null) return -1;
    var a = (IAccessible)o;
    int n = 0; try { n = a.accChildCount; } catch {}
    var kids = new object[Math.Min(n, 500)]; int got; AccessibleChildren(a, 0, kids.Length, kids, out got);
    int objects = 0; for (int i = 0; i < got; i++) if (kids[i] is IAccessible) objects++;
    return objects;
  }
  // "<what> role=<n>" for the window's own object and each visible child that is focusable or interactive and has no name.
  public static List<string> Unnamed(IntPtr h) {
    var bad = new List<string>();
    Guid g = new Guid("618736E0-3C3D-11CF-810C-00AA00389B71"); object o;
    if (AccessibleObjectFromWindow(h, 0xFFFFFFFC, ref g, out o) != 0 || o == null) return bad;
    var a = (IAccessible)o;
    if ((State(a, 0) & 0x100000) != 0 && Name(a, 0).Trim() == "") bad.Add("self role=" + Role(a, 0));
    int n = 0; try { n = a.accChildCount; } catch {}
    if (n == 0) return bad;
    var kids = new object[Math.Min(n, 2000)]; int got; AccessibleChildren(a, 0, kids.Length, kids, out got);
    for (int i = 0; i < got; i++) {
      var ka = kids[i] as IAccessible; object id = ka != null ? (object)0 : kids[i]; var owner = ka ?? a;
      int st = State(owner, id);
      if ((st & 0x8000) != 0) continue; // invisible
      if (((st & 0x100000) != 0 || Interactive.Contains(Role(owner, id))) && Name(owner, id).Trim() == "") bad.Add("child " + kids[i] + " role=" + Role(owner, id));
    }
    return bad;
  }
}
'@
# The unnamed objects under window `h`: its visible child windows and their MSAA children, one description each.
function Get-Unnamed($h) {
  $bad = @()
  $kids = New-Object System.Collections.Generic.List[IntPtr]
  $null = [W]::EnumChildWindows($h, { param($c, $l) $kids.Add($c); $true }, [IntPtr]::Zero)
  foreach ($c in $kids) {
    if (-not [W]::IsWindowVisible($c)) { continue }
    $sb = New-Object System.Text.StringBuilder 128; $null = [W]::GetClassName($c, $sb, 128); $cls = $sb.ToString()
    $skip = $A11yExclude.ContainsKey($cls)
    for ($p = [W]::GetAncestorParent($c); -not $skip -and $p -ne [IntPtr]::Zero -and $p -ne $h; $p = [W]::GetAncestorParent($p)) {
      $sb = New-Object System.Text.StringBuilder 128; $null = [W]::GetClassName($p, $sb, 128); $skip = $A11yExclude.ContainsKey($sb.ToString())
    }
    if ($skip) { continue }
    foreach ($b in [Msaa]::Unnamed($c)) { $bad += "$cls $b" }
  }
  $bad  # one line each down the pipeline; callers wrap it in @()
}

# Every window of ours stays inside its monitor's work area at the largest Windows text size (225 %, forced with
# REXPLORER_TEXT_SCALE so no Windows setting changes), and one whose content is larger scrolls to its last control.
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class Fit {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct MI { public int cb; public RECT mon; public RECT work; public uint flags; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h, uint f);
  [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr m, ref MI mi);
  [DllImport("user32.dll")] static extern int MapWindowPoints(IntPtr from, IntPtr to, ref RECT r, int n);
  [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h, int id);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  delegate bool Cb(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Cb cb, IntPtr l);
  // A visible top-level window of process `pid` with class `cls`.
  public static IntPtr Top(uint pid, string cls) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); var s = new StringBuilder(128); GetClassName(h, s, 128); if (p == pid && IsWindowVisible(h) && s.ToString() == cls) { found = h; return false; } return true; }, IntPtr.Zero);
    return found;
  }
  // "" when the window lies inside its monitor's work area, else the two rectangles.
  public static string Outside(IntPtr h) {
    RECT r; GetWindowRect(h, out r); var mi = new MI(); mi.cb = Marshal.SizeOf(typeof(MI)); GetMonitorInfo(MonitorFromWindow(h, 2), ref mi);
    bool inside = r.L >= mi.work.L && r.T >= mi.work.T && r.R <= mi.work.R && r.B <= mi.work.B;
    return inside ? "" : String.Format("({0},{1})-({2},{3}) outside ({4},{5})-({6},{7})", r.L, r.T, r.R, r.B, mi.work.L, mi.work.T, mi.work.R, mi.work.B);
  }
  // Whether all of dialog control `id` shows in the dialog's client area.
  public static bool Shown(IntPtr dlg, int id) {
    RECT r, c; IntPtr ch = GetDlgItem(dlg, id); if (ch == IntPtr.Zero) return false;
    GetWindowRect(ch, out r); MapWindowPoints(IntPtr.Zero, dlg, ref r, 2); GetClientRect(dlg, out c);
    return Math.Min(r.L, r.R) >= 0 && r.T >= 0 && Math.Max(r.L, r.R) <= c.R && r.B <= c.B;
  }
}
"@
Run-Check 'fit' {
  $env:REXPLORER_TEXT_SCALE = '225'
  try { $up = Launch-Fresh 'C:\Windows\Web' } finally { Remove-Item Env:REXPLORER_TEXT_SCALE -ErrorAction SilentlyContinue }
  try {
    if (-not $up) { return @('FAIL', 'no main window within 5 s') }
    Start-Sleep -Milliseconds 800
    $bad = @(); $seen = @()
    # CMD_FOLDER_OPTIONS 52, CMD_CONNECT 17, CMD_PALETTE 14; OK is control 1 in the two dialogs.
    foreach ($w in @(@{ cmd = 52; cls = 'RexFolderOptions'; ok = 1 }, @{ cmd = 17; cls = 'RexConnect'; ok = 1 }, @{ cmd = 14; cls = 'RexPalette'; ok = 0 })) {
      $null = Send-Command $w.cmd
      $script:dlg = [IntPtr]::Zero
      $null = Wait-Until { $script:dlg = [Fit]::Top([uint32]$script:cur.Id, $w.cls); $script:dlg -ne [IntPtr]::Zero } 5000
      if ($script:dlg -eq [IntPtr]::Zero) { $bad += "$($w.cls) did not open"; continue }
      Start-Sleep -Milliseconds 400
      $out = [Fit]::Outside($script:dlg)
      if ($out) { $bad += "$($w.cls) $out" }
      if ($w.ok) {
        $before = [Fit]::Shown($script:dlg, $w.ok)
        # WM_VSCROLL SB_BOTTOM and WM_HSCROLL SB_RIGHT: the end of the content, where OK is.
        $null = [W]::SendMessage($script:dlg, 0x115, [IntPtr]7, [IntPtr]::Zero); $null = [W]::SendMessage($script:dlg, 0x114, [IntPtr]7, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 200
        if (-not [Fit]::Shown($script:dlg, $w.ok)) { $bad += "$($w.cls): OK is not reachable by scrolling" }
        $seen += "$($w.cls) (OK in view at once: $before)"
      } else { $seen += $w.cls }
      # WM_CLOSE; the palette closes on the command that opened it.
      $null = [W]::PostMessage($script:dlg, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
      if (-not $w.ok) { $null = Send-Command $w.cmd }
      $null = Wait-Until { [Fit]::Top([uint32]$script:cur.Id, $w.cls) -eq [IntPtr]::Zero } 3000
    }
    if ($bad.Count) { return @('FAIL', ($bad -join '; ')) }
    @('PASS', ('at Text size 225 % inside the work area: ' + ($seen -join ', ')))
  } finally { Remove-Fresh }
}

# This PC as Explorer shows it: Tiles in groups, the drives and no user folders, and the free space of C: in the
# accessible text of its row, within 1 GB of what the system says.
function ConvertFrom-Size($n, $unit) { [double]($n -replace ',', '.') * [Math]::Pow(1024, @('B', 'KB', 'MB', 'GB', 'TB').IndexOf($unit)) }
Run-Check 'this-pc' {
  try {
    if (-not (Launch-Fresh 'shell:MyComputerFolder')) { return @('FAIL', 'no main window within 5 s') }
    $list = Get-List $script:main
    $null = Wait-Until { (Get-Count $script:main) -ge 1 } 5000
    $view = [int][W]::SendMessage($list, 0x108F, [IntPtr]::Zero, [IntPtr]::Zero)  # LVM_GETVIEW: 4 is tiles
    $groups = [int][W]::SendMessage($list, 0x1098, [IntPtr]::Zero, [IntPtr]::Zero)  # LVM_GETGROUPCOUNT
    $names = Get-RowNames $list
    $c = @($names | Where-Object { $_ -match '\(C:\)' })
    # The user folders by the names this Windows gives them (Documentos, Descargas...).
    $sh = New-Object -ComObject Shell.Application
    $known = @('Personal', 'My Music', 'My Pictures', 'My Video', 'Downloads', 'Desktop' | ForEach-Object { $sh.NameSpace("shell:$_").Self.Name } | Where-Object { $_ })
    $user = @($names | Where-Object { $known -contains $_ })
    $drive = [IO.DriveInfo]'C'
    $re = '([\d.,]+)\s*(B|KB|MB|GB|TB)\s+free of\s+([\d.,]+)\s*(B|KB|MB|GB|TB)'
    $row = ''
    $null = Wait-Until { $script:row = @([Msaa]::Rows($list) | Where-Object { $_ -match '\(C:\)' -and $_ -match $re })[0]; [bool]$script:row } 6000
    $text = [string]$script:row
    $d = "view=$view groups=$groups rows=$($names.Count) C: rows=$($c.Count) user folders=$($user.Count); C: reads '$text'"
    if (-not $text -or $text -notmatch $re) { return @('FAIL', $d) }
    $free = ConvertFrom-Size $Matches[1] $Matches[2]; $total = ConvertFrom-Size $Matches[3] $Matches[4]
    $d += "; free $([Math]::Round($free / 1GB, 1)) GB vs $([Math]::Round($drive.TotalFreeSpace / 1GB, 1)) GB, total $([Math]::Round($total / 1GB, 1)) GB vs $([Math]::Round($drive.TotalSize / 1GB, 1)) GB"
    # The app leaves out This PC's NameSpace folders marked HiddenByDefault (folder.rs); Windows 11 marks the user
    # folders, the Windows 10 generation lists them.
    $ns = 'SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace'
    $hides = @(foreach ($r in 'HKLM:', 'HKCU:') { Get-ChildItem "$r\$ns" -ErrorAction SilentlyContinue | Where-Object { $_.GetValue('HiddenByDefault') -eq 1 } }).Count -gt 0
    $userOk = if ($hides) { $user.Count -eq 0 } else { $user.Count -gt 0 }
    if ($view -eq 4 -and $groups -ge 1 -and $text -notmatch ':\s*;' -and $c.Count -eq 1 -and $userOk -and [Math]::Abs($free - $drive.TotalFreeSpace) -lt 1GB -and [Math]::Abs($total - $drive.TotalSize) -lt 1GB) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

# Network keeps the window answering while its devices are collected (a WM_NULL every 100 ms for 10 s, the slowest
# answer under 300 ms), and says it is searching. A PC with no devices passes too.
Run-Check 'network' {
  try {
    if (-not (Launch-Fresh 'shell:NetworkPlacesFolder')) { return @('FAIL', 'no main window within 5 s') }
    $worst = 0; $searching = $false; $sw = [Diagnostics.Stopwatch]::StartNew(); $n = 0
    while ($sw.ElapsedMilliseconds -lt 10000) {
      $one = [Diagnostics.Stopwatch]::StartNew(); $null = [W]::SendMessage($script:main, 0, [IntPtr]::Zero, [IntPtr]::Zero); $worst = [Math]::Max($worst, $one.ElapsedMilliseconds); $n++
      if (-not $searching -and (Get-Status) -match 'Searching for devices') { $searching = $true }
      Start-Sleep -Milliseconds 100
    }
    $d = "$n pings, slowest $worst ms; status says searching=$searching; $(Get-Count $script:main) items; status '$(Get-Status)'"
    if ($worst -lt 300 -and ($searching -or (Get-Status) -match 'No devices found')) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

# A share whose host does not exist keeps the window answering (a WM_NULL every 100 ms, each answered within 300 ms)
# until Windows gives up, then says it cannot open it; a reachable share and a drive letter mapped to it list their
# items. Only on a CI runner, and not even listed elsewhere: an unknown host name is broadcast on the local network,
# where a poisoner could answer and get an NTLM login, and mapping a drive changes the machine.
if ($env:GITHUB_ACTIONS -eq 'true') { Run-Check 'network-places' {
  $letter = $null
  try {
    if (-not (Launch-Fresh $env:TEMP)) { return @('FAIL', 'no main window within 5 s') }
    $box = { [W]::VisibleOfProcess([uint32]$script:cur.Id, '#32770') }
    Go-Address '\\rexplorer-smoke-no-such-host\share'
    $worst = 0; $n = 0; $text = ''; $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 30000) {
      # With a time limit (SMTO_ABORTIFHUNG): a window that stopped answering fails the check at once, before any
      # other send could hang on it.
      $one = [Diagnostics.Stopwatch]::StartNew(); $r = [IntPtr]::Zero
      if ([W]::SendMessageTimeout($script:main, 0, [IntPtr]::Zero, [IntPtr]::Zero, 2, 300, [ref]$r) -eq [IntPtr]::Zero) { return @('FAIL', "the window did not answer within 300 ms (ping $($n + 1), $($sw.ElapsedMilliseconds) ms after the address was entered)") }
      $worst = [Math]::Max($worst, $one.ElapsedMilliseconds); $n++
      $dlg = & $box
      if ($dlg -ne [IntPtr]::Zero) { $text = (Box-Text $dlg).Trim(); $null = [W]::PostMessage($dlg, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); break }  # WM_CLOSE: an OK-only box has no IDOK
      Start-Sleep -Milliseconds 100
    }
    $after = $sw.ElapsedMilliseconds
    $null = Wait-Until { (& $box) -eq [IntPtr]::Zero } 3000
    $status = Get-Status
    $d = "unreachable share: $n pings, slowest $worst ms, error after $after ms '$($text -replace '\s+', ' ')', status then '$status'"
    $ok = $worst -lt 300 -and $text -match 'Cannot open' -and $status -notmatch 'Loading'
    # Lists the place, or says what the app said instead.
    $go = { param($path, $leaf)
      Go-Address $path
      $null = Wait-Until { (& $box) -ne [IntPtr]::Zero -or ((Get-Count $script:main) -gt 0 -and (Get-Title $script:main) -eq "$leaf - rexplorer") } 15000
      $b = & $box
      if ($b -ne [IntPtr]::Zero) { $said = (Box-Text $b).Trim() -replace '\s+', ' '; $null = [W]::PostMessage($b, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); $null = Wait-Until { (& $box) -eq [IntPtr]::Zero } 3000; return "box '$said'" }
      if ((Get-Count $script:main) -gt 0 -and (Get-Title $script:main) -eq "$leaf - rexplorer") { 'listed' } else { "not listed ($(Get-Count $script:main) items, '$(Get-Title $script:main)', status '$(Get-Status)', window enabled=$([W]::IsWindowEnabled($script:main)))" }
    }
    $share = & $go '\\localhost\C$\Windows' 'Windows'
    $used = @(Get-PSDrive -PSProvider FileSystem | ForEach-Object Name)
    $free = @([char[]]'ZYXWVUTSRQPONMLKJIHGFED' | ForEach-Object { "$_" } | Where-Object { $used -notcontains $_ })[0]
    $net = (cmd /c "net use ${free}: \\localhost\C$ /persistent:no 2>&1" | Out-String).Trim() -replace '\s+', ' '
    # Only a letter this check mapped is unmapped at the end.
    if ($LASTEXITCODE -eq 0) { $letter = $free }
    $mapped = if ($letter) { & $go "${letter}:\Windows\System32" 'System32' } else { 'not mapped' }
    $d += "; \\localhost\C$\Windows: $share; net use ${free}: '$net'; ${free}:\Windows\System32: $mapped"
    $ok = $ok -and $share -eq 'listed' -and $mapped -eq 'listed'
    if ($ok) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; if ($letter) { $null = cmd /c "net use ${letter}: /delete /y 2>&1" } }
} }

Run-Check 'accessibility' {
  $dir = Join-Path $env:TEMP "rexplorer-smoke-a11y-$PID"
  New-Item -ItemType Directory -Path (Join-Path $dir 'sub') -Force | Out-Null
  Set-Content -Path (Join-Path $dir 'a.txt') -Value 'rexplorer accessibility smoke'
  try {
    # Home: tiles, recent rows, sidebar, tabs, toolbars.
    if (-not (Launch-Fresh $HomeStart)) { return @('FAIL', 'no main window within 5 s (Home)') }
    $null = Wait-Until { $hp = Get-HomePage; $hp -ne [IntPtr]::Zero -and [W]::IsWindowVisible($hp) } 4000
    Start-Sleep -Milliseconds 500
    $bad = @(Get-Unnamed $script:main | ForEach-Object { "Home: $_" })
    Remove-Fresh
    # A folder: rows, crumbs, and the preview pane (CMD_TOGGLE_PREVIEW) showing a.txt, selected with End.
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window within 5 s (folder)') }
    $null = Wait-Until { (Get-Count $script:main) -eq 2 } 4000
    $null = Send-Command 24
    $null = [W]::PostMessage((Get-List $script:main), 0x100, [IntPtr]0x23, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 800
    $bad += @(Get-Unnamed $script:main | ForEach-Object { "folder: $_" })
    if ($bad.Count -eq 0) { @('PASS', 'every on-screen focusable or interactive MSAA object has a name (Home; a folder with the preview pane)') }
    else { @('FAIL', "$($bad.Count) unnamed: $($bad -join '; ')") }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

# What a UI Automation client such as Narrator reads (#21): "2 of 18" (PositionInSet, SizeOfSet) on the sidebar's rows
# and Home's items, a Home tile's second line in its name, and the command palette's rows as a list whose highlighted
# row is selected after Down, through Get-UiaKids.
Run-Check 'accessibility-uia' {
  try {
    if (-not (Launch-Fresh $HomeStart)) { return @('FAIL', 'no main window within 5 s') }
    $null = Wait-Until { $hp = Get-HomePage; $hp -ne [IntPtr]::Zero -and [W]::IsWindowVisible($hp) } 4000
    $sb = Get-Sidebar
    $null = Wait-Until { [int][W]::SendMessage($sb, 0x8041, [IntPtr]1, [IntPtr]::Zero) -ge 0 } 5000
    Start-Sleep -Milliseconds 500
    $bad = @(); $d = @()
    # UIA ControlType ids: ListItem 50007, TabItem 50019, List 50008.
    $rows = @(Get-UiaKids $sb | Where-Object Type -eq 50007)
    $off = @(for ($i = 0; $i -lt $rows.Count; $i++) { if ($rows[$i].Pos -ne $i + 1 -or $rows[$i].Size -ne $rows.Count) { "$($rows[$i].Pos)/$($rows[$i].Size)" } })
    $objs = [Msaa]::Objects($sb)
    if ($rows.Count -lt 2 -or $off -or $objs -ne $rows.Count) { $bad += "sidebar: $($rows.Count) rows, $objs MSAA objects, out of place: $($off -join ' ')" }
    $d += "sidebar: $($rows.Count) rows read 1..$($rows.Count) of $($rows.Count), each its own MSAA object"
    $hp = Get-HomePage
    $items = @(Get-UiaKids $hp | Where-Object { $_.Type -in 50007, 50019 })
    $pills = @($items | Where-Object Type -eq 50019)
    $unset = @($items | Where-Object { $_.Pos -lt 1 -or $_.Pos -gt $_.Size })
    if ($pills.Count -ne 3 -or ($pills | Where-Object Size -ne 3) -or $unset) { $bad += "Home: $($pills.Count) pills, $($unset.Count) of $($items.Count) items without a place" }
    # A tile reads "name, second line" once: in its name, with no description that NVDA would read after it again
    # (MSAA "name | description | value"; a recent row's description holds its other columns).
    $fields = @([Msaa]::Rows($hp) | ForEach-Object { , ($_ -split ' \| ') })
    $tiles = @($fields | Where-Object { -not $_[1] -and $_[0] -like '*, *' } | ForEach-Object { $_[0] })
    $twice = @($fields | Where-Object { $_[1] -and $_[0].EndsWith(", $($_[1])") } | ForEach-Object { $_[0] })
    if (-not $tiles -or $twice) {
      $bad += "Home: $($tiles.Count) tiles name their second line, $($twice.Count) repeat it as the description"
    }
    $stock = @($tiles | Where-Object { $_ -like '*, Stored locally' })[0]
    $d += "Home: $($items.Count) items with a place, pills 1..3 of 3, $($tiles.Count) tiles name their second line once$(if ($stock) { " ('$stock')" })"
    # The palette (CMD_PALETTE 14) on Home's places; Down in its search box (control 1) moves the highlight.
    $null = Send-Command 14
    $script:pal = [IntPtr]::Zero
    $null = Wait-Until { $script:pal = [Fit]::Top([uint32]$script:cur.Id, 'RexPalette'); $script:pal -ne [IntPtr]::Zero } 5000
    if ($script:pal -eq [IntPtr]::Zero) { $bad += 'the palette did not open' }
    else {
      $null = Wait-Until { @([Msaa]::Rows($script:pal)).Count -ge 2 } 3000
      # A mouse move the pointer did not make, over the last row, as Windows sends one when the palette opens under a
      # resting pointer (a hosted runner's): it must not move the highlight the arrows start from.
      $r = New-Object W+RECT; $null = [W]::GetClientRect($script:pal, [ref]$r)
      $null = [W]::PostMessage($script:pal, 0x200, [IntPtr]::Zero, [IntPtr](($r.B - 20) * 65536 + [int]($r.R / 2)))
      $null = [W]::PostMessage([W]::GetDlgItem($script:pal, 1), 0x100, [IntPtr]0x28, [IntPtr]::Zero)
      # Read once the selection has moved to row 2, or at the time limit, whatever it is then.
      $script:prows = @()
      $null = Wait-Until { $script:prows = @(Get-UiaKids $script:pal | Where-Object Type -eq 50007); $script:prows.Count -ge 2 -and $script:prows[1].Sel } 8000
      $n = @([Msaa]::Rows($script:pal)).Count
      $prows = $script:prows
      $sel = @(for ($i = 0; $i -lt $prows.Count; $i++) { if ($prows[$i].Sel) { $i } })
      $two = if ($prows.Count -ge 2) { "$($prows[1].Pos)/$($prows[1].Size)" } else { '-' }
      if ($n -lt 2 -or $prows.Count -ne $n -or "$sel" -ne '1' -or $two -ne "2/$n") { $bad += "palette: $n MSAA rows, $($prows.Count) UIA list items, selected index $sel, row 2 at $two" }
      $d += "palette: $($prows.Count) rows as list items, after Down row 2 of $n is the one selected"
      $null = Send-Command 14
    }
    if ($bad) { @('FAIL', ($bad -join '; ')) } else { @('PASS', ($d -join '; ')) }
  } finally { Remove-Fresh }
}

# What a managed System.Windows.Automation client reads (#118), through Get-ManagedKids: the items of the tabs, crumbs,
# command bar, sidebar and Home, by the same names, in the same order, as MSAA's shown items.
Run-Check 'accessibility-managed' {
  try {
    if (-not (Launch-Fresh $HomeStart)) { return @('FAIL', 'no main window within 5 s') }
    $null = Wait-Until { $hp = Get-HomePage; $hp -ne [IntPtr]::Zero -and [W]::IsWindowVisible($hp) } 4000
    $sb = Get-Sidebar
    $null = Wait-Until { [int][W]::SendMessage($sb, 0x8041, [IntPtr]1, [IntPtr]::Zero) -ge 0 } 5000
    Start-Sleep -Milliseconds 500
    $bad = @(); $d = @()
    $find = { param($cls) [W]::FindWindowEx($script:main, [IntPtr]::Zero, $cls, [NullString]::Value) }
    foreach ($c in @(@('tabs', (& $find 'RexTabs')), @('crumbs', (& $find 'RexCrumbs')), @('command bar', (Get-CmdBar)), @('sidebar', $sb), @('Home', (Get-HomePage)))) {
      $msaa = @([Msaa]::Rows($c[1]) | ForEach-Object { ($_ -split ' \| ')[0] })
      $managed = Get-ManagedKids $c[1]
      if ($managed.Count -eq 0 -or ($managed -join "`n") -ne ($msaa -join "`n")) { $bad += "$($c[0]): $($managed.Count) managed items, $($msaa.Count) MSAA ('$($managed -join "', '")' vs '$($msaa -join "', '")')" }
      $d += "$($c[0]) $($managed.Count)"
    }
    if ($bad) { @('FAIL', ($bad -join '; ')) } else { @('PASS', "the managed client reads each item by its MSAA name: $($d -join ', ')") }
  } finally { Remove-Fresh }
}

# Window screenshots for the README: dark on C:\Windows (details, a row selected), light on the wallpapers with
# the preview pane, dark on Home. PrintWindow renders the window itself, so nothing else on screen is captured.
# Pixelates a rect of `bmp`: down to 1/12 and back up, nearest neighbor.
function Hide-Rect($bmp, $x, $y, $w, $h) {
  $x = [Math]::Max(0, $x); $y = [Math]::Max(0, $y); $w = [Math]::Min($w, $bmp.Width - $x); $h = [Math]::Min($h, $bmp.Height - $y)
  if ($w -le 0 -or $h -le 0) { return }
  $small = New-Object System.Drawing.Bitmap ([Math]::Max(1, [int]($w / 12))), ([Math]::Max(1, [int]($h / 12)))
  $g = [System.Drawing.Graphics]::FromImage($small); $g.InterpolationMode = 'NearestNeighbor'
  $g.DrawImage($bmp, (New-Object System.Drawing.Rectangle 0, 0, $small.Width, $small.Height), (New-Object System.Drawing.Rectangle $x, $y, $w, $h), 'Pixel'); $g.Dispose()
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.InterpolationMode = 'NearestNeighbor'; $g.PixelOffsetMode = 'Half'
  $g.DrawImage($small, (New-Object System.Drawing.Rectangle $x, $y, $w, $h), (New-Object System.Drawing.Rectangle 0, 0, $small.Width, $small.Height), 'Pixel'); $g.Dispose()
  $small.Dispose()
}
# Home's recent rows and the tile subtitles that are paths (not "Stored locally"), pixelated in `bmp`.
function Hide-HomeText($bmp) {
  $hp = Get-HomePage
  if ($hp -eq [IntPtr]::Zero -or -not [W]::IsWindowVisible($hp)) { return 0 }
  $o = Get-RelativeRect $hp $script:main
  $n = 0
  $rects = @(Get-HomeRect $hp 0xFFFF)
  for ($i = 0; $i -lt 200; $i++) { $r = Get-HomeRect $hp $i; if ($r -is [hashtable]) { $rects += $r } elseif ($r -lt 0) { break } }
  foreach ($r in $rects) { if ($r -is [hashtable]) { Hide-Rect $bmp ($o.L + $r.L) ($o.T + $r.T) ($r.R - $r.L) ($r.B - $r.T); $n++ } }
  $n
}
function Save-Shot($theme, $folder, $preview, $file, $place) {
  $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
  Remove-Item $script:fake -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Path (Join-Path $script:fake 'rexplorer') -Force | Out-Null
  $ini = "[general]`r`nprofile=default`r`nlanguage=en`r`n[profile default]`r`ntheme=$theme`r`nshow_preview=$preview`r`n"
  Set-Content -Path (Join-Path $script:fake 'rexplorer\settings.ini') -Value $ini
  if ($place) { Set-Content -Path (Join-Path $script:fake 'rexplorer\window.txt') -Value $place }
  $appdata = $env:APPDATA
  try { $env:APPDATA = $script:fake; $null = Launch $folder } finally { $env:APPDATA = $appdata }
  Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
  $null = Set-Foreground $script:main
  $list = Get-List $script:main
  foreach ($k in 0x24, 0x28, 0x28) { $null = [W]::PostMessage($list, 0x100, [IntPtr]$k, [IntPtr]::Zero) }
  Start-Sleep -Milliseconds 2000
  $bmp = Get-WindowBitmap $script:main
  $hidden = Hide-HomeText $bmp
  $bmp.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
  $size = "$($bmp.Width)x$($bmp.Height)"; $bmp.Dispose()
  @('PASS', "$file ($size; $hidden areas pixelated)")
}
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class P {
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
  [DllImport("kernel32.dll")] static extern IntPtr VirtualAllocEx(IntPtr p, IntPtr a, UIntPtr size, uint type, uint protect);
  [DllImport("kernel32.dll")] static extern bool VirtualFreeEx(IntPtr p, IntPtr a, UIntPtr size, uint type);
  [DllImport("kernel32.dll")] static extern bool WriteProcessMemory(IntPtr p, IntPtr a, int[] buf, UIntPtr n, out UIntPtr done);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr p, IntPtr a, int[] buf, UIntPtr n, out UIntPtr done);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetMenuState(IntPtr m, uint item, uint flags);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
  public static string Checks(IntPtr menu) { IntPtr m = SendMessage(menu, 0x1E1, IntPtr.Zero, IntPtr.Zero); int n = GetMenuItemCount(m); var sb = new System.Text.StringBuilder(); for (int i = 0; i < n; i++) sb.Append((GetMenuState(m, (uint)i, 0x400) & 0x8) != 0 ? 'x' : '.'); return sb.ToString(); }
  // Sends msg(w, ptr to `buf` in the target process) and returns the result; buf holds the struct before and after.
  public static long Call(IntPtr h, uint msg, long w, int[] buf, out int[] after) {
    uint pid; GetWindowThreadProcessId(h, out pid);
    IntPtr p = OpenProcess(0x0008 | 0x0010 | 0x0020, false, pid);
    IntPtr mem = VirtualAllocEx(p, IntPtr.Zero, (UIntPtr)(uint)(buf.Length * 4), 0x3000, 0x04);
    UIntPtr n; WriteProcessMemory(p, mem, buf, (UIntPtr)(uint)(buf.Length * 4), out n);
    long r = (long)SendMessage(h, msg, (IntPtr)w, mem);
    after = new int[buf.Length];
    ReadProcessMemory(p, mem, after, (UIntPtr)(uint)(buf.Length * 4), out n);
    VirtualFreeEx(p, mem, UIntPtr.Zero, 0x8000); CloseHandle(p);
    return r;
  }
}
'@
function Set-Mtime($path, $days) { (Get-Item -LiteralPath $path).LastWriteTime = (Get-Date).AddDays(-$days) }
# A folder: 4 files now, 3 files 800 days old, grouped by Date modified (shell column 3), Details.
function New-GroupDir($name) {
  $dir = Join-Path $env:TEMP "$name-$PID"
  Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  foreach ($n in 'a1.txt', 'a2.txt', 'a3.log', 'a4.txt') { Set-Content -Path (Join-Path $dir $n) -Value 'x' }
  foreach ($n in 'o1.txt', 'o2.md', 'o3.txt') { $f = Join-Path $dir $n; Set-Content -Path $f -Value 'x'; Set-Mtime $f 800 }
  $dir
}
function Launch-Grouped($dir) {
  $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"
  New-Profile $script:fake
  [IO.File]::WriteAllText((Join-Path $script:fake 'rexplorer\folders.txt'), "format=1`ndetails`t3`t1`t3`t`t$dir`n")
  $appdata = $env:APPDATA
  try { $env:APPDATA = $script:fake; $null = Launch $dir } finally { $env:APPDATA = $appdata }
}
function Get-Rect($list, $msg, $w, $a0) {
  $after = $null
  $r = [P]::Call($list, $msg, $w, @(0, $a0, 0, 0), [ref]$after)
  @{ ok = $r; L = $after[0]; T = $after[1]; R = $after[2]; B = $after[3] }
}

function Gstate($list) { "g0=" + [int][W]::SendMessage($list, 0x8061, [IntPtr]0, [IntPtr]::Zero) + " g1=" + [int][W]::SendMessage($list, 0x8061, [IntPtr]1, [IntPtr]::Zero) }
function Click-At($list, $v) { $at = [IntPtr]$v; $null = [W]::PostMessage($list, 0x201, [IntPtr]1, $at); $null = [W]::PostMessage($list, 0x202, [IntPtr]0, $at); Start-Sleep -Milliseconds 300 }
# Picks the first entry of the open popup ($script:menu) that matches $pattern, by the keys a user would press.
function Menu-Pick($pattern) {
  $e = @([W]::MenuEntries($script:menu) | ForEach-Object { $_ -replace '^\*', '' })
  $target = -1; for ($k = 0; $k -lt $e.Count; $k++) { if ($e[$k] -ne '-' -and $e[$k] -like $pattern) { $target = $k; break } }
  if ($target -lt 0) { return $false }
  # Down until the entry itself is lit: a pointer resting where the menu opened lights the one under it, and Down goes
  # on from there.
  for ($n = 0; $n -le 2 * $e.Count; $n++) {
    if (@([W]::MenuEntries($script:menu))[$target] -like '[*]*') { $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x0D, [IntPtr]::Zero); return $true }
    $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x28, [IntPtr]::Zero); Start-Sleep -Milliseconds 30
  }
  $false
}
Run-Check 'look-text-size' {
  # At 225 % text size (forced with REXPLORER_TEXT_SCALE): This PC in a 900x620 window opens at the top of its drive
  # tile, a group header is as tall as its text and its chevron grew with it, a tile in a narrow window is no
  # wider than the list, and the View menu's check mark grew too. The chevron and the mark are measured at 100 % too.
  if (-not ('RexSmoke.Move' -as [type])) { Add-Type -Namespace RexSmoke -Name Move -MemberDefinition '[DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool repaint);' }
  if (-not ('RexSmoke.MenuRect' -as [type])) { Add-Type -Namespace RexSmoke -Name MenuRect -MemberDefinition '[DllImport("user32.dll")] public static extern bool GetMenuItemRect(IntPtr h, IntPtr m, uint i, int[] r);' }
  # Height of the first checked entry's mark, in pixels: the leftmost run of columns in its row that differ from the
  # row's own background, as PrintWindow renders the menu.
  $markHeight = {
    $hm = [W]::SendMessage($script:menu, 0x1E1, [IntPtr]::Zero, [IntPtr]::Zero)
    $i = [P]::Checks($script:menu).IndexOf('x')
    if ($i -lt 0) { return -1 }
    $a = [int[]]::new(4); $null = [RexSmoke.MenuRect]::GetMenuItemRect([IntPtr]::Zero, $hm, [uint32]$i, $a)
    $ir = [pscustomobject]@{ L = $a[0]; T = $a[1]; R = $a[2]; B = $a[3] }
    $wr = New-Object W+RECT; $null = [W]::GetWindowRect($script:menu, [ref]$wr)
    $bmp = Get-WindowBitmap $script:menu
    try {
      $l = $ir.L - $wr.L; $t = $ir.T - $wr.T; $bg = $bmp.GetPixel($ir.R - $wr.L - 3, $t + 2)
      $off = { param($c) [Math]::Abs($c.R - $bg.R) + [Math]::Abs($c.G - $bg.G) + [Math]::Abs($c.B - $bg.B) -gt 90 }
      $rows = @{}; $seen = $false
      for ($x = $l; $x -lt $ir.R - $wr.L; $x++) {
        $hit = @(for ($y = $t; $y -lt $ir.B - $wr.T; $y++) { if (& $off $bmp.GetPixel($x, $y)) { $y } })
        if ($hit.Count) { $seen = $true; $hit | ForEach-Object { $rows[$_] = 1 } } elseif ($seen) { break }
      }
      if ($rows.Count) { ($rows.Keys | Measure-Object -Maximum).Maximum - ($rows.Keys | Measure-Object -Minimum).Minimum + 1 } else { 0 }
    } finally { $bmp.Dispose() }
  }
  $dir = New-GroupDir 'rexplorer-smoke-textsize'
  $out = [ordered]@{}
  try {
    foreach ($scale in '100', '225') {
      $env:REXPLORER_TEXT_SCALE = $scale
      try {
        Launch-Grouped $dir
        $null = [RexSmoke.Move]::MoveWindow($script:main, 20, 10, 1400, 780, $true)
        $list = Get-List $script:main
        $null = Wait-Until { (Get-Count $script:main) -eq 7 } 5000; Start-Sleep -Milliseconds 500
        # Asked until it answers: a reload once made it answer -1 (#128); groups-reload checks that it no longer does.
        $null = Wait-Until { $script:chev = [int][W]::SendMessage($list, 0x8062, [IntPtr]0, [IntPtr]::Zero); $script:chev -ge 0 } 3000
        $g = Get-Rect $list 0x1062 0 1; $row = [W]::ItemRect($list, 0)
        $out["chevron$scale"] = ($script:chev -band 0xFFFF) - $g.L
        $out["header$scale"] = $g.B - $g.T; $out["row$scale"] = $row.B - $row.T
        $null = Send-Command 48
        if ((Wait-Menu 5000) -ne [IntPtr]::Zero) { Start-Sleep -Milliseconds 400; $out["mark$scale"] = & $markHeight; Close-Menu }
        if ($scale -eq '225') {
          $null = Send-Command 66
          $null = [RexSmoke.Move]::MoveWindow($script:main, 20, 10, 500, 780, $true); Start-Sleep -Milliseconds 800
          $cr = New-Object W+RECT; $null = [W]::GetClientRect($list, [ref]$cr)
          $t = [W]::ItemRect($list, 0); $out.tile = $t.R - $t.L; $out.client = $cr.R
          Remove-Fresh
          $null = Launch-Fresh '::{20D04FE0-3AEA-1069-A2D8-08002B30309D}'
          $null = [RexSmoke.Move]::MoveWindow($script:main, 40, 40, 900, 620, $true)
          $list = Get-List $script:main
          $null = Wait-Until { (Get-Count $script:main) -ge 1 } 5000; Start-Sleep -Milliseconds 800
          $lr = New-Object W+RECT; $null = [W]::GetWindowRect($list, [ref]$lr)
          $out.drive = [W]::ItemRect($list, 0).T - $lr.T
        }
      } finally { Remove-Item Env:REXPLORER_TEXT_SCALE -ErrorAction SilentlyContinue; Remove-Fresh }
    }
    $d = ($out.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' '
    $ok = $out.header225 * 2 -ge $out.row225 -and $out.chevron225 * 10 -ge $out.chevron100 * 18 -and $out.tile -le $out.client -and $out.drive -ge 0 -and $out.mark100 -gt 0 -and $out.mark225 * 10 -ge $out.mark100 * 18
    if ($ok) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'text-size-live' {
  # A Windows text size change with a grouped folder open (REXPLORER_TEXT_SCALE read from a file, then WM_SETTINGCHANGE
  # as Windows sends it): the group header grows to 225 % and shrinks back, and at 225 % the sidebar is wide enough for
  # "Downloads" and "Documents" in its font while at 100 % it keeps its width (#24).
  if (-not ('RexSmoke.TextLive' -as [type])) {
    Add-Type -Namespace RexSmoke -Name TextLive -MemberDefinition @'
[DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool repaint);
[DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
[DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
[DllImport("gdi32.dll", CharSet=CharSet.Unicode)] static extern IntPtr CreateFontW(int h, int w, int e, int o, int wt, uint i, uint u, uint s, uint cs, uint op, uint cp, uint q, uint pf, string face);
[DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr o);
[DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr o);
[DllImport("gdi32.dll", CharSet=CharSet.Unicode)] static extern bool GetTextExtentPoint32W(IntPtr dc, string s, int n, out long size);
// Widest of `texts` in the app's default UI font (Segoe UI Variable Text, 10 pt) at `dpi`, in pixels.
public static int Widest(uint dpi, string[] texts) {
  IntPtr dc = GetDC(IntPtr.Zero), f = CreateFontW(-(10 * (int)dpi / 72), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, "Segoe UI Variable Text");
  IntPtr old = SelectObject(dc, f); int w = 0;
  foreach (var t in texts) { long sz; GetTextExtentPoint32W(dc, t, t.Length, out sz); w = Math.Max(w, (int)(sz & 0xFFFFFFFF)); }
  SelectObject(dc, old); DeleteObject(f); ReleaseDC(IntPtr.Zero, dc); return w;
}
'@
  }
  $dir = New-GroupDir 'rexplorer-smoke-textlive'
  $file = Join-Path $env:TEMP "rexplorer-smoke-textscale-$PID.txt"
  $out = [ordered]@{}
  try {
    [IO.File]::WriteAllText($file, '100')
    $env:REXPLORER_TEXT_SCALE = "@$file"
    try { Launch-Grouped $dir } finally { Remove-Item Env:REXPLORER_TEXT_SCALE -ErrorAction SilentlyContinue }
    $null = [RexSmoke.TextLive]::MoveWindow($script:main, 20, 10, 1400, 780, $true)
    $list = Get-List $script:main; $sb = Get-Sidebar
    $null = Wait-Until { (Get-Count $script:main) -eq 7 } 5000; Start-Sleep -Milliseconds 500
    $dpi = [RexSmoke.TextLive]::GetDpiForWindow($script:main)
    foreach ($scale in '100', '225', '100') {
      if ($out.Count) { [IO.File]::WriteAllText($file, $scale); $null = [W]::SendMessage($script:main, 0x1A, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep -Milliseconds 600 }
      $null = Wait-Until { [int][W]::SendMessage($list, 0x8062, [IntPtr]0, [IntPtr]::Zero) -ge 0 } 3000
      $g = Get-Rect $list 0x1062 0 1; $row = [W]::ItemRect($list, 0)
      $c = New-Object W+RECT; $null = [W]::GetClientRect($sb, [ref]$c); $w = New-Object W+RECT; $null = [W]::GetWindowRect($sb, [ref]$w)
      $k = if ($out.Contains("header$scale")) { "${scale}b" } else { $scale }
      $out["header$k"] = $g.B - $g.T; $out["row$k"] = $row.B - $row.T; $out["side$k"] = $w.R - $w.L; $out["inner$k"] = $c.R
    }
    # The sidebar's label rectangle: 3 insets and a 16 px icon on its left, 2 insets on its right (sidebar.rs paint).
    $s = { param($v) [int][Math]::Floor(($v * $dpi + 48) / 96) }
    $out.room225 = $out.inner225 - 5 * (& $s 8) - (& $s 16)
    $out.text225 = [RexSmoke.TextLive]::Widest([uint32][Math]::Floor(($dpi * 225 + 50) / 100), @('Downloads', 'Documents'))
    $d = ($out.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' '
    $ok = $out.header225 * 2 -ge $out.row225 -and $out.header100b -eq $out.header100 -and $out.side100 -eq (& $s 220) -and $out.side100b -eq $out.side100 -and $out.text225 -le $out.room225
    if ($ok) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir, $file -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'groups-reload' {
  # While change reloads of a grouped folder run, the chevron hook always finds group 0: dropping the old change watch
  # answers other programs' sent messages, and it once did so while the list had no groups (#128).
  if (-not ('RexSmoke.Hammer' -as [type])) {
    Add-Type -Namespace RexSmoke -Name Hammer -MemberDefinition @'
[DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
// Asks the hook nonstop for `ms` while a file in `dir` is rewritten every 120 ms: {asked, answered -1}.
public static long[] Run(IntPtr list, int ms, string dir) {
  var sw = System.Diagnostics.Stopwatch.StartNew(); long asked = 0, bad = 0, next = 0;
  while (sw.ElapsedMilliseconds < ms) {
    if (sw.ElapsedMilliseconds >= next) { next += 120; System.IO.File.WriteAllText(System.IO.Path.Combine(dir, "a1.txt"), "x" + next); }
    if ((long)SendMessage(list, 0x8062, IntPtr.Zero, IntPtr.Zero) == -1) bad++;
    asked++;
  }
  return new long[] { asked, bad };
}
'@
  }
  $dir = New-GroupDir 'rexplorer-smoke-groupsreload'
  try {
    Launch-Grouped $dir
    $list = Get-List $script:main
    $null = Wait-Until { (Get-Count $script:main) -eq 7 } 5000; Start-Sleep -Milliseconds 500
    $r = [RexSmoke.Hammer]::Run($list, 3000, $dir)
    $d = "asked=$($r[0]) answered-1=$($r[1])"
    if ($r[0] -gt 0 -and $r[1] -eq 0) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'slow-icon' {
  # Files whose icons take 2 s to look up (REXPLORER_SLOW_ICON_MS, a cold file's stand-in), one on the first screen and
  # one below it, hold neither the folder nor the window (#129): the rows show within 1.5 s of the start, the window
  # answers within 250 ms while scrolled to the second, and row 0's icon replaces its placeholder 2 s on.
  $dir = Join-Path $env:TEMP "rexplorer-smoke-slowicon-$PID"
  New-Item -ItemType Directory $dir -Force | Out-Null
  $image = { param($row) $after = $null; $null = [P]::Call($list, 0x104B, 0, @(2, $row) + @(0) * 20, [ref]$after); $after[9] }
  try {
    # .ico files: their own picture is their icon, so the real one differs from the placeholder by type.
    $bmp = New-Object System.Drawing.Bitmap 16, 16; $bmp.SetPixel(0, 0, [System.Drawing.Color]::Red)
    foreach ($n in 'a-slow-icon.ico', 'm-slow-icon.ico') { $fs = [IO.File]::Create((Join-Path $dir $n)); [System.Drawing.Icon]::FromHandle($bmp.GetHicon()).Save($fs); $fs.Close() }
    foreach ($k in 1..60) { Set-Content (Join-Path $dir ('b{0:D2}.txt' -f $k)) 'x' }
    $env:REXPLORER_SLOW_ICON_MS = '2000'
    $sw = [Diagnostics.Stopwatch]::StartNew()
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window within 5 s') }
    $null = Wait-Until { (Get-Count $script:main) -eq 62 } 5000
    $shown = $sw.ElapsedMilliseconds
    $list = Get-List $script:main
    $first = & $image 0
    $null = [W]::PostMessage($list, 0x1013, [IntPtr]61, [IntPtr]::Zero)  # LVM_ENSUREVISIBLE, posted: a stall must not hold the script
    $worst = 0; $rt = [Diagnostics.Stopwatch]::StartNew()
    while ($rt.ElapsedMilliseconds -lt 1000) {
      $t = [Diagnostics.Stopwatch]::StartNew(); $res = [IntPtr]::Zero
      $null = [W]::SendMessageTimeout($script:main, 0, [IntPtr]::Zero, [IntPtr]::Zero, 0, 5000, [ref]$res)
      $worst = [Math]::Max($worst, $t.ElapsedMilliseconds); Start-Sleep -Milliseconds 20
    }
    $null = Wait-Until { (& $image 0) -ne $first } 5000
    $later = & $image 0; $arrived = $sw.ElapsedMilliseconds
    $d = "shown=${shown}ms worst-roundtrip=${worst}ms row0=$first->$later at ${arrived}ms"
    if ($shown -lt 1500 -and $worst -lt 250 -and $later -ne $first -and $arrived -ge 2000) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Item Env:REXPLORER_SLOW_ICON_MS -ErrorAction SilentlyContinue; Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'view-menu-details' {
  # While Details shows a folder the View menu offers Choose details..., which opens the dialog; Icons do not offer it.
  try {
    if (-not (Launch-Fresh 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
    $bar = Get-CmdBar
    $entries = { Click-Button $bar 48; $null = Wait-Menu 2000; @([W]::MenuEntries($script:menu) | ForEach-Object { $_.TrimStart('*') }) }
    $null = Send-Command 25
    $offered = (& $entries) -contains 'Choose details...'
    $picked = Menu-Pick 'Choose details...'
    $shown = Wait-Until { $script:dlg = [W]::VisibleOfProcess([uint32]$script:cur.Id, 'RexDetails'); $script:dlg -ne [IntPtr]::Zero } 3000
    if ($shown) { $null = [W]::PostMessage($script:dlg, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
    $gone = Wait-Until { [W]::VisibleOfProcess([uint32]$script:cur.Id, 'RexDetails') -eq [IntPtr]::Zero } 3000
    $null = Send-Command 26; Start-Sleep -Milliseconds 300
    $icons = (& $entries) -contains 'Choose details...'
    Close-Menu
    $d = "Details: Choose details... offered=$offered, picked=$picked, its dialog showed=$shown and closed=$gone; Large icons offer it=$icons"
    if ($offered -and $picked -and $shown -and $gone -and -not $icons) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

function New-TypesDir($name) {
  $dir = Join-Path (Join-Path $env:TEMP "$name-$PID") 'types'
  Remove-Item (Split-Path $dir) -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  foreach ($n in 'a1.txt', 'a2.txt', 'a3.txt', 'b1.md', 'b2.md', 'c1.log') { Set-Content -Path (Join-Path $dir $n) -Value 'x' }
  $dir
}
function Hdr-Rect($hdr, $i) { $a = $null; $r = [P]::Call($hdr, 0x1207, $i, @(0, 0, 0, 0), [ref]$a); @{ L = $a[0]; T = $a[1]; R = $a[2]; B = $a[3] } }
function Right-Click-Header($list, $hdr, $i) {
  $r = Hdr-Rect $hdr $i
  $w = New-Object W+RECT; $null = [W]::GetWindowRect($hdr, [ref]$w)
  $x = $w.L + [int](($r.L + $r.R) / 2); $y = $w.T + [int](($r.T + $r.B) / 2)
  $null = [W]::PostMessage($list, 0x7B, $hdr, [IntPtr](($y -shl 16) -bor $x))
}
function Col-Width($list, $i) { [int][W]::SendMessage($list, 0x101D, [IntPtr]$i, [IntPtr]::Zero) }

Run-Check 'columns-fold' {
  # Groups by Date modified, four rows today and three long ago. A click on a group's chevron folds it on the virtual list:
  # the list and the listing agree, the rows have no rectangle, Select all leaves them out, type-ahead stays out of them.
  $dir = New-GroupDir 'rexplorer-smoke-fold'
  try {
    Launch-Grouped $dir
    if (-not (Wait-Until { (Get-Count $script:main) -eq 7 } 5000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    Start-Sleep -Milliseconds 800
    $list = Get-List $script:main
    $start = Gstate $list
    # Clicked again when the list was still busy with its first paint and took no click.
    $folded = Wait-Until { Click-At $list ([int][W]::SendMessage($list, 0x8062, [IntPtr]0, [IntPtr]::Zero)); (Gstate $list) -like 'g0=3*' } 5000
    $hidden = @(0..3 | Where-Object { (Get-Rect $list 0x100E $_ 0).ok -eq 0 }).Count
    $null = Send-Command 4; Start-Sleep -Milliseconds 1200
    $f5 = (Gstate $list) -like 'g0=3*'
    [W]::SetItemState($list, -1, 0, 3); [W]::SetItemState($list, 4, 3, 3)
    $null = [W]::PostMessage($list, 0x102, [IntPtr][int][char]'a', [IntPtr]1); Start-Sleep -Milliseconds 300
    $stays = [int][W]::SendMessage($list, 0x100C, [IntPtr]-1, [IntPtr]1) -eq 4
    $null = Send-Command 75; Start-Sleep -Milliseconds 300
    $all = (Get-Status) -like '7 items, 3 selected*'
    Click-At $list ([int][W]::SendMessage($list, 0x8062, [IntPtr]0, [IntPtr]::Zero))
    $open = (Gstate $list) -like 'g0=0*'
    $d = "start $start; folded by the chevron click=$folded, rows without a rectangle=$hidden of 4, kept by F5=$f5, type-ahead stayed out=$stays, Select all '$(Get-Status)'=$all, unfolded by a second click=$open"
    if ($start -eq 'g0=0 g1=0' -and $folded -and $hidden -eq 4 -and $f5 -and $stays -and $all -and $open) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

function Dbl-At($list, $v) {
  $at = [IntPtr]$v
  foreach ($m in @(0x201, 0x202, 0x203, 0x202)) { $null = [W]::PostMessage($list, $m, [IntPtr]$(if ($m -eq 0x202) { 0 } else { 1 }), $at) }
  Start-Sleep -Milliseconds 400
}

Run-Check 'show-in-folder-folded' {
  # A file in a folded group: its group opens, and the file is selected.
  $dir = New-GroupDir 'rexplorer-smoke-showfold'
  try {
    $env:REXPLORER_FOLDER_HANDLER = '1'
    try { Launch-Grouped $dir } finally { Remove-Item Env:REXPLORER_FOLDER_HANDLER -ErrorAction SilentlyContinue }
    $list = Get-List $script:main
    if (-not (Wait-Until { (Get-Count $script:main) -eq 7 -and [W]::ShownAt($dir) -eq $script:main } 5000)) { return @('FAIL', "count=$(Get-Count $script:main) listed=$([W]::ShownAt($dir) -eq $script:main)") }
    $folded = Wait-Until { Click-At $list ([int][W]::SendMessage($list, 0x8062, [IntPtr]0, [IntPtr]::Zero)); (Gstate $list) -like 'g0=3*' } 5000
    if (-not $folded -or [W]::ShownAt($dir) -ne $script:main) { return @('FAIL', "folded=$folded") }
    $hr = [W]::ShowItems($dir, [string[]]@('a2.txt'))
    $picked = { $rows = Get-RowNames $list; ((Get-SelectedRows $list) | ForEach-Object { [IO.Path]::GetFileNameWithoutExtension($rows[$_]) }) -join ',' }
    $ok = Wait-Until { (& $picked) -eq 'a2' } 3000
    $d = "folded=$folded; asked a2 hr=$hr, selected $(& $picked), groups $(Gstate $list)"
    if ($ok -and $hr -eq 0 -and (Gstate $list) -like 'g0=0*') { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'columns-fold-select' {
  # No row of a folded group stays selected, whatever selects it: the list's own select-all, one row set as a drag or
  # Shift+click sets it, Invert, Select all. A double click on a group header's text folds the group through the listing
  # (the list and the listing agree) and unfolds it again; one on the chevron ends where two clicks would: open again.
  $dir = New-GroupDir 'rexplorer-smoke-foldsel'
  try {
    Launch-Grouped $dir
    if (-not (Wait-Until { (Get-Count $script:main) -eq 7 } 5000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    Start-Sleep -Milliseconds 800
    $list = Get-List $script:main
    $null = [W]::SendMessage($list, 0x8060, [IntPtr]0, [IntPtr]::Zero)
    [W]::SetItemState($list, -1, 2, 2); Start-Sleep -Milliseconds 200
    $all = (Get-SelectedRows $list) -join ','
    [W]::SetItemState($list, 1, 2, 2); Start-Sleep -Milliseconds 200
    $one = (Get-SelectedRows $list) -join ','
    $null = Send-Command 56; Start-Sleep -Milliseconds 300
    $inv = (Get-SelectedRows $list) -join ','
    $null = Send-Command 75; Start-Sleep -Milliseconds 300
    $status = Get-Status
    $null = [W]::SendMessage($list, 0x8060, [IntPtr]0, [IntPtr]::Zero)
    [W]::SetItemState($list, -1, 0, 3)
    $chev = [int][W]::SendMessage($list, 0x8062, [IntPtr]0, [IntPtr]::Zero)
    Dbl-At $list ($chev + 160)
    $byText = Gstate $list
    Dbl-At $list ($chev + 160)
    $textAgain = Gstate $list
    Dbl-At $list $chev
    $byChevron = Gstate $list
    $d = "group 0 folded: list select-all kept '$all', row 1 set '$one', Invert '$inv', Select all '$status'; double click on the header text: $byText, again: $textAgain; on the chevron: $byChevron"
    if ($all -eq '4,5,6' -and $one -eq '4,5,6' -and $inv -eq '' -and $status -like '7 items, 3 selected*' -and $byText -eq 'g0=3 g1=0' -and $textAgain -eq 'g0=0 g1=0' -and $byChevron -eq 'g0=0 g1=0') { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'columns-fold-menu' {
  # The Sort menu folds every group ("Collapse all groups" leaves no selected row and no row with a rectangle, "Expand all
  # groups" brings the rows back); a right click on a group's header band opens a menu that folds that group alone.
  $dir = New-GroupDir 'rexplorer-smoke-foldmenu'
  try {
    Launch-Grouped $dir
    if (-not (Wait-Until { (Get-Count $script:main) -eq 7 } 5000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    Start-Sleep -Milliseconds 800
    $list = Get-List $script:main
    [W]::SetItemState($list, -1, 0, 3); [W]::SetItemState($list, 1, 3, 3)
    Click-Button (Get-CmdBar) 47; $null = Wait-Menu 2000
    $entries = @([W]::MenuEntries($script:menu))
    $offered = ($entries -contains 'Collapse all groups') -and ($entries -contains 'Expand all groups')
    $null = Menu-Pick 'Collapse all groups'; Start-Sleep -Milliseconds 600
    $folded = Gstate $list
    $hidden = @(0..6 | Where-Object { (Get-Rect $list 0x100E $_ 0).ok -eq 0 }).Count
    $selected = (Get-SelectedRows $list).Count
    Click-Button (Get-CmdBar) 47; $null = Wait-Menu 2000
    $null = Menu-Pick 'Expand all groups'; Start-Sleep -Milliseconds 600
    $open = Gstate $list
    $shown = @(0..6 | Where-Object { (Get-Rect $list 0x100E $_ 0).ok -ne 0 }).Count
    $at = [int][W]::SendMessage($list, 0x8062, [IntPtr]0, [IntPtr]::Zero)
    $null = [W]::PostMessage($list, 0x204, [IntPtr]2, [IntPtr]$at); $null = [W]::PostMessage($list, 0x205, [IntPtr]0, [IntPtr]$at)
    $menu = (Wait-Menu 3000) -ne [IntPtr]::Zero
    $first = if ($menu) { (@([W]::MenuEntries($script:menu)) | Select-Object -First 1) } else { '' }
    if ($menu) { $null = Menu-Pick 'Collapse group'; Start-Sleep -Milliseconds 600 }
    $one = Gstate $list
    $d = "Sort menu offers both=$offered; Collapse all: $folded, rows without a rectangle=$hidden of 7, selected rows=$selected; Expand all: $open, rows with a rectangle=$shown of 7; right click on the header: menu=$menu first entry '$first', after Collapse group: $one"
    if ($offered -and $folded -eq 'g0=3 g1=3' -and $hidden -eq 7 -and $selected -eq 0 -and $open -eq 'g0=0 g1=0' -and $shown -eq 7 -and $menu -and $first -eq 'Collapse group' -and $one -eq 'g0=3 g1=0') { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'search-open-location' {
  # One search result's menu has "Open file location" right after Open; it opens the folder in this tab with the file
  # selected, and Back returns to the results. The search the user ran with Enter is kept in searches.txt.
  $root = Join-Path $env:TEMP "rexplorer-smoke-location-$PID"
  Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Path (Join-Path $root 'inner') -Force | Out-Null
  [IO.File]::WriteAllText((Join-Path $root 'inner\zqneedle1.txt'), 'x'); [IO.File]::WriteAllText((Join-Path $root 'inner\other.txt'), 'x')
  try {
    if (-not (Launch-Fresh $root)) { return @('FAIL', 'no main window within 5 s') }
    $box = [W]::VisibleEdit($script:main); $list = Get-List $script:main
    if (-not (Wait-Until { (Get-Count $script:main) -eq 1 -and (Get-Title $script:main) -like 'rexplorer-smoke-location*' } 5000)) { return @('FAIL', "no folder: '$(Get-Title $script:main)'") }
    $null = [W]::SendText($box, 0x0C, [IntPtr]::Zero, 'zqneedle1')
    $null = [W]::PostMessage($box, 0x100, [IntPtr]0x0D, [IntPtr]::Zero)
    if (-not (Wait-Until { (Get-Title $script:main).StartsWith('Search') -and (Get-Count $script:main) -eq 1 } 8000)) { return @('FAIL', "no result: '$(Get-Title $script:main)' count=$(Get-Count $script:main)") }
    [W]::SetItemState($list, -1, 0, 3); [W]::SetItemState($list, 0, 3, 3)
    $null = [W]::PostMessage($list, 0x7B, [IntPtr]0, [IntPtr](-1))
    if ((Wait-Menu 8000) -eq [IntPtr]::Zero) { return @('FAIL', 'no context menu') }
    $e = @([W]::MenuEntries($script:menu) | ForEach-Object { $_.TrimStart('*') })
    # The shell's Open in the shell's language (the menu's own words follow the profile's).
    $verb = @((New-Object -ComObject Shell.Application).NameSpace((Join-Path $root 'inner')).ParseName('zqneedle1.txt').Verbs() | ForEach-Object { $_.Name.Replace('&', '') } | Where-Object { $_ })[0]
    $open = [Array]::IndexOf($e, $verb)
    $after = $open -ge 0 -and $e.Count -gt $open + 1 -and $e[$open + 1] -eq 'Open file location'
    $null = Menu-Pick 'Open file location'
    $there = Wait-Until { (Get-Title $script:main) -eq 'inner - rexplorer' -and (Get-Count $script:main) -eq 2 } 5000
    Start-Sleep -Milliseconds 500
    $rows = Get-SelectedRows $list; $name = if ($rows.Count -eq 1) { [W]::ItemText($list, $rows[0]) } else { '' }
    $null = Send-Command 1
    $back = Wait-Until { (Get-Title $script:main).StartsWith('Search') -and (Get-Count $script:main) -eq 1 } 5000
    $kept = Join-Path $script:fake 'rexplorer\searches.txt'
    $file = if (Test-Path $kept) { (Get-Content $kept -Raw).Trim() } else { '<none>' }
    $d = "menu [$($e -join ' | ')]: Open file location right after Open=$after; went to 'inner - rexplorer' with 2 rows=$there, selected '$name'; Back to the results=$back; searches.txt '$file'"
    if ($after -and $there -and $name -eq 'zqneedle1.txt' -and $back -and $file -eq 'zqneedle1') { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'search-kept-by-user' {
  # A search that ran because typing paused is kept only when the user picks a result (a key in the list), not when a
  # row is selected without the user's input.
  $root = Join-Path $env:TEMP "rexplorer-smoke-kept-$PID"
  New-Item -ItemType Directory -Path $root -Force | Out-Null
  [IO.File]::WriteAllText((Join-Path $root 'zqkept1.txt'), 'x'); [IO.File]::WriteAllText((Join-Path $root 'other.txt'), 'x')
  try {
    if (-not (Launch-Fresh $root)) { return @('FAIL', 'no main window within 5 s') }
    $box = [W]::VisibleEdit($script:main); $list = Get-List $script:main
    if (-not (Wait-Until { (Get-Count $script:main) -eq 2 } 5000)) { return @('FAIL', "no folder: '$(Get-Title $script:main)'") }
    $null = [W]::SendText($box, 0x0C, [IntPtr]::Zero, 'zqkept1')
    if (-not (Wait-Until { (Get-Title $script:main).StartsWith('Search') -and (Get-Count $script:main) -eq 1 } 8000)) { return @('FAIL', "no result: '$(Get-Title $script:main)'") }
    $kept = Join-Path $script:fake 'rexplorer\searches.txt'
    $read = { if (Test-Path $kept) { (Get-Content $kept -Raw).Trim() } else { '<none>' } }
    [W]::SetItemState($list, -1, 0, 3); [W]::SetItemState($list, 0, 3, 3)
    Start-Sleep -Milliseconds 300
    $byProgram = & $read
    [W]::SetItemState($list, -1, 0, 3)
    $null = [W]::PostMessage($list, 0x100, [IntPtr]0x24, [IntPtr]::Zero) # Home selects the first result
    $null = Wait-Until { (& $read) -eq 'zqkept1' } 3000
    $byKey = & $read
    $d = "searches.txt after a selection without input '$byProgram', after Home in the list '$byKey'"
    if ($byProgram -eq '<none>' -and $byKey -eq 'zqkept1') { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'views-drop-mark' {
  # A drag over a folder row marks it (drawn as hovered); a file row, blank space, a refresh, a scroll, another tab and
  # leaving take the mark away. The drag is the list's own drop target driven by window messages (WM_APP+0x63).
  $dir = Join-Path $env:TEMP "rexplorer-smoke-dropmark-$PID"
  New-Item -ItemType Directory -Path (Join-Path $dir 'sub') -Force | Out-Null
  [IO.File]::WriteAllText((Join-Path $dir 'a.txt'), 'x')
  try {
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window within 5 s') }
    $list = Get-List $script:main
    if (-not (Wait-Until { (Get-Count $script:main) -eq 2 } 5000)) { return @('FAIL', "no folder: '$(Get-Title $script:main)'") }
    $names = Get-RowNames $list
    $folder = [Array]::IndexOf($names, 'sub'); $file = 1 - $folder
    $at = { param($i) $r = [W]::ItemRect($list, $i); [IntPtr]((($r.L + 20) -band 0xFFFF) -bor ((([int](($r.T + $r.B) / 2)) -band 0xFFFF) -shl 16)) }
    $drag = { param($p) [int][W]::SendMessage($list, 0x8063, [IntPtr]0, $p) }
    $marked = { [int][W]::SendMessage($list, 0x8063, [IntPtr]2, [IntPtr]::Zero) - 1 }
    $out = [ordered]@{}
    $e = & $drag (& $at $folder); $out.folder = & $marked
    $null = & $drag (& $at $file); $out.file = & $marked
    $r = [W]::ItemRect($list, $file); $null = & $drag ([IntPtr]((($r.L + 20) -band 0xFFFF) -bor ((($r.B + 60) -band 0xFFFF) -shl 16))); $out.blank = & $marked
    $null = & $drag (& $at $folder); $out.again = & $marked
    $null = Send-Command 4; $null = Wait-Until { (& $marked) -lt 0 } 3000; $out.refresh = & $marked
    $null = Wait-Until { (Get-Count $script:main) -eq 2 } 3000
    $null = & $drag (& $at $folder); $out.again2 = & $marked
    $null = [W]::SendMessage($list, 0x1014, [IntPtr]0, [IntPtr]1); $out.scroll = & $marked
    $null = & $drag (& $at $folder); $out.again3 = & $marked
    $null = [W]::SendMessage($list, 0x8063, [IntPtr]1, [IntPtr]::Zero); $out.leave = & $marked
    $null = & $drag (& $at $folder); $out.again4 = & $marked
    $null = Send-Command 10; $null = Wait-Until { (& $marked) -lt 0 } 3000; $out.tab = & $marked
    $null = [W]::SendMessage($list, 0x8063, [IntPtr]1, [IntPtr]::Zero)
    $d = "effect $e; marked row: " + (($out.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' ') + " (folder row $folder)"
    $ok = $out.folder -eq $folder -and $out.file -lt 0 -and $out.blank -lt 0 -and $out.again -eq $folder -and $out.refresh -lt 0 -and $out.again2 -eq $folder -and $out.scroll -lt 0 -and $out.again3 -eq $folder -and $out.leave -lt 0 -and $out.again4 -eq $folder -and $out.tab -lt 0
    if ($e -gt 0 -and $ok) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'folder-menu-tabs' {
  # A folder's menu in the list has Open in new tab and Open in new window; a file's has neither. Open in new tab
  # keeps this tab and adds a background one.
  $dir = Join-Path $env:TEMP "rexplorer-smoke-tabs-$PID"
  New-Item -ItemType Directory -Path (Join-Path $dir 'subfolder') -Force | Out-Null
  Set-Content -Path (Join-Path $dir 'afile.txt') -Value 'x'
  try {
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window within 5 s') }
    $list = Get-List $script:main
    if (-not (Wait-Until { (Get-Count $script:main) -eq 2 } 4000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    $seen = @()
    foreach ($row in 0, 1) {
      [W]::SetItemState($list, -1, 0, 3); [W]::SetItemState($list, $row, 3, 3)
      $name = [W]::ItemText($list, $row)
      $null = [W]::PostMessage($list, 0x7B, [IntPtr]0, [IntPtr](-1))
      if ((Wait-Menu 8000) -eq [IntPtr]::Zero) { return @('FAIL', "no context menu on '$name'") }
      $e = @([W]::MenuEntries($script:menu) | ForEach-Object { $_.TrimStart('*') })
      Close-Menu
      $seen += "'$name' [$($e -join ' | ')]"
      $tab = [Array]::IndexOf($e, 'Open in new tab'); $win = [Array]::IndexOf($e, 'Open in new window')
      if ($name -eq 'subfolder') { if ($tab -lt 1 -or $win -ne $tab + 1) { return @('FAIL', ($seen -join '; ')) } }
      elseif ($tab -ge 0 -or $win -ge 0) { return @('FAIL', ($seen -join '; ')) }
    }
    [W]::SetItemState($list, -1, 0, 3); [W]::SetItemState($list, 0, 3, 3)
    $orig = Get-Title $script:main
    $null = [W]::PostMessage($list, 0x7B, [IntPtr]0, [IntPtr](-1))
    if ((Wait-Menu 8000) -eq [IntPtr]::Zero) { return @('FAIL', 'no context menu for the pick') }
    $null = Menu-Pick 'Open in new tab'
    Start-Sleep -Milliseconds 800
    $stayed = (Get-Title $script:main) -eq $orig
    $null = Send-Command 12
    $tab = Wait-Until { (Get-Title $script:main) -eq 'subfolder - rexplorer' } 3000
    $d = "$($seen -join '; '); Open in new tab: stayed on '$orig'=$stayed, Ctrl+Tab -> '$(Get-Title $script:main)'=$tab"
    if ($stayed -and $tab) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'send-to-zip' {
  # A file's menu, Send to > Compressed (zipped) folder, as a user picks it with the keys: the new zip comes up alone
  # selected with its name being edited, as in Explorer. Both entries are the shell's, in Windows' language: Send to is
  # the submenu that lists the zip target of the SendTo folder, by that target's own name.
  $dir = Join-Path $env:TEMP "rexplorer-smoke-zip-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  Set-Content -Path (Join-Path $dir 'zipme.txt') -Value 'x'
  try {
    $sendTo = (New-Object -ComObject Shell.Application).NameSpace([Environment]::GetFolderPath('SendTo'))
    $zipName = @($sendTo.Items() | Where-Object { $_.Path -like '*.ZFSendToTarget' } | ForEach-Object Name)[0]
    if (-not $zipName) { return @('SKIP', 'no Compressed (zipped) folder in the SendTo folder') }
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window within 5 s') }
    $list = Get-List $script:main
    if (-not (Wait-Until { (Get-Count $script:main) -eq 1 } 4000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    [W]::SetItemState($list, -1, 0, 3); [W]::SetItemState($list, 0, 3, 3)
    $null = [W]::PostMessage($list, 0x7B, [IntPtr]0, [IntPtr](-1))
    if (($root = Wait-Menu 8000) -eq [IntPtr]::Zero) { return @('FAIL', 'no context menu on zipme.txt') }
    $e = @([W]::MenuEntries($root) | ForEach-Object { $_ -replace '^\*', '' })
    # Each entry in turn, Right to open its submenu (Send to first where Windows speaks English), until one lists the zip.
    $order = @(@($e | Where-Object { $_ -eq 'Send to' }) + @($e | Where-Object { $_ -ne 'Send to' -and $_ -ne '-' }))
    $picked = $false
    foreach ($name in $order) {
      $script:menu = $root
      $k = [Array]::IndexOf($e, $name)
      for ($n = 0; $n -le 2 * $e.Count -and @([W]::MenuEntries($root))[$k] -notlike '[*]*'; $n++) { $null = [W]::PostMessage($root, 0x100, [IntPtr]0x28, [IntPtr]::Zero); Start-Sleep -Milliseconds 30 }
      $null = [W]::PostMessage($root, 0x100, [IntPtr]0x27, [IntPtr]::Zero)
      if (-not (Wait-Until { $script:menu = [W]::VisibleOfProcess([uint32]$script:cur.Id, '#32768'); $script:menu -ne $root } 1500)) { continue }
      if (@([W]::MenuEntries($script:menu) | ForEach-Object { $_ -replace '^\*', '' }) -contains $zipName) { $picked = Menu-Pick $zipName; break }
      $null = [W]::PostMessage($script:menu, 0x100, [IntPtr]0x25, [IntPtr]::Zero)
      $null = Wait-Until { [W]::VisibleOfProcess([uint32]$script:cur.Id, '#32768') -eq $root } 1500
    }
    if (-not $picked) { $script:menu = $root; Close-Menu; return @('FAIL', "no submenu of [$($e -join ' | ')] lists '$zipName'") }
    $made = Wait-Until { @(Get-ChildItem -LiteralPath $dir -Filter *.zip).Count -eq 1 } 10000
    $script:edit = [IntPtr]::Zero
    $editing = Wait-Until { $script:edit = [W]::SendMessage($list, 0x1018, [IntPtr]::Zero, [IntPtr]::Zero); $script:edit -ne [IntPtr]::Zero } 8000
    $rows = Get-RowNames $list
    $sel = @(Get-SelectedRows $list | ForEach-Object { $rows[$_] })
    $editText = if ($editing) { Get-Title $script:edit } else { '' }
    if ($editing) { $null = [W]::PostMessage($script:edit, 0x100, [IntPtr]0x1B, [IntPtr]::Zero) }
    $d = "'$zipName' picked; zip on disk=$made ($(@(Get-ChildItem -LiteralPath $dir | ForEach-Object Name) -join ', ')); selected [$($sel -join ', ')]; label edit open=$editing reading '$editText'"
    if ($made -and $editing -and $sel.Count -eq 1 -and $sel[0] -like '*.zip') { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'desktop-send-to-zip' {
  # The same on Explorer's desktop with the --desktop helper (#119): its menu, opened as Shift+F10 opens it (the
  # helper's own key-menu message) and picked by keys, leaves the new zip alone selected with its name being edited.
  if (-not $UserState) { return @('SKIP', "writes a file and its zip to this account's Desktop: needs -UserState") }
  if ([W]::FindWindow('RexDesktop', [NullString]::Value) -ne [IntPtr]::Zero) { return @('SKIP', 'a desktop helper already runs in this session') }
  # A $null title would arrive as "" and match no window.
  $tops = @([W]::FindWindow('Progman', [NullString]::Value)); $w = [IntPtr]::Zero
  while (($w = [W]::FindWindowEx([IntPtr]::Zero, $w, 'WorkerW', [NullString]::Value)) -ne [IntPtr]::Zero) { $tops += $w }
  $views = @($tops | ForEach-Object { [W]::FindWindowEx($_, [IntPtr]::Zero, 'SHELLDLL_DefView', [NullString]::Value) } | Where-Object { $_ -ne [IntPtr]::Zero })
  $list = if ($views) { [W]::FindWindowEx($views[0], [IntPtr]::Zero, 'SysListView32', [NullString]::Value) } else { [IntPtr]::Zero }
  if ($list -eq [IntPtr]::Zero) { return @('SKIP', 'no Explorer desktop in this session') }
  $sendTo = (New-Object -ComObject Shell.Application).NameSpace([Environment]::GetFolderPath('SendTo'))
  $zipName = @($sendTo.Items() | Where-Object { $_.Path -like '*.ZFSendToTarget' } | ForEach-Object Name)[0]
  if (-not $zipName) { return @('SKIP', 'no Compressed (zipped) folder in the SendTo folder') }
  # An extension no program claims: Explorer shows it even with extensions hidden, so the file and its zip differ.
  $name = "rexplorer-smoke-zip-$PID"; $desk = [Environment]::GetFolderPath('Desktop')
  $file = Join-Path $desk "$name.zqsmoke"; $zip = Join-Path $desk "$name.zip"
  $script:fake = Join-Path $env:TEMP "rexplorer-smoke-appdata-$PID"; $sent = $false
  try {
    Set-Content -LiteralPath $file -Value 'x'; New-Profile $script:fake
    $appdata = $env:APPDATA; try { $env:APPDATA = $script:fake; $script:cur = Start-App '--desktop' } finally { $env:APPDATA = $appdata }
    if (-not (Wait-Until { ($script:helper = [W]::FindOfProcess([uint32]$script:cur.Id, 'RexDesktop')) -ne [IntPtr]::Zero } 5000)) { return @('FAIL', 'no helper window within 5 s') }
    if (-not (Wait-Until { (Get-RowNames $list) -contains "$name.zqsmoke" } 8000)) { return @('FAIL', "the desktop does not list $name.zqsmoke") }
    $row = [Array]::IndexOf((Get-RowNames $list), "$name.zqsmoke")
    # To the list, row -1 means every row: never select, and never send, the account's whole Desktop.
    if ($row -lt 0) { return @('FAIL', "the desktop stopped listing $name.zqsmoke") }
    [W]::SetItemState($list, -1, 0, 3); [W]::SetItemState($list, $row, 3, 3)
    $picked = Get-SelectedRows $list
    if ($picked.Count -ne 1 -or (Get-RowNames $list)[$picked[0]] -ne "$name.zqsmoke") { return @('FAIL', 'the scratch file is not the only selected item') }
    $null = [W]::PostMessage($script:helper, 0x8062, $list, [IntPtr]::Zero)
    if (($script:menu = Wait-Menu 8000) -eq [IntPtr]::Zero) { return @('FAIL', 'no helper menu') }
    $root = $script:menu; $e = @([W]::MenuEntries($root) | ForEach-Object { $_ -replace '^\*', '' }); $k = [Array]::IndexOf($e, 'Send to')
    if ($k -lt 0) { Close-Menu; return @('SKIP', "no 'Send to' in [$($e -join ' | ')] (not English Windows)") }
    for ($n = 0; $n -le 2 * $e.Count -and @([W]::MenuEntries($root))[$k] -notlike '[*]*'; $n++) { $null = [W]::PostMessage($root, 0x100, [IntPtr]0x28, [IntPtr]::Zero); Start-Sleep -Milliseconds 30 }
    $null = [W]::PostMessage($root, 0x100, [IntPtr]0x27, [IntPtr]::Zero)
    $null = Wait-Until { $script:menu = [W]::VisibleOfProcess([uint32]$script:cur.Id, '#32768'); $script:menu -ne $root } 1500
    if (-not (Menu-Pick $zipName)) { $script:menu = $root; Close-Menu; return @('FAIL', "Send to does not list '$zipName'") }
    $sent = $true; $made = Wait-Until { Test-Path -LiteralPath $zip } 10000
    $editing = Wait-Until { ($script:edit = [W]::SendMessage($list, 0x1018, [IntPtr]::Zero, [IntPtr]::Zero)) -ne [IntPtr]::Zero } 8000
    $rows = Get-RowNames $list; $sel = @(Get-SelectedRows $list | ForEach-Object { $rows[$_] })
    if ($editing) { $null = [W]::PostMessage($script:edit, 0x100, [IntPtr]0x1B, [IntPtr]::Zero) }
    $d = "'$zipName' picked; zip on disk=$made; selected [$($sel -join ', ')]; label edit open=$editing"
    if ($made -and $editing -and $sel.Count -eq 1 -and ($sel[0] -eq $name -or $sel[0] -eq "$name.zip")) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally {
    Stop-App $script:cur; Remove-Item $script:fake -Recurse -Force -ErrorAction SilentlyContinue
    # A zip Explorer is still writing would land on the Desktop after this: wait for it before removing both.
    if ($sent) { $null = Wait-Until { Test-Path -LiteralPath $zip } 10000 }
    Start-Sleep -Milliseconds 300; Remove-Item -LiteralPath $file, $zip -Force -ErrorAction SilentlyContinue
  }
}

Run-Check 'search-options-narrow' {
  # The narrowest window at 225 % text size, with the extra button of search results: labels go, every button stays
  # inside the bar and More opens its menu; widened, the labels are back.
  if (-not ('RexSmoke.Move' -as [type])) { Add-Type -Namespace RexSmoke -Name Move -MemberDefinition '[DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool repaint);' }
  $dir = Join-Path $env:TEMP "rexplorer-smoke-narrow-$PID"
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  Set-Content -Path (Join-Path $dir 'zqnarrow1.txt') -Value 'x'
  try {
    $env:REXPLORER_TEXT_SCALE = '225'
    try { if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window within 5 s') } } finally { Remove-Item Env:REXPLORER_TEXT_SCALE -ErrorAction SilentlyContinue }
    $null = [RexSmoke.Move]::MoveWindow($script:main, 20, 20, 1500, 700, $true)
    $null = Wait-Until { (Get-Count $script:main) -eq 1 } 4000
    $box = [W]::VisibleEdit($script:main)
    $null = [W]::SendText($box, 0x0C, [IntPtr]::Zero, 'zqnarrow')
    $null = [W]::PostMessage($box, 0x100, [IntPtr]0x0D, [IntPtr]::Zero)
    if (-not (Wait-Until { (Get-Title $script:main).StartsWith('Search') -and (Get-Count $script:main) -eq 1 } 8000)) { return @('FAIL', "no result: '$(Get-Title $script:main)'") }
    $bar = Get-CmdBar
    $at = { $r = New-Object W+RECT; $null = [W]::GetClientRect($bar, [ref]$r); $c = @(41, 47, 81, 18, 24 | ForEach-Object { [int][W]::SendMessage($bar, 0x8045, [IntPtr]$_, [IntPtr]::Zero) }); @{ width = $r.R; centers = $c } }
    $null = [RexSmoke.Move]::MoveWindow($script:main, 20, 20, 400, 700, $true); Start-Sleep -Milliseconds 400
    $narrow = & $at
    if ($env:REXPLORER_SHOT) { $s = Get-WindowBitmap $script:main; $s.Save($env:REXPLORER_SHOT); $s.Dispose() }
    $inside = @($narrow.centers | Where-Object { $_ -ge 0 -and ($_ + 10) -le $narrow.width }).Count
    Click-Button $bar 18; $menu = (Wait-Menu 3000) -ne [IntPtr]::Zero; if ($menu) { Close-Menu }
    $null = [RexSmoke.Move]::MoveWindow($script:main, 20, 20, 1500, 700, $true); Start-Sleep -Milliseconds 400
    $wide = & $at
    $d = "narrow bar $($narrow.width) px, centers $($narrow.centers -join ','); More's menu=$menu; wide $($wide.width) px, centers $($wide.centers -join ',')"
    if ($inside -eq 5 -and $menu -and $wide.centers[1] -gt $narrow.centers[1]) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'search-options' {
  # The Search options button (command 81) shows only for search results. Current folder only keeps the root's
  # own match and drops the one in a subfolder, with no text added to the box.
  $dir = Join-Path $env:TEMP "rexplorer-smoke-scope-$PID"
  New-Item -ItemType Directory -Path (Join-Path $dir 'inner') -Force | Out-Null
  Set-Content -Path (Join-Path $dir 'zqscope1.txt') -Value 'x'; Set-Content -Path (Join-Path $dir 'inner\zqscope2.txt') -Value 'x'
  try {
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window within 5 s') }
    $bar = Get-CmdBar
    if (-not (Wait-Until { (Get-Count $script:main) -eq 2 } 4000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    $before = Get-ButtonState $bar 81
    $box = [W]::VisibleEdit($script:main)
    $null = [W]::SendText($box, 0x0C, [IntPtr]::Zero, 'zqscope')
    $null = [W]::PostMessage($box, 0x100, [IntPtr]0x0D, [IntPtr]::Zero)
    if (-not (Wait-Until { (Get-Title $script:main).StartsWith('Search') -and (Get-Count $script:main) -eq 2 } 8000)) { return @('FAIL', "no deep result: '$(Get-Title $script:main)' count=$(Get-Count $script:main)") }
    $during = Get-ButtonState $bar 81
    Click-Button $bar 81
    if ((Wait-Menu 5000) -eq [IntPtr]::Zero) { return @('FAIL', 'Search options showed no menu') }
    $e = @([W]::MenuEntries($script:menu) | ForEach-Object { $_.TrimStart('*') })
    $has = ($e -contains 'Current folder only') -and ($e -contains 'All subfolders') -and ($e -contains 'Kind') -and ($e -contains 'Date modified') -and ($e -contains 'Size')
    $null = Menu-Pick 'Current folder only'
    $shallow = Wait-Until { (Get-Count $script:main) -eq 1 } 8000
    $text = Get-Title $box
    $null = Go-Address $dir
    $left = Wait-Until { -not (Get-Title $script:main).StartsWith('Search') } 3000
    $after = Get-ButtonState $bar 81
    $d = "button state: folder=$before, search=$during, folder again=$after; menu [$($e -join ' | ')]; Current folder only -> count $(Get-Count $script:main) (want 1)=$shallow, box '$text'"
    if ($before -eq -1 -and $during -ne -1 -and $has -and $shallow -and $left -and $after -eq -1) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'crumb-menu' {
  # A context menu on the breadcrumb (the Menu key / Shift+F10 send WM_CONTEXTMENU with -1): Copy address and Edit address.
  try {
    if (-not (Launch-Fresh 'C:\Windows')) { return @('FAIL', 'no main window within 5 s') }
    Wait-Until { (Get-Count $script:main) -ge 1 } 3000 | Out-Null
    $crumbs = [W]::FindWindowEx($script:main, [IntPtr]::Zero, 'RexCrumbs', $null)
    if ($crumbs -eq [IntPtr]::Zero) { return @('FAIL', 'no RexCrumbs window') }
    $null = [W]::PostMessage($crumbs, 0x7B, [IntPtr]0, [IntPtr](-1))
    if ((Wait-Menu 5000) -eq [IntPtr]::Zero) { return @('FAIL', 'no popup menu on the breadcrumb') }
    $e = @([W]::MenuEntries($script:menu) | ForEach-Object { $_.TrimStart('*') })
    $has = ($e -contains 'Copy address') -and ($e -contains 'Edit address')
    $null = Menu-Pick 'Edit address'
    $edit = Wait-Until { [W]::VisibleEdit($script:main) -ne [IntPtr]::Zero } 3000
    $d = "menu [$($e -join ' | ')]; Edit address showed the address box=$edit"
    if ($has -and $edit) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh }
}

Run-Check 'columns-filter' {
  # Filter by Type from the Sort menu: the values, a pick, "4 of 6 items", the popup back at once with Clear filter,
  # F5 keeps it, Up and Back clear it; a click in the header's last 20 px opens the values.
  $dir = New-TypesDir 'rexplorer-smoke-filter'
  try {
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window') }
    if (-not (Wait-Until { (Get-Count $script:main) -eq 6 } 5000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    $ns = (New-Object -ComObject Shell.Application).NameSpace($dir)
    $typeTitle = $ns.GetDetailsOf($null, 2); $txtType = $ns.GetDetailsOf($ns.ParseName('a1.txt'), 2)
    Click-Button (Get-CmdBar) 47
    $null = Wait-Menu 2000
    $hasEntry = Menu-Pick "Filter by $typeTitle"
    Start-Sleep -Milliseconds 500; $null = Wait-Menu 2000
    $values = @([W]::MenuEntries($script:menu))
    $null = Menu-Pick $txtType
    $four = Wait-Until { (Get-Count $script:main) -eq 4 } 3000
    $status = Get-Status
    Start-Sleep -Milliseconds 500; $null = Wait-Menu 1500
    $clear = @([W]::MenuEntries($script:menu)) -contains 'Clear filter'
    Close-Menu
    $null = Send-Command 4; Start-Sleep -Milliseconds 1000
    $f5 = (Get-Count $script:main) -eq 4 -and (Get-Status) -eq '4 of 6 items'
    $t0 = Get-Title $script:main
    # Up has landed when the status bar counts the parent's items: the title changes when the load starts, and Back
    # during a load cancels it and returns to the filtered folder.
    $null = Send-Command 3; $null = Wait-Until { (Get-Title $script:main) -ne $t0 -and (Get-Status) -match '^\d+ items?$' } 4000
    $null = Send-Command 1
    $cleared = Wait-Until { (Get-Title $script:main) -eq $t0 -and (Get-Count $script:main) -eq 6 -and (Get-Status) -eq '6 items' } 5000
    $list = Get-List $script:main; $hdr = [W]::FindWindowEx($list, [IntPtr]::Zero, 'SysHeader32', $null)
    $r = Hdr-Rect $hdr 2; $at = [IntPtr](([int](($r.T + $r.B) / 2) -shl 16) -bor ($r.R - 10))
    $null = [W]::PostMessage($hdr, 0x201, [IntPtr]1, $at); $null = [W]::PostMessage($hdr, 0x202, [IntPtr]0, $at)
    $zone = (Wait-Menu 2000) -ne [IntPtr]::Zero
    if ($zone) { Close-Menu }
    $d = "Filter by $typeTitle in the Sort menu=$hasEntry, values '$($values -join ' / ')', count 4=$four status '$status', popup reopened with Clear filter=$clear, F5 keeps it=$f5, Up and Back clear it=$cleared (status '$(Get-Status)'), header zone click opens the values=$zone"
    if ($hasEntry -and $values.Count -eq 2 -and $four -and $status -eq '4 of 6 items' -and $clear -and $f5 -and $cleared -and $zone) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item (Split-Path $dir) -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'show-in-folder-filtered' {
  # A file a column filter holds back: the filter goes and the file is selected. Then a new folder whose name is being
  # typed: the request drops the typing, and the folder keeps the name it was made with.
  $dir = New-TypesDir 'rexplorer-smoke-showfilter'
  try {
    $env:REXPLORER_FOLDER_HANDLER = '1'
    try { if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window') } } finally { Remove-Item Env:REXPLORER_FOLDER_HANDLER -ErrorAction SilentlyContinue }
    $mine = { [W]::ShownAt($dir) -eq $script:main }
    if (-not (Wait-Until { (Get-Count $script:main) -eq 6 -and (& $mine) } 5000)) { return @('FAIL', "count=$(Get-Count $script:main) listed=$(& $mine)") }
    $list = Get-List $script:main
    $picked = { $rows = Get-RowNames $list; ((Get-SelectedRows $list) | ForEach-Object { [IO.Path]::GetFileNameWithoutExtension($rows[$_]) }) -join ',' }
    $ns = (New-Object -ComObject Shell.Application).NameSpace($dir)
    Click-Button (Get-CmdBar) 47; $null = Wait-Menu 2000
    $null = Menu-Pick "Filter by $($ns.GetDetailsOf($null, 2))"; Start-Sleep -Milliseconds 500; $null = Wait-Menu 2000
    $null = Menu-Pick $ns.GetDetailsOf($ns.ParseName('a1.txt'), 2)
    $filtered = Wait-Until { (Get-Count $script:main) -eq 4 } 3000
    Start-Sleep -Milliseconds 500; if ((Wait-Menu 1500) -ne [IntPtr]::Zero) { Close-Menu }
    if (-not $filtered -or -not (& $mine)) { return @('FAIL', "filtered=$filtered count=$(Get-Count $script:main)") }
    $null = [W]::ShowItems($dir, [string[]]@('b2.md'))
    $shown = Wait-Until { (Get-Count $script:main) -eq 6 -and (& $picked) -eq 'b2' } 3000
    $d = "filtered=$filtered; asked b2: count $(Get-Count $script:main) selected $(& $picked)"
    $null = Send-Command 53
    $script:edit = [IntPtr]::Zero
    $typing = Wait-Until { $script:edit = [W]::SendMessage($list, 0x1018, [IntPtr]::Zero, [IntPtr]::Zero); $script:edit -ne [IntPtr]::Zero } 5000
    $made = @(Get-ChildItem $dir -Directory | ForEach-Object { $_.Name })
    if ($typing) { $null = [W]::SendText($script:edit, 0x0C, [IntPtr]::Zero, 'half') }
    if (& $mine) { $null = [W]::ShowItems($dir, [string[]]@('c1.log')) }
    $next = Wait-Until { (& $picked) -eq 'c1' } 3000
    Start-Sleep -Milliseconds 500
    $now = @(Get-ChildItem $dir -Directory | ForEach-Object { $_.Name })
    $d += "; new folder typing=$typing made '$($made -join ',')', asked c1: selected $(& $picked), folders now '$($now -join ',')'"
    if ($shown -and $typing -and $next -and $made.Count -eq 1 -and "$made" -eq "$now") { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item (Split-Path $dir) -Recurse -Force -ErrorAction SilentlyContinue }
}

Run-Check 'columns-menu' {
  # The header menu: Size column to fit first (over a column), Size all columns to fit, the columns, More...; More opens
  # Choose Details, Name cannot be unchecked, Enter applies and the new column shows in the header menu, checked.
  $dir = New-TypesDir 'rexplorer-smoke-cols'
  try {
    if (-not (Launch-Fresh $dir)) { return @('FAIL', 'no main window') }
    if (-not (Wait-Until { (Get-Count $script:main) -eq 6 } 5000)) { return @('FAIL', "count=$(Get-Count $script:main)") }
    $list = Get-List $script:main; $hdr = [W]::FindWindowEx($list, [IntPtr]::Zero, 'SysHeader32', $null)
    $nameTitle = (New-Object -ComObject Shell.Application).NameSpace($dir).GetDetailsOf($null, 0)
    $n0 = [int][W]::SendMessage($hdr, 0x1200, [IntPtr]::Zero, [IntPtr]::Zero)
    $null = [W]::SendMessage($list, 0x101E, [IntPtr]2, [IntPtr]300)
    $w0 = (0..($n0 - 1) | ForEach-Object { Col-Width $list $_ })
    Right-Click-Header $list $hdr 2; $null = Wait-Menu 2000
    $e = @([W]::MenuEntries($script:menu)); $checks = [P]::Checks($script:menu)
    $shape = $e[0] -eq 'Size column to fit' -and $e[1] -eq 'Size all columns to fit' -and $e[2] -eq '-' -and $e[$e.Count - 2] -eq '-' -and $e[$e.Count - 1] -eq 'More...'
    $shown = ($checks.ToCharArray() | Where-Object { $_ -eq 'x' }).Count -eq $n0
    $null = Menu-Pick 'Size column to fit'; Start-Sleep -Milliseconds 800
    $w1 = (0..($n0 - 1) | ForEach-Object { Col-Width $list $_ })
    $one = $w1[2] -lt 300 -and $w1[0] -eq $w0[0] -and $w1[1] -eq $w0[1]
    $null = [W]::SendMessage($list, 0x101E, [IntPtr]2, [IntPtr]300); $null = [W]::SendMessage($list, 0x101E, [IntPtr]1, [IntPtr]400)
    Right-Click-Header $list $hdr 0; $null = Wait-Menu 2000
    $null = Menu-Pick 'Size all columns to fit'; Start-Sleep -Milliseconds 800
    $all = (Col-Width $list 1) -lt 400 -and (Col-Width $list 2) -lt 300
    Right-Click-Header $list $hdr 1; $null = Wait-Menu 2000
    $menuTitles = @([W]::MenuEntries($script:menu))
    $null = Menu-Pick 'More...'
    $null = Wait-Until { $script:dlg = [W]::VisibleOfProcess([uint32]$script:cur.Id, 'RexDetails'); $script:dlg -ne [IntPtr]::Zero } 5000
    $dlg = $script:dlg
    if ($dlg -eq [IntPtr]::Zero) { return @('FAIL', "no Choose Details window; menu '$($e -join ' / ')'") }
    $dl = [W]::FindWindowEx($dlg, [IntPtr]::Zero, 'SysListView32', $null)
    $cnt = [int][W]::SendMessage($dl, 0x1004, [IntPtr]::Zero, [IntPtr]::Zero)
    $img = { param($i) ([int][W]::SendMessage($dl, 0x102C, [IntPtr]$i, [IntPtr]0xF000) -shr 12) }
    $firstShown = (0..($n0 - 1) | Where-Object { (& $img $_) -eq 2 }).Count -eq $n0
    $target = -1
    for ($i = 0; $i -lt $cnt; $i++) { if ((& $img $i) -ne 2 -and ($menuTitles -notcontains ([W]::ItemText($dl, $i)))) { $target = $i; break } }
    $extra = [W]::ItemText($dl, $target)
    $nameRow = 0; for ($i = 0; $i -lt $cnt; $i++) { if ([W]::ItemText($dl, $i) -eq $nameTitle) { $nameRow = $i; break } }
    [W]::SetItemState($dl, -1, 0, 3); [W]::SetItemState($dl, $nameRow, 3, 3)
    $null = [W]::PostMessage($dl, 0x100, [IntPtr]0x20, [IntPtr]::Zero); Start-Sleep -Milliseconds 250
    $nameStays = (& $img $nameRow) -eq 2
    [W]::SetItemState($dl, -1, 0, 3); [W]::SetItemState($dl, $target, 3, 3)
    $null = [W]::PostMessage($dl, 0x100, [IntPtr]0x20, [IntPtr]::Zero); Start-Sleep -Milliseconds 250
    $ticked = (& $img $target) -eq 2
    $null = [W]::PostMessage($dl, 0x100, [IntPtr]0x0D, [IntPtr]::Zero)
    $closed = Wait-Until { [W]::VisibleOfProcess([uint32]$script:cur.Id, 'RexDetails') -eq [IntPtr]::Zero } 3000
    $added = Wait-Until { [int][W]::SendMessage($hdr, 0x1200, [IntPtr]::Zero, [IntPtr]::Zero) -eq ($n0 + 1) } 3000
    Right-Click-Header $list $hdr 1; $null = Wait-Menu 2000
    $e2 = @([W]::MenuEntries($script:menu)); $c2 = [P]::Checks($script:menu)
    $at = [Array]::IndexOf($e2, $extra)
    $listed = $at -ge 0 -and $c2[$at] -eq 'x'
    Close-Menu
    $d = "menu shape=$shape, shown ones checked=$shown, fit one only that column=$one, fit all=$all; dialog $cnt rows, shown first and checked=$firstShown, Name stays checked=$nameStays, '$extra' ticked=$ticked, Enter closed=$closed, columns $n0 -> $($n0 + 1)=$added, header menu lists it checked=$listed"
    if ($shape -and $shown -and $one -and $all -and $firstShown -and $nameStays -and $ticked -and $closed -and $added -and $listed) { @('PASS', $d) } else { @('FAIL', $d) }
  } finally { Remove-Fresh; Remove-Item (Split-Path $dir) -Recurse -Force -ErrorAction SilentlyContinue }
}

if ($Screenshots) {
  $shots = Join-Path (Split-Path $PSScriptRoot -Parent) 'docs\screenshots'
  New-Item -ItemType Directory -Path $shots -Force | Out-Null
  Run-Check 'screenshot-dark' { try { Save-Shot 'dark' 'C:\Windows' 'false' (Join-Path $shots 'dark.png') } finally { Remove-Fresh } }
  Run-Check 'screenshot-light' { try { Save-Shot 'light' 'C:\Windows\Web\Wallpaper\Windows' 'true' (Join-Path $shots 'light.png') } finally { Remove-Fresh } }
  Run-Check 'screenshot-home' { try { Save-Shot 'dark' $null 'false' (Join-Path $shots 'home.png') '1 40 40 1480 1040' } finally { Remove-Fresh } }
}
} finally {
  foreach ($n in $SavedEnv.Keys) {
    if ($null -eq $SavedEnv[$n]) { Remove-Item "Env:$n" -ErrorAction SilentlyContinue } else { Set-Item "Env:$n" $SavedEnv[$n] }
  }
  # Only the scratch paths this script named, never whatever %APPDATA% or %LOCALAPPDATA% hold now.
  foreach ($p in $ScratchAppData, $ScratchLocal, $ScratchInstall) {
    if ($p -like '*rexplorer-smoke-*') { Remove-Item -LiteralPath $p -Recurse -Force -ErrorAction SilentlyContinue }
    else { Write-Output "not removed (no 'rexplorer-smoke-' in the path): $p" }
  }
  Remove-Item -LiteralPath "HKCU:\$ScratchReg" -Recurse -Force -ErrorAction SilentlyContinue
  if (-not $TestRootExisted) { Remove-Item 'HKCU:\Software\rexplorer-test' -Recurse -Force -ErrorAction SilentlyContinue }
}
Write-Output ("{0} FAIL, {1} SKIP" -f $script:fails, $script:skips)
if ($script:fails -or ($NoSkip -and $script:skips)) { exit 1 }
exit 0
