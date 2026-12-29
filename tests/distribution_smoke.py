"""Extract each shipping ZIP alone and launch the actual packaged Windows programs."""
import ctypes as c
from ctypes import wintypes as w
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import tomllib
import zipfile
from workspace_preview import main_window
from github_preview import u, capture_widget

version = tomllib.loads(Path('Cargo.toml').read_text(encoding='utf8'))['package']['version']
root = Path('target/desktop-distributions') / ('v'+version)
out = Path('target/distribution-smoke')
out.mkdir(parents=True, exist_ok=True)
products = [
    ('DFACM-Reminders', 'DFACM.Reminders', 'DFACM-Reminders-x64.exe'),
    ('Patchlyra', 'PRReader.Desktop', 'Patchlyra-x64.exe'),
    ('Codex-Progress', 'Codex.Progress', 'Codex-Progress-x64.exe'),
]

def screenshot(hwnd, name):
    deadline=time.monotonic()+5
    while True:
        time.sleep(.2)
        r=w.RECT(); u.GetWindowRect(hwnd,c.byref(r))
        img=capture_widget(hwnd,r.right-r.left,r.bottom-r.top)
        if len(img.resize((80,60)).getcolors(4800))>100: break
        assert time.monotonic()<deadline, name+' blank'
    img.save(out/(name+'.png'))

def main():
    results={}
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temporary:
        base=Path(temporary)
        jobs=[]
        try:
            for name,identity,exe in products:
                archive=root/(name+'-v'+version+'-win-x64.zip')
                with zipfile.ZipFile(archive) as z:
                    names=z.namelist()
                    assert [n for n in names if n.endswith('.exe')]==[exe], names
                    assert not any(n.endswith(('.json','.sqlite','.db','.env')) for n in names), names
                    assert ('patchlyra.pyz' in names)==(name=='Patchlyra'), names
                    assert ('pr-reader.pyz' in names)==(name=='Patchlyra'), names
                    folder=base/name
                    z.extractall(folder)
                env=dict(os.environ,PATH=os.path.join(os.environ['SystemRoot'],'System32'),LOCALAPPDATA=str(base/'local'),CODEX_HOME=str(base/'missing-codex'))
                proc=subprocess.Popen([str(folder/exe),'--preview','--main'],env=env)
                jobs.append(proc)
                hwnd=main_window(proc.pid,identity+'.Main.1')
                time.sleep(.8)
                screenshot(hwnd,name)
                assert subprocess.run([str(folder/exe),'--preview','--main'],env=env,timeout=5).returncode==0
                if name!='DFACM-Reminders':
                    u.SendMessageW(hwnd,0x10,0,0)
                    tile=main_window(proc.pid,identity+'.Widget.1')
                    scale=u.GetDpiForWindow(tile)/96
                    position=round(50*scale)|(round(289*scale)<<16)
                    u.SendMessageW(tile,0x201,1,position); u.SendMessageW(tile,0x202,0,position)
                    main_window(proc.pid,identity+'.Main.1')
                results[name]={'sha256':hashlib.sha256(archive.read_bytes()).hexdigest(),'independent_launch':True,'single_instance':True,'files':names}
                print(name+' extracted, launched and reactivated independently',flush=True)
            assert all(p.poll() is None for p in jobs)
            assert not any((base/'local').rglob('tasks.json'))
            assert not any((base/'local').rglob('github-local.json'))
            assert not (base/'missing-codex').exists()
            (out/'results.json').write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding='utf8')
            print('All shipping packages work alone without Python/GitHub CLI on PATH in preview mode.',flush=True)
        finally:
            for proc in jobs:
                if proc.poll() is None: proc.terminate()
                proc.wait(timeout=5)

if __name__=='__main__': main()
