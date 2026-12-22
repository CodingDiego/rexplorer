# Keep native and managed UI Automation in separate processes (see smoke.ps1 and #118).
param([long]$Handle, [switch]$Managed)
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
[UiaKids]::Read([IntPtr]$Handle)
}
