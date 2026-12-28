"""Windows smoke test. Operates only the separate --preview process with demo data.
Run from the Rust project directory with a packaged release and Pillow.
"""
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import subprocess
import time

from PIL import Image, ImageChops

u = c.WinDLL("user32", use_last_error=True)
u.SetProcessDpiAwarenessContext(c.c_void_p(-4))
callback = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
out = Path("target/github-demo")
out.mkdir(parents=True, exist_ok=True)


def capture_widget(hwnd, width, height):
    """Capture this window only. Overlapping desktop windows must not enter test images."""
    g = c.WinDLL('gdi32', use_last_error=True)
    def api(lib, name, result, *args):
        fn = getattr(lib, name)
        fn.restype, fn.argtypes = result, args
        return fn
    handle = w.HANDLE
    source = api(u, 'GetDC', handle, w.HWND)(hwnd)
    dc = api(g, 'CreateCompatibleDC', handle, handle)(source)
    bitmap = api(g, 'CreateCompatibleBitmap', handle, handle, w.INT, w.INT)(source, width, height)
    select = api(g, 'SelectObject', handle, handle, handle)
    old = select(dc, bitmap)
    try:
        ok = api(u, 'PrintWindow', w.BOOL, w.HWND, handle, w.UINT)(hwnd, dc, 2)
        select(dc, old)
        raw = c.create_string_buffer(4 * width * height)
        size = api(g, 'GetBitmapBits', w.INT, handle, w.INT, c.c_void_p)(bitmap, len(raw), raw)
        if not ok or size != len(raw):
            raise RuntimeError('Failed to capture the widget')
        return Image.frombytes('RGB', (width, height), raw.raw, 'raw', 'BGRX')
    finally:
        api(g, 'DeleteObject', w.BOOL, handle)(bitmap)
        api(g, 'DeleteDC', w.BOOL, handle)(dc)
        api(u, 'ReleaseDC', w.INT, w.HWND, handle)(hwnd, source)


def find(pid):
    found = []
    @callback
    def visit(handle, unused):
        owner = w.DWORD()
        u.GetWindowThreadProcessId(handle, c.byref(owner))
        name = c.create_unicode_buffer(96)
        u.GetClassNameW(handle, name, 96)
        if owner.value == pid and name.value == "DFACM.Reminders.Widget.1" and u.IsWindowVisible(handle):
            found.append(handle)
        return True
    for _ in range(65):
        u.EnumWindows(visit, 0)
        if found:
            return found[0]
        time.sleep(.1)
    raise RuntimeError("No preview window. Close any other preview first.")


def run(compact):
    process = subprocess.Popen([str(Path('target/release/DFACM-Reminders-x64.exe').resolve()),
                                '--preview', *(['--compact'] if compact else ['--dark'])])
    h = None
    try:
        h = find(process.pid)
        time.sleep(.3)
        rc = w.RECT()
        u.GetWindowRect(h, c.byref(rc))
        scale = u.GetDpiForWindow(h) / 96
        assert abs(rc.right-rc.left-326*scale) < 2
        tag = 'small' if compact else 'large'
        y = 148 if compact else 289
        def click(a, b):
            pos = round(a*scale) | (round(b*scale) << 16)
            u.SendMessageW(h, 0x201, 1, pos)
            u.SendMessageW(h, 0x202, 0, pos)
        def grab(label):
            time.sleep(.26)
            # Crop to the test window's interior, excluding all other desktop content.
            k = round(15*scale)
            width, height = rc.right - rc.left, rc.bottom - rc.top
            im = capture_widget(h, width, height).crop((k, k, width - k, height - k))
            im.save(out / f'{tag}-{label}.png')
            return im
        def compare(a, b, same=False):
            diff=ImageChops.difference(a,b).convert('L').histogram()
            amount=sum(diff[35:])
            assert (amount<85) if same else (amount>=85), (tag,amount,same)
        home=grab('home')
        click(203,30); active=grab('active');compare(home,active)
        click(80,68); detail=grab('detail');compare(active,detail)
        nav = 29 if compact else 38
        click(284,nav); second=grab('second-pr'); compare(detail,second)
        click(223,nav); compare(detail,grab('previous-pr'),True)
        click(160,y); scheduled=grab('scheduled');compare(detail,scheduled)
        click(284,nav); compare(second,grab('unaffected-pr'),True)
        click(223,nav); compare(scheduled,grab('alarm-still-set'),True)
        click(160,y); compare(detail,grab('cancelled'),True)
        click(49,y); compare(active,grab('back'),True)
        click(80,111); review=grab('review');compare(detail,review)
        click(49,y); compare(active,grab('back-from-review'),True)
        if not compact:
            click(79,156); upstream=grab('upstream');compare(active,upstream)
            click(160,y);compare(upstream,grab('no-alarm'),True)
            click(49,y);compare(active,grab('back-from-upstream'),True)
        click(158,y); compare(active,grab('archive'))
        click(158,y);compare(active,grab('active-again'),True)
        click(50,y);compare(home,grab('return'),True)
        print(tag, 'ok', 'scale',scale)
    finally:
        if h:
            u.PostMessageW(h, 0x10, 0, 0)
        process.wait(timeout=5)


if __name__ == '__main__':
    run(True)
    run(False)
