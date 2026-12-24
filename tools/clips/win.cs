// Win32 helpers for make-clips.ps1: a backdrop window, the z-order guard and
// the messages that drive a Brimling started by the script.
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

public static class Clip {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int l, t, r, b; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int x, y; }
    [StructLayout(LayoutKind.Sequential)] struct CDS { public IntPtr tag; public int cb; public IntPtr p; }

    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, ref CDS l);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] static extern IntPtr GetTopWindow(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint cmd);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
    [DllImport("dwmapi.dll", EntryPoint = "DwmGetWindowAttribute")] static extern int DwmRect(IntPtr h, int a, out RECT v, int n);

    class Backdrop : Form {
        protected override bool ShowWithoutActivation { get { return true; } }
        protected override CreateParams CreateParams {
            get {
                var p = base.CreateParams;
                p.ExStyle |= 0x08000000 | 0x00000080 | 0x00000008; // NOACTIVATE, TOOLWINDOW, TOPMOST
                return p;
            }
        }
        protected override void OnPaintBackground(PaintEventArgs e) {
            using (var b = new LinearGradientBrush(ClientRectangle, Color.FromArgb(91, 124, 250), Color.FromArgb(43, 196, 178), 25f))
                e.Graphics.FillRectangle(b, ClientRectangle);
        }
    }

    static Backdrop form;
    public static IntPtr Back;

    public static void ShowBackdrop(int x, int y, int w, int h) {
        var ready = new ManualResetEvent(false);
        var t = new Thread(() => {
            form = new Backdrop();
            form.FormBorderStyle = FormBorderStyle.None;
            form.StartPosition = FormStartPosition.Manual;
            form.ShowInTaskbar = false;
            form.AutoScaleMode = AutoScaleMode.None;
            form.Bounds = new Rectangle(x, y, w, h);
            form.Shown += (s, e) => { Back = form.Handle; ready.Set(); };
            Application.Run(form);
        });
        t.IsBackground = true;
        t.SetApartmentState(ApartmentState.STA);
        t.Start();
        if (!ready.WaitOne(5000)) throw new Exception("the backdrop window did not appear");
    }

    public static void CloseBackdrop() {
        if (form != null) form.Invoke((Action)(() => form.Close()));
        form = null;
        Back = IntPtr.Zero;
    }

    public static uint PidOf(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return p; }

    static string Describe(IntPtr h) {
        var s = new StringBuilder(128);
        GetClassName(h, s, 128);
        string name = "?";
        try { name = System.Diagnostics.Process.GetProcessById((int)PidOf(h)).ProcessName; } catch { }
        return name + " (window class " + s + ")";
    }

    // The first window above the backdrop that reaches into the capture area
    // and is not Brimling's; null when the area is clean. The island and the
    // settings window belong to 'pid'.
    public static string Intruder(int x, int y, int w, int h, uint pid) {
        for (var at = GetTopWindow(IntPtr.Zero); at != IntPtr.Zero; at = GetWindow(at, 2)) {
            if (at == Back) return null;
            if (!IsWindowVisible(at) || PidOf(at) == pid) continue;
            int cloaked;
            if (DwmGetWindowAttribute(at, 14, out cloaked, 4) == 0 && cloaked != 0) continue;
            RECT r;
            if (!GetWindowRect(at, out r)) continue;
            if (r.r <= x || r.l >= x + w || r.b <= y || r.t >= y + h || r.r <= r.l || r.b <= r.t) continue;
            return Describe(at);
        }
        return "the backdrop is not in the window list";
    }

    public static RECT FrameBounds(IntPtr h) {
        RECT r;
        if (DwmRect(h, 9, out r, 16) != 0) GetWindowRect(h, out r);
        return r;
    }

    public static void Sim(IntPtr helper, string json) {
        var bytes = Encoding.UTF8.GetBytes(json);
        var p = Marshal.AllocHGlobal(bytes.Length);
        Marshal.Copy(bytes, 0, p, bytes.Length);
        var c = new CDS { tag = (IntPtr)0x53544142, cb = bytes.Length, p = p };
        SendMessage(helper, 0x4A, IntPtr.Zero, ref c);
        Marshal.FreeHGlobal(p);
    }

    public static void Save(int x, int y, int w, int h, string file) {
        using (var b = new Bitmap(w, h, PixelFormat.Format24bppRgb)) {
            using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x, y, 0, 0, new Size(w, h));
            b.Save(file, ImageFormat.Png);
        }
    }

    // A plain made-up picture for the shelf.
    public static void Picture(string file) {
        using (var b = new Bitmap(320, 240)) {
            using (var g = Graphics.FromImage(b)) {
                g.Clear(Color.FromArgb(120, 180, 240));
                g.FillPolygon(Brushes.SlateGray, new[] { new Point(20, 240), new Point(140, 70), new Point(260, 240) });
                g.FillPolygon(Brushes.DarkSlateGray, new[] { new Point(130, 240), new Point(230, 120), new Point(320, 240) });
                g.FillEllipse(Brushes.Gold, 245, 30, 44, 44);
            }
            b.Save(file, ImageFormat.Png);
        }
    }
}
