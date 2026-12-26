# Change the size and the scaling of the main screen, for `ci.yml`.
#
#     tools\set_screen.ps1 -Width 1920 -Height 1080 -Percent 150
#
# This changes the settings of whoever runs it, and does not change them back.
param([int]$Width, [int]$Height, [int]$Percent)

$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Display {
    const string U = "user32.dll";

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Mode {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device;
        public ushort SpecVersion, DriverVersion, Size, DriverExtra;
        public uint Fields;
        public int X, Y;
        public uint Orientation, FixedOutput;
        public short Color, Duplex, YResolution, TTOption, Collate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form;
        public ushort LogPixels;
        public uint BitsPerPel, Width, Height, Flags, Frequency;
        public uint A, B, C, D, E, F, G, H;
    }
    [DllImport(U, CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string device, int which, ref Mode mode);
    [DllImport(U, CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(ref Mode mode, uint flags);

    public static string Sizes() {
        var all = new System.Collections.Generic.SortedSet<string>();
        var mode = new Mode();
        mode.Size = (ushort)Marshal.SizeOf(typeof(Mode));
        for (int i = 0; EnumDisplaySettingsW(null, i, ref mode); i++) all.Add(mode.Width + "x" + mode.Height);
        return string.Join(" ", all);
    }

    public static int Resize(int width, int height) {
        var mode = new Mode();
        mode.Size = (ushort)Marshal.SizeOf(typeof(Mode));
        EnumDisplaySettingsW(null, -1, ref mode);
        mode.Width = (uint)width;
        mode.Height = (uint)height;
        mode.Fields = 0x80000 | 0x100000;
        return ChangeDisplaySettingsW(ref mode, 0);
    }

    // What the Settings app does. Not in the documentation, but it has stayed
    // the same since Windows 10 came out.
    [StructLayout(LayoutKind.Sequential)] struct Header { public int Type, Size; public long Adapter; public uint Id; }
    [StructLayout(LayoutKind.Sequential, Pack = 4)] struct GetScale { public int Type, Size; public uint Low, High, Id; public int Min, Current, Max; }
    [StructLayout(LayoutKind.Sequential, Pack = 4)] struct SetScale { public int Type, Size; public uint Low, High, Id; public int Steps; }
    [DllImport(U)] static extern int GetDisplayConfigBufferSizes(uint flags, out uint paths, out uint modes);
    [DllImport(U)] static extern int QueryDisplayConfig(uint flags, ref uint paths, byte[] path, ref uint modes, byte[] mode, IntPtr topology);
    [DllImport(U)] static extern int DisplayConfigGetDeviceInfo(ref GetScale scale);
    [DllImport(U)] static extern int DisplayConfigSetDeviceInfo(ref SetScale scale);

    static readonly int[] Percents = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };

    public static string Rescale(int percent) {
        uint paths, modes;
        int e = GetDisplayConfigBufferSizes(2, out paths, out modes);
        if (e != 0) return "sizes: error " + e;
        byte[] path = new byte[paths * 72], mode = new byte[modes * 64];
        e = QueryDisplayConfig(2, ref paths, path, ref modes, mode, IntPtr.Zero);
        if (e != 0) return "query: error " + e;
        var now = new GetScale { Type = -3, Size = 32, Low = BitConverter.ToUInt32(path, 0), High = BitConverter.ToUInt32(path, 4), Id = BitConverter.ToUInt32(path, 8) };
        e = DisplayConfigGetDeviceInfo(ref now);
        if (e != 0) return "get: error " + e;
        // The steps count from the size Windows recommends, which is `-Min`
        // places along the list.
        int recommended = -now.Min, wanted = Array.IndexOf(Percents, percent) - recommended;
        if (wanted < now.Min || wanted > now.Max) return "this screen goes up to " + Percents[recommended + now.Max] + "%";
        var set = new SetScale { Type = -4, Size = 24, Low = now.Low, High = now.High, Id = now.Id, Steps = wanted };
        e = DisplayConfigSetDeviceInfo(ref set);
        return e != 0 ? "set: error " + e : "scaled to " + percent + "%";
    }
}
'@
"sizes it can have: $([Display]::Sizes())"
$result = [Display]::Resize($Width, $Height)
if ($result -ne 0) { throw "could not make the screen $Width by ${Height}: $result" }
Start-Sleep 2
$result = [Display]::Rescale($Percent)
$result
if ($result -notlike 'scaled*') { throw $result }
Start-Sleep 2
