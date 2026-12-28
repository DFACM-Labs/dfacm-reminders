"""Real WebView2 product isolation tests using artificial data, in separate processes."""
import ctypes as c
from ctypes import wintypes as w
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
from workspace_preview import build_test, main_window
from github_preview import u, capture_widget, find

out = Path('target/product-preview')
out.mkdir(parents=True, exist_ok=True)
profiles = {'dfacm': 'DFACM.Reminders', 'reader': 'PRReader.Desktop', 'codex': 'Codex.Progress'}

def capture(hwnd, name):
    time.sleep(.25)
    rc = w.RECT()
    u.GetWindowRect(hwnd, c.byref(rc))
    img = capture_widget(hwnd, rc.right-rc.left, rc.bottom-rc.top)
    img.save(out / (name + '.png'))

def main():
    exe = build_test()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temp:
        jobs = []
        try:
            for product, identity in profiles.items():
                env = dict(os.environ, DFACM_WORKSPACE_TEST='1', DESKTOP_PRODUCT_TEST=product,
                           LOCALAPPDATA=str(Path(temp)/product))
                loaders = list(Path('target/debug/build').glob('webview2-com-sys*/**/out/x64/WebView2Loader.dll'))
                env['PATH'] = os.pathsep.join(str(p.parent.resolve()) for p in loaders) + os.pathsep + env['PATH']
                proc = subprocess.Popen([str(exe), 'workspace::tests::desktop_scenario', '--ignored', '--exact', '--nocapture'], env=env,
                                        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
                hwnd = main_window(proc.pid, identity+'.Main.1')
                jobs.append(dict(product=product, proc=proc, hwnd=hwnd, previous='', passed=False))
                deadline = time.monotonic()+50
                while time.monotonic()<deadline and not jobs[-1]['passed']:
                    for j in [jobs[-1]]:
                        if j['passed']: continue
                        assert j['proc'].poll() is None, j['product']+' exited'
                        title = c.create_unicode_buffer(240)
                        u.GetWindowTextW(j['hwnd'], title, len(title))
                        step = title.value
                        if step == j['previous'] or not step: continue
                        j['previous'] = step
                        print(j['product'], step, flush=True)
                        if step.startswith('FAIL'):
                            capture(j['hwnd'], j['product']+'-failure')
                            raise AssertionError(j['product']+' '+step)
                        if step == 'product-resize-510':
                            dpi=u.GetDpiForWindow(j['hwnd'])/96
                            u.SetWindowPos(j['hwnd'],0,0,0,round(510*dpi),round(708*dpi),0x16)
                        elif step.startswith('product-') and step != 'product-passed':
                            capture(j['hwnd'], j['product']+'-'+step.removeprefix('product-'))
                        if step == 'product-passed': j['passed']=True
                    time.sleep(.03)
            assert all(j['passed'] for j in jobs), [(j['product'],j['previous']) for j in jobs]
            # Independent preview processes coexist; none has created live data or local Codex DBs.
            for p in Path(temp).rglob('*'):
                assert p.name not in ('tasks.json','settings.json','github-local.json','state_5.sqlite'), p
            (out/'results.json').write_text(json.dumps({j['product']:'passed' for j in jobs},indent=2),encoding='utf8')
            print('All three products passed together; disabled features rejected; optional integrations revoked.',flush=True)
        finally:
            for j in jobs:
                j['proc'].terminate()
                j['proc'].wait(timeout=5)

if __name__=='__main__': main()
