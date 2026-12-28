using System;
using System.IO;
using System.Runtime.InteropServices;

internal static class FolderPicker
{
    [ComImport, Guid("DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEFF")]
    private class FileOpenDialog { }

    [ComImport, Guid("D57C7288-D4AD-4768-BE02-9D969532D960"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IFileOpenDialog
    {
        [PreserveSig] int Show(IntPtr parent);
        [PreserveSig] int SetFileTypes(uint count, IntPtr filters);
        [PreserveSig] int SetFileTypeIndex(uint index);
        [PreserveSig] int GetFileTypeIndex(out uint index);
        [PreserveSig] int Advise(IntPtr events, out uint cookie);
        [PreserveSig] int Unadvise(uint cookie);
        [PreserveSig] int SetOptions(uint options);
        [PreserveSig] int GetOptions(out uint options);
        [PreserveSig] int SetDefaultFolder(IShellItem item);
        [PreserveSig] int SetFolder(IShellItem item);
        [PreserveSig] int GetFolder(out IShellItem item);
        [PreserveSig] int GetCurrentSelection(out IShellItem item);
        [PreserveSig] int SetFileName([MarshalAs(UnmanagedType.LPWStr)] string name);
        [PreserveSig] int GetFileName(out IntPtr name);
        [PreserveSig] int SetTitle([MarshalAs(UnmanagedType.LPWStr)] string title);
        [PreserveSig] int SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string label);
        [PreserveSig] int SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string label);
        [PreserveSig] int GetResult(out IShellItem item);
    }

    [ComImport, Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IShellItem
    {
        [PreserveSig] int BindToHandler(IntPtr context, ref Guid handler, ref Guid iid, out IntPtr result);
        [PreserveSig] int GetParent(out IShellItem parent);
        [PreserveSig] int GetDisplayName(uint kind, out IntPtr name);
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = true)]
    private static extern int SHCreateItemFromParsingName(string path, IntPtr context, ref Guid iid,
        [MarshalAs(UnmanagedType.Interface)] out IShellItem item);

    internal static string Pick(IntPtr owner, string initial)
    {
        IFileOpenDialog dialog = (IFileOpenDialog)new FileOpenDialog();
        IShellItem initialItem = null;
        IShellItem result = null;
        try
        {
            uint options;
            Marshal.ThrowExceptionForHR(dialog.GetOptions(out options));
            Marshal.ThrowExceptionForHR(dialog.SetOptions(options | 0x20 | 0x40 | 0x800));
            dialog.SetTitle("Выберите папку для X-Cord");
            dialog.SetOkButtonLabel("Выбрать папку");
            string start = Directory.Exists(initial) ? initial : Path.GetDirectoryName(initial);
            if (!String.IsNullOrEmpty(start) && Directory.Exists(start))
            {
                Guid iid = typeof(IShellItem).GUID;
                if (SHCreateItemFromParsingName(start, IntPtr.Zero, ref iid, out initialItem) >= 0)
                    dialog.SetFolder(initialItem);
            }
            if (dialog.Show(owner) < 0) return null;
            Marshal.ThrowExceptionForHR(dialog.GetResult(out result));
            IntPtr name;
            Marshal.ThrowExceptionForHR(result.GetDisplayName(0x80058000, out name));
            try { return Marshal.PtrToStringUni(name); }
            finally { Marshal.FreeCoTaskMem(name); }
        }
        finally
        {
            if (result != null) Marshal.ReleaseComObject(result);
            if (initialItem != null) Marshal.ReleaseComObject(initialItem);
            Marshal.ReleaseComObject(dialog);
        }
    }
}
