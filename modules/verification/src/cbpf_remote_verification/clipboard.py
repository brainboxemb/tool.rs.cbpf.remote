"""Independent Windows clipboard verification for the hosted GUI fixture.

Only the isolated CI session uses this helper. The application uses eframe's
clipboard integration, not this implementation.
"""

from contextlib import contextmanager
import ctypes
from ctypes import wintypes
import os
import time

PASTE_TEXT = "# External clipboard: café 🧰\nfrom cbpf import Box"
COPY_TEXT = "# Copied from Remote: é 🧰\nmodel = Box(1, 2, 3)"
CF_UNICODETEXT = 13


class WindowsClipboard:
    def __init__(self):
        if os.name != "nt":
            raise RuntimeError("Windows clipboard check requires Windows")
        self.user = ctypes.WinDLL("user32", use_last_error=True)
        self.kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        self.user.CreateWindowExW.argtypes = [wintypes.DWORD, wintypes.LPCWSTR, wintypes.LPCWSTR,
            wintypes.DWORD, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
            wintypes.HWND, wintypes.HMENU, wintypes.HINSTANCE, wintypes.LPVOID]
        self.user.CreateWindowExW.restype = wintypes.HWND
        self.user.DestroyWindow.argtypes = [wintypes.HWND]
        self.user.OpenClipboard.argtypes = [wintypes.HWND]
        self.user.EmptyClipboard.restype = wintypes.BOOL
        self.user.SetClipboardData.argtypes = [wintypes.UINT, wintypes.HANDLE]
        self.user.SetClipboardData.restype = wintypes.HANDLE
        self.user.GetClipboardData.argtypes = [wintypes.UINT]
        self.user.GetClipboardData.restype = wintypes.HANDLE
        self.kernel.GlobalAlloc.argtypes = [wintypes.UINT, ctypes.c_size_t]
        self.kernel.GlobalAlloc.restype = wintypes.HGLOBAL
        self.kernel.GlobalLock.argtypes = [wintypes.HGLOBAL]
        self.kernel.GlobalLock.restype = ctypes.c_void_p
        self.kernel.GlobalUnlock.argtypes = [wintypes.HGLOBAL]
        self.kernel.GlobalFree.argtypes = [wintypes.HGLOBAL]
        self.kernel.GlobalFree.restype = wintypes.HGLOBAL

    @contextmanager
    def opened(self):
        # A non-null owner is required for EmptyClipboard followed by SetClipboardData.
        hwnd = self.user.CreateWindowExW(0, "STATIC", "CBPF verification", 0,
                                         0, 0, 0, 0, None, None, None, None)
        if not hwnd:
            raise ctypes.WinError(ctypes.get_last_error())
        try:
            deadline = time.monotonic() + 2
            while not self.user.OpenClipboard(hwnd):
                if time.monotonic() >= deadline:
                    raise ctypes.WinError(ctypes.get_last_error())
                time.sleep(.025)
            try:
                yield
            finally:
                self.user.CloseClipboard()
        finally:
            self.user.DestroyWindow(hwnd)

    def set_text(self, text):
        data = (text.replace("\n", "\r\n") + "\0").encode("utf-16-le")
        with self.opened():
            handle = self.kernel.GlobalAlloc(0x0002, len(data))
            if not handle:
                raise ctypes.WinError(ctypes.get_last_error())
            try:
                pointer = self.kernel.GlobalLock(handle)
                if not pointer:
                    raise ctypes.WinError(ctypes.get_last_error())
                try:
                    ctypes.memmove(pointer, data, len(data))
                finally:
                    self.kernel.GlobalUnlock(handle)
                if not self.user.EmptyClipboard() or not self.user.SetClipboardData(CF_UNICODETEXT, handle):
                    raise ctypes.WinError(ctypes.get_last_error())
                handle = None  # Ownership transferred to Windows.
            finally:
                if handle:
                    self.kernel.GlobalFree(handle)

    def get_text(self):
        with self.opened():
            handle = self.user.GetClipboardData(CF_UNICODETEXT)
            if not handle:
                raise ctypes.WinError(ctypes.get_last_error())
            pointer = self.kernel.GlobalLock(handle)
            if not pointer:
                raise ctypes.WinError(ctypes.get_last_error())
            try:
                return ctypes.wstring_at(pointer).replace("\r\n", "\n")
            finally:
                self.kernel.GlobalUnlock(handle)
