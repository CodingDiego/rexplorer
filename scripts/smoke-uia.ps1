# Keep native and managed UI Automation in separate processes (see smoke.ps1 and #118).
# -Serve: a native client that reads "<window> <what> <item>" lines from its input until it ends (the uia-patterns check).
param([long]$Handle, [switch]$Managed, [switch]$Serve)
$ErrorActionPreference = 'Stop'
if ($Managed) {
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
[ManagedKids]::Read([IntPtr]$Handle)
} else {
$ProgressPreference = 'SilentlyContinue'
Add-Type @"
using System; using System.Runtime.InteropServices;
[ComImport, Guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUia { void A1(); void A2(); void A3(); IUiaEl ElementFromHandle(IntPtr h); void A5(); void A6(); void A7(); void A8(); void A9(); void A10(); void A11(); void A12(); void A13(); IUiaWalk RawViewWalker(); }
[ComImport, Guid("d22108aa-8ac5-49a5-837b-37bbb3d7591e"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaEl { void B1(); void B2(); void B3(); void B4(); void B5(); void B6(); void B7(); [return: MarshalAs(UnmanagedType.Struct)] object GetCurrentPropertyValue(int id);
  void B9(); void B10(); void B11(); void B12(); void B13(); [return: MarshalAs(UnmanagedType.IUnknown)] object GetCurrentPattern(int id); }
[ComImport, Guid("fb377fbe-8ea6-46d5-9c73-6499642d3059"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaInvoke { void Invoke(); }
[ComImport, Guid("a8efa66a-0fda-421a-9194-38021f3578ea"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaSelect { void Select(); }
[ComImport, Guid("619be086-1f4e-4ee4-bafa-210128738730"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaExpand { void Expand(); void Collapse(); }
[ComImport, Guid("4042c624-389c-4afc-a630-9df854a541fc"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUiaWalk { void C1(); IUiaEl First(IUiaEl e); void C3(); IUiaEl Next(IUiaEl e); }
public static class UiaKids {
  // "read 0": the window's own element, then its children, each "ControlType|patterns|Selected|ExpandCollapseState|Name"
  // (patterns: i invoke, s selection item, e expand, t toggle). Else the pattern's action on that child. Ends with ".".
  public static void Serve() {
    Console.OutputEncoding = new System.Text.UTF8Encoding(false);
    var u = (IUia)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("ff48dba4-60ef-4201-aa87-54103eef594e")));
    IUiaWalk w = u.RawViewWalker(); string line;
    Console.ReadLine(); // empty, but for a byte order mark (smoke.ps1)
    while ((line = Console.ReadLine()) != null) {
      var a = line.Split(' '); int n = int.Parse(a[2]);
      try {
        var e = u.ElementFromHandle((IntPtr)long.Parse(a[0])); if (a[1] == "read") Show(e);
        e = Item(w, w.First(e));
        for (int i = 0; e != null && (a[1] == "read" || i < n); i++) { if (a[1] == "read") Show(e); e = Item(w, w.Next(e)); }
        if (a[1] == "invoke") ((IUiaInvoke)Pattern(e, 10000)).Invoke();
        if (a[1] == "select") ((IUiaSelect)Pattern(e, 10010)).Select();
        if (a[1] == "expand") ((IUiaExpand)Pattern(e, 10005)).Expand();
        if (a[1] == "collapse") ((IUiaExpand)Pattern(e, 10005)).Collapse();
      } catch (Exception x) { Console.WriteLine("error " + x.Message.Replace("\n", " ")); }
      Console.WriteLine("."); Console.Out.Flush();
    }
  }
  // The scroll bar (50014) is Windows' own child and comes and goes: not counted.
  static IUiaEl Item(IUiaWalk w, IUiaEl e) { while (e != null && P(e, 30003) == "50014") e = w.Next(e); return e; }
  static object Pattern(IUiaEl e, int id) { var p = e.GetCurrentPattern(id); if (p == null) throw new Exception("no pattern " + id + " on '" + P(e, 30005) + "'"); return p; }
  static void Show(IUiaEl e) {
    string p = ""; if (P(e, 30031) == "True") p += "i"; if (P(e, 30036) == "True") p += "s"; if (P(e, 30028) == "True") p += "e"; if (P(e, 30041) == "True") p += "t";
    Console.WriteLine(P(e, 30003) + "|" + p + "|" + P(e, 30079) + "|" + P(e, 30070) + "|" + P(e, 30005).Replace("\n", " "));
  }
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
if ($Serve) { [UiaKids]::Serve() } else { [UiaKids]::Read([IntPtr]$Handle) }
}
