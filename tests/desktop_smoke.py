import ctypes as c
from ctypes import wintypes as t
import json, os, pathlib, subprocess, tempfile, time, sys
from PIL import ImageGrab

u=c.WinDLL('user32',use_last_error=True)
def api(n,restype,*args):
    f=getattr(u,n); f.restype=restype; f.argtypes=args; return f
H=t.HWND; I=t.INT; U=t.UINT; N=c.c_size_t; L=c.c_ssize_t
find=api('FindWindowW',H,t.LPCWSTR,t.LPCWSTR)
win=api('GetWindow',H,H,U)
visible=api('IsWindowVisible',t.BOOL,H)
getrect=api('GetWindowRect',t.BOOL,H,c.POINTER(t.RECT))
post=api('PostMessageW',t.BOOL,H,U,N,L)
send=api('SendMessageW',L,H,U,N,L)
hit=api('WindowFromPoint',H,t.POINT)
fg=api('GetForegroundWindow',H)
setfg=api('SetForegroundWindow',t.BOOL,H)
cap=api('SetCursorPos',t.BOOL,I,I)
getcursor=api('GetCursorPos',t.BOOL,c.POINTER(t.POINT))
mouse=api('mouse_event',None,t.DWORD,t.DWORD,t.DWORD,t.DWORD,N)
key=api('keybd_event',None,t.BYTE,t.BYTE,t.DWORD,N)
show=api('ShowWindow',t.BOOL,H,I)
scale=api('GetDpiForWindow',U,H)
desktop=api('GetShellWindow',H)
style=api('GetWindowLongPtrW',L,H,I)
api('SetProcessDpiAwarenessContext',t.BOOL,L)(-4)

def wait(f,seconds=5):
    expires=time.monotonic()+seconds
    while time.monotonic()<expires:
        x=f()
        if x:return x
        time.sleep(.04)
    raise AssertionError(str(f))

def rect(hwnd):
    r=t.RECT();assert getrect(hwnd,c.byref(r));return (r.left,r.top,r.right,r.bottom)

def above(widget,desk):
    h=desk;seen=set()
    while h and h not in seen:
        seen.add(h)
        h=win(h,3)
        if h==widget: return True
        if not h:return False
    return False

def owned_edit(widget):
    h=None
    while True:
        h=api('FindWindowExW',H,H,H,t.LPCWSTR,t.LPCWSTR)(None,h,'Edit',None)
        if not h or win(h,4)==widget:return h

def enter(h):
    post(h,0x0100,13,0)

def widget_click(h,x,y):
    s=scale(h)/96
    xy=round(x*s)|(round(y*s)<<16)
    post(h,0x0201,1,xy);post(h,0x0202,0,xy)

def chord():
    key(0x5b,0,0,0);key(0x44,0,0,0);key(0x44,0,2,0);key(0x5b,0,2,0)

def pid(h):
    pid=t.DWORD()
    api('GetWindowThreadProcessId',t.DWORD,H,c.POINTER(t.DWORD))(h,c.byref(pid))
    return pid.value

def move_to(h,x,y):
    left,top,_,_=rect(h);ratio=scale(h)/96
    pt=t.POINT(left+round(x*ratio),top+round(y*ratio))
    assert hit(pt)==h,'The widget is covered'
    cap(pt.x,pt.y);time.sleep(.05)
    return pt

def tap(h,x,y):
    pt=move_to(h,x,y)
    assert hit(pt)==h
    mouse(2,0,0,0,0);mouse(4,0,0,0,0)

def hover_tip(h,x,y,text):
    move_to(h,x,y)
    def own_tip():
        tip=None
        while True:
            tip=api('FindWindowExW',H,H,H,t.LPCWSTR,t.LPCWSTR)(None,tip,'tooltips_class32',None)
            if not tip:return False
            if pid(tip)==pid(h) and visible(tip):
                b=c.create_unicode_buffer(512);send(tip,0x000d,512,c.addressof(b))
                if text in b.value:return True
    wait(own_tip,3)

def item(h,x,y,cmd):
    pt=move_to(h,x,y)
    assert hit(pt)==h
    mouse(8,0,0,0,0);mouse(16,0,0,0,0)
    def popup():
        m=find('#32768',None)
        return m if m and pid(m)==pid(h) else None
    m=wait(popup);time.sleep(.14)
    menu=send(m,0x01E1,0,0) # MN_GETHMENU
    count=api('GetMenuItemCount',I,H)(menu)
    mid=api('GetMenuItemID',U,H,I)
    i=next(i for i in range(count) if mid(menu,i)==cmd)
    if cmd==115:
        label=c.create_unicode_buffer(80)
        api('GetMenuStringW',I,H,U,t.LPWSTR,I,U)(menu,cmd,label,80,0)
        assert label.value=='实时毛玻璃',label.value
    box=t.RECT();assert api('GetMenuItemRect',t.BOOL,H,H,U,c.POINTER(t.RECT))(None,menu,i,c.byref(box))
    pt=t.POINT((box.left+box.right)//2,(box.top+box.bottom)//2)
    cap(pt.x,pt.y);time.sleep(.08)
    assert hit(pt)==m
    mouse(2,0,0,0,0);mouse(4,0,0,0,0);time.sleep(.18)

def editor(h,text,cancel=False):
    ed=wait(lambda:owned_edit(h));wait(lambda:fg()==ed)
    b=c.create_unicode_buffer(text);send(ed,0x000c,0,c.addressof(b));time.sleep(.1)
    if cancel: post(ed,0x0100,27,0)
    else: enter(ed)
    wait(lambda:not owned_edit(h))

def ready(p):
    def ours():
        h=find('DFACM.Reminders.Widget.1',None)
        if h and pid(h)==p.pid and visible(h) and rect(h)[2]-rect(h)[0]>250:return h
        assert p.poll() is None, 'Widget exited early'
    return wait(ours,10)

def grab(h,file):
    time.sleep(.4)
    r=rect(h);pt=t.POINT((r[0]+r[2])//2,(r[1]+r[3])//2)
    assert hit(pt)==h
    ImageGrab.grab(bbox=r,all_screens=True,include_layered_windows=True).save(scratch/file)

exe=pathlib.Path(sys.argv[1]).resolve(); scratch=pathlib.Path(sys.argv[2]).resolve();scratch.mkdir(parents=True,exist_ok=True)
assert not find('DFACM.Reminders.Widget.1',None), 'Close existing test widget first'
result={}
with tempfile.TemporaryDirectory(prefix='dfacm-smoke-',dir=scratch) as td:
    td=pathlib.Path(td); p=None; h=None
    data=td/'store.json'; data.write_text(json.dumps({'version':1,'tasks':[{'title':s,'done':False} for s in ('整理这周的训练题单','更新 DFACM 赛事日历','复盘周赛的两道题')]+[{'title':'同步集训队安排','done':True}], 'theme':'light','compact':False},ensure_ascii=False),encoding='utf-8')
    env={**os.environ,'DFACM_REMINDERS_DATA':str(data)}
    read=lambda:json.loads(data.read_text(encoding='utf-8'))
    old=t.POINT();getcursor(c.byref(old));switched=False
    try:
        # A plain non-topmost window is opened BEFORE the widget to catch an incorrect
        # launch above existing applications, even when testing on an empty desktop.
        screen_w=api('GetSystemMetrics',I,I)(0)
        create=api('CreateWindowExW',H,U,t.LPCWSTR,t.LPCWSTR,U,I,I,I,I,H,H,H,H)
        cover=create(0,'STATIC','',0x80000100,screen_w-800,0,800,740,None,None,None,None)
        assert cover
        try:
            show(cover,4)
            p=subprocess.Popen([str(exe)],env=env)
            h=ready(p);time.sleep(.55);r=rect(h)
            assert above(cover,h) and above(h,desktop()),'Widget obscures an existing app at launch'
            assert hit(t.POINT(r[0]+70,r[1]+50))==cover
            result['below_app_at_launch']=True
        finally:
            api('DestroyWindow',t.BOOL,H)(cover)
        result['style']={'toolwindow':bool(style(h,-20)&0x80),'layered':bool(style(h,-20)&0x80000),'topmost':bool(style(h,-20)&8)}
        assert result['style']=={'toolwindow':True,'layered':True,'topmost':False}
        chord();switched=True;time.sleep(.9)
        result['win_d']={'visible':bool(visible(h)),'above_desktop':above(h,desktop()),'hit':hit(t.POINT(r[0]+(r[2]-r[0])//2,r[1]+(r[3]-r[1])//2))==h}
        print('Win+D',result['win_d'],flush=True)
        assert all(result['win_d'].values())
        grab(h,'large.png')
        tap(h,80,289);ed=wait(lambda:owned_edit(h));wait(lambda:fg()==ed)
        s='补完树状数组题解'
        b=c.create_unicode_buffer(s);send(ed,0x000c,0,c.addressof(b));time.sleep(.15)
        grab(h,'editing.png')
        enter(ed);wait(lambda:any(t['title']==s for t in read()['tasks']))
        result['unicode_submit']=True
        tap(h,35,72);wait(lambda:any(t['title']=='整理这周的训练题单' and t['done'] for t in read()['tasks']))
        time.sleep(.42);result['toggle']=True
        tap(h,35,215);wait(lambda:sum(t['done'] for t in read()['tasks'])==1);time.sleep(.45)
        result['uncheck']=True
        item(h,83,72,108);editor(h,'整理蓝桥杯训练题')
        wait(lambda:read()['tasks'][0]['title']=='整理蓝桥杯训练题');result['edit']=True
        tap(h,80,289);editor(h,'应当取消',True);assert len(read()['tasks'])==5
        result['escape']=True
        item(h,90,34,109);wait(lambda:read()['compact']);result['compact']=True
        cap(old.x,old.y);grab(h,'compact-light.png')
        item(h,90,25,115);wait(lambda:not read()['glass']);time.sleep(.25)
        cap(old.x,old.y);grab(h,'fallback.png');item(h,90,25,115);wait(lambda:read()['glass'])
        result['material_switch']=True
        item(h,80,59,112);wait(lambda:'remind_at' in read()['tasks'][0]);rem=read()['tasks'][0]['remind_at']
        assert 595<=rem-time.time()<=602;result['ten_minutes']=True
        item(h,80,59,111);ed=wait(lambda:owned_edit(h));wait(lambda:fg()==ed)
        b=c.create_unicode_buffer('2027-02-30 44:99');send(ed,0x000c,0,c.addressof(b));enter(ed);time.sleep(.18)
        assert owned_edit(h)==ed and read()['tasks'][0]['remind_at']==rem
        result['invalid_time_rejected']=True
        future=int(time.time())//60*60+3600
        editor(h,time.strftime('%H:%M',time.localtime(future)))
        wait(lambda:read()['tasks'][0]['remind_at']==future);result['local_time']=True
        item(h,80,89,111);tomorrow=future+86400
        editor(h,time.strftime('%Y-%m-%d %H:%M',time.localtime(tomorrow)))
        wait(lambda:read()['tasks'][1]['remind_at']==tomorrow);result['local_date_time']=True
        cap(old.x,old.y);grab(h,'scheduled.png')
        hover_tip(h,140,59,'提醒时间');result['reminder_hint']=True
        item(h,100,28,102);wait(lambda:read()['theme']=='dark');result['dark']=True
        cap(old.x,old.y);grab(h,'compact-dark.png')
        original=rect(h);pt=move_to(h,150,29)
        mouse(2,0,0,0,0);time.sleep(.06);cap(pt.x-117,pt.y+74);time.sleep(.1);mouse(4,0,0,0,0)
        wait(lambda:read().get('position')==list(rect(h)[:2]) and rect(h)[:2]!=original[:2]);saved=rect(h)
        result['drag']=list(saved[:2]);cap(old.x,old.y)
        cover=create(0,'STATIC','',0x80000100,screen_w-800,0,800,740,None,None,None,None)
        try:
            show(cover,4);time.sleep(.5)
            assert above(cover,h) and hit(t.POINT(saved[0]+70,saved[1]+50))==cover
            result['below_app_after_interaction']=True
        finally:
            api('DestroyWindow',t.BOOL,H)(cover)
        post(h,0x0010,0,0);assert p.wait(timeout=4)==0
        p=subprocess.Popen([str(exe)],env=env);h=ready(p);time.sleep(.5)
        assert any(t['title']==s for t in read()['tasks']) and len(read()['tasks'])==5
        assert rect(h)==saved and read()['compact'] and read()['theme']=='dark'
        assert read()['tasks'][0]['remind_at']==future and read()['glass']
        result['restart']=True
        item(h,80,89,113);wait(lambda:'remind_at' not in read()['tasks'][1]);result['cancel_alarm']=True
        post(h,0x020a,(-120 & 0xffff)<<16,0)
        time.sleep(.12)
        item(h,65,59,108);ed=wait(lambda:owned_edit(h));b=c.create_unicode_buffer(128)
        send(ed,0x000d,128,c.addressof(b));assert b.value==read()['tasks'][1]['title']
        post(ed,0x0100,27,0);wait(lambda:not owned_edit(h));result['scroll']=True
        post(h,0x020a,120<<16,0);time.sleep(.08)
        item(h,90,28,110);wait(lambda:not read()['compact'])
        assert rect(h)[3]-rect(h)[1]==r[3]-r[1];result['large']=True
        cap(old.x,old.y);grab(h,'large-dark.png')
        item(h,83,72,107);wait(lambda:len(read()['tasks'])==4);result['delete']=True
        item(h,100,35,116);wait(lambda:len(read()['tasks'])==5);assert read()['tasks'][0]['remind_at']==future
        item(h,100,35,104);wait(lambda:len(read()['tasks'])==4);result['clear_completed']=True
        item(h,100,35,116);wait(lambda:len(read()['tasks'])==5);assert read()['tasks'][-1]['done'];result['undo']=True
        if '--live' in sys.argv:
            tap(h,260,289);time.sleep(.2)
            def import_first():
                if any(t.get('event_key') for t in read()['tasks']):return True
                widget_click(h,287,74);time.sleep(.25)
            wait(import_first,25)
            cap(old.x,old.y);grab(h,'calendar.png')
            hover_tip(h,140,74,'开赛' if next(t for t in read()['tasks'] if t.get('event_key'))['event_key'].startswith('start:') else '报名截止');result['event_hint']=True
            event=next(t for t in read()['tasks'] if t.get('event_key'))
            lead=3600 if event['event_key'].startswith('reg:') else 900
            assert event['event_at']-event['remind_at'] in (0,lead) and event['remind_at']>time.time()
            tap(h,287,74);time.sleep(.16);assert len(read()['tasks'])==6
            result['calendar_live']=True;result['calendar_deduplicated']=True
            post(h,0x020a,(-120 & 0xffff)<<16,0);time.sleep(.2);tap(h,287,74)
            wait(lambda:len(read()['tasks'])==7);result['calendar_scroll']=True
            tap(h,60,289);cap(old.x,old.y);grab(h,'imported.png');item(h,80,34,109);wait(lambda:read()['compact'])
            tap(h,260,150);cap(old.x,old.y);grab(h,'calendar-small.png');tap(h,80,150);time.sleep(.18)
            assert len(read()['tasks'])==7;result['calendar_navigation']=True
        item(h,100,35,105);assert p.wait(timeout=3)==0;result['menu_exit']=True
        data=td/'first'/ 'new.json';env['DFACM_REMINDERS_DATA']=str(data)
        p=subprocess.Popen([str(exe)],env=env);h=ready(p);time.sleep(.4)
        assert not data.exists() and rect(h)[3]-rect(h)[1]==round(186*scale(h)/96)
        cap(old.x,old.y);grab(h,'empty.png')
        tap(h,85,150);editor(h,'第一条待办');wait(lambda:data.exists())
        assert read()['tasks']==[{'title':'第一条待办','done':False}]
        result['first_launch']=True
        other=subprocess.Popen([str(exe)],env=env);assert other.wait(timeout=3)==0 and p.poll() is None
        result['single_instance']=True
        post(h,0x0010,0,0);assert p.wait(timeout=3)==0
        if '--notify' in sys.argv:
            due=int(time.time())-10
            data.write_text(json.dumps({'version':1,'theme':'light','tasks':[
                {'title':'DFACM 本地提醒测试','remind_at':due},
                {'title':'已完成的测试','remind_at':due,'done':True},
                {'title':'已发送的测试','remind_at':due,'notified':True}]},ensure_ascii=False),encoding='utf-8')
            p=subprocess.Popen([str(exe)],env=env);h=ready(p);wait(lambda:read()['tasks'][0].get('notified'),7)
            assert not read()['tasks'][-1].get('notified')
            modified=data.stat().st_mtime_ns;cap(old.x,old.y);grab(h,'overdue.png')
            result['shell_accepted_overdue']=True;result['completed_no_alarm']=True
            post(h,0x0010,0,0);assert p.wait(timeout=3)==0
            p=subprocess.Popen([str(exe)],env=env);h=ready(p);time.sleep(1.4)
            assert data.stat().st_mtime_ns==modified;result['no_duplicate_on_restart']=True
            post(h,0x0010,0,0);assert p.wait(timeout=3)==0
    finally:
        cap(old.x,old.y)
        if h and p and p.poll() is None and pid(h)==p.pid:
            post(h,0x001f,0,0);post(h,0x0010,0,0)
            try:p.wait(timeout=3)
            except subprocess.TimeoutExpired:p.terminate();p.wait()
        if switched:chord();time.sleep(.5)
        (scratch/'smoke.json').write_text(json.dumps(result,indent=2),encoding='utf-8')
print(json.dumps(result,indent=2))
