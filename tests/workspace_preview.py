"""Windows integration test. Uses only the sample widget and its private WebView2.

Run from the project directory with Python 3, Pillow, and Cargo on PATH.
Does not move the cursor or send keystrokes to the desktop.
"""
import ctypes as c
from ctypes import wintypes as w
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

from github_preview import u, callback, find, capture_widget

out = Path('target/workspace-preview')
out.mkdir(parents=True, exist_ok=True)


def main_window(pid, class_name='DFACM.Reminders.Main.1'):
    found = []

    @callback
    def visit(h, _):
        owner = w.DWORD()
        u.GetWindowThreadProcessId(h, c.byref(owner))
        if owner.value == pid and u.IsWindowVisible(h):
            name = c.create_unicode_buffer(80)
            u.GetClassNameW(h, name, 80)
            if name.value == class_name:
                found.append(h)
        return True

    for _ in range(60):
        u.EnumWindows(visit, 0)
        if found:
            assert len(found) == 1
            return found[0]
        time.sleep(.1)
    raise RuntimeError('Workspace window missing')


def snap(hwnd, tag):
    if u.IsIconic(hwnd):
        u.ShowWindow(hwnd, 4)
        u.ShowWindow(hwnd, 9)
        time.sleep(.32)
    # A reopened WebView can report its DOM state before the first frame is painted.
    deadline = time.monotonic() + 2.5
    while True:
        rc = w.RECT()
        u.GetWindowRect(hwnd, c.byref(rc))
        image = capture_widget(hwnd, rc.right-rc.left, rc.bottom-rc.top)
        assert image.width > 360 and image.height > 400, (tag, image.size)
        if len(image.resize((80, 60)).getcolors(4800)) > 80:
            break
        if time.monotonic() >= deadline:
            raise AssertionError(f'Blank window at {tag}')
        time.sleep(.1)
    image.save(out / f'{tag}.png', compress_level=1)


def build_test():
    raw = subprocess.check_output(['cargo', 'test', '--locked', '--no-run', '--message-format=json'], encoding='utf8')
    for msg in map(json.loads, raw.splitlines()):
        if msg.get('executable') and msg['target']['name'] == 'desktop_core':
            return Path(msg['executable'])
    raise RuntimeError('Test executable missing')


def run_scenario(proc, tile):
    hwnd = main_window(proc.pid)
    old = ''
    scale = u.GetDpiForWindow(hwnd) / 96
    steps = {'tasks', 'editor', 'calendar', 'github', 'codex-dark', 'dark',
             'tasks-900', 'github-900', 'tasks-510', 'github-510'}
    end = time.monotonic() + 60
    while time.monotonic() < end:
        assert proc.poll() is None, proc.returncode
        buf = c.create_unicode_buffer(240)
        u.GetWindowTextW(hwnd, buf, len(buf))
        step = buf.value
        if not step or step == old:
            time.sleep(.05)
            continue
        old = step
        print(step, flush=True)
        if step.startswith('FAIL'):
            snap(hwnd, 'failed')
            raise AssertionError(step)
        if step in steps:
            time.sleep(.32)
            snap(hwnd, step)
            steps.remove(step)
        if step.startswith('resize-'):
            width = int(step.split('-')[1])
            u.SetWindowPos(hwnd, 0, 0, 0, round(width*scale), round(708*scale), 0x16)
        if step == 'click-tile':
            click_tile(tile, 60, 70)
        if step == 'passed':
            assert not steps, steps
            u.SendMessageW(hwnd, 0x10, 0, 0)
            assert u.IsWindow(tile) and not u.IsWindow(hwnd)
            click_tile(tile, 135, 35)
            hwnd = main_window(proc.pid)
        if step == 'reopened':
            assert not steps
            snap(hwnd, 'reopened')
            exe = Path('target/release/DFACM-Reminders-x64.exe')
            if exe.exists():
                assert subprocess.run([exe,'--preview','--main'],timeout=5).returncode==0
                assert main_window(proc.pid)==hwnd
            print('workspace, shared state, responsive pages, close and reopen passed')
            return
    snap(hwnd, 'failed')
    raise RuntimeError(f'Scenario timed out at {old}')


def click_tile(tile, x, y):
    scale = u.GetDpiForWindow(tile) / 96
    pos = round(x*scale) | (round(y*scale)<<16)
    u.SendMessageW(tile, 0x201, 1, pos)
    u.SendMessageW(tile, 0x202, 0, pos)


if __name__ == '__main__':
    exe = build_test()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        loaders = Path('target/debug/build').glob('webview2-com-sys*/**/out/x64/WebView2Loader.dll')
        search = [str(f.parent.resolve()) for f in loaders]
        env = {**os.environ, 'DFACM_WORKSPACE_TEST':'1', 'WEBVIEW2_USER_DATA_FOLDER':tmp,
               'CODEX_HOME':tmp, 'PATH':os.pathsep.join([*search,os.environ['PATH']])}
        proc = subprocess.Popen([exe, 'workspace::tests::desktop_scenario', '--ignored', '--exact'], env=env)
        tile = None
        try:
            tile = find(proc.pid)
            run_scenario(proc, tile)
        finally:
            if tile: u.PostMessageW(tile, 0x10, 0, 0)
            try: proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=3)
            time.sleep(.8)
        assert proc.returncode == 0
