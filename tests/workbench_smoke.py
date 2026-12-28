"""Playwright/Chrome, isolated test UID, no live DFACM traffic. Run from the repo root."""
import json
import subprocess
from pathlib import Path
from playwright.sync_api import sync_playwright

server = Path('server')
panel = (server / 'panel.html').read_text(encoding='utf8').replace(
    '/*REMINDERS_JS*/', (server / 'panel.js').read_text(encoding='utf8')
).replace('__CSRF__', 'a'*64).replace('__UID__', '9')
page_html = '''<!doctype html><html lang="zh"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<style>*{box-sizing:border-box}body{font:15px/1.6 "Microsoft YaHei";background:#f4f7fb}
main{max-width:960px;margin:auto;padding:10px 12px}</style><main>''' + panel + '</main></html>'

with subprocess.Popen(['node', 'server/tests/bridge.cjs'], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                      text=True, encoding='utf8') as bridge, sync_playwright() as p:
    def call(key, body):
        bridge.stdin.write(json.dumps(dict(key=key, body=body)) + '\n')
        bridge.stdin.flush()
        return json.loads(bridge.stdout.readline())

    def mock(route):
        if route.request.url.endswith('/reminders/web'):
            data = route.request.post_data_json
            assert data['csrf'] == 'a'*64
            result = call(9, data)
            route.fulfill(status=result['status'], json=result['body'])
        elif '/workbench' in route.request.url:
            route.fulfill(content_type='text/html; charset=utf-8', body=page_html)
        else:
            route.abort()

    browser = p.chromium.launch(channel='chrome', headless=True)
    page = browser.new_page(viewport={'width': 1060, 'height': 820})
    errors = []
    page.on('pageerror', lambda e: errors.append(str(e)))
    page.set_default_timeout(4000)
    page.route('**/*', mock)
    page.goto('https://local.test/workbench#reminders')
    page.wait_for_selector('[data-count]:has-text("0 项未完成")')
    page.fill('[name=title]', '复盘周赛 <b>内容</b>')
    page.fill('[name=at]', '2030-01-01T10:30')
    page.click('[type=submit]')
    page.wait_for_selector('.rm-text')
    assert not page.locator('.rm-text b').count()
    page.click('text=编辑')
    page.fill('[name=title]', '周赛复盘与训练记录')
    page.click('[type=submit]')
    page.wait_for_selector('.rm-text:has-text("周赛复盘")')
    page.check('input[type=checkbox]')
    page.wait_for_selector('.rm-done')
    page.click('[data-pair]')
    page.wait_for_selector('code:visible')
    # HydroOJ's clipboard.page.ts binds its own static copy handler to these attributes.
    assert not page.locator('#reminders [data-copy], #reminders [data-copylink]').count(), 'HydroOJ clipboard conflict'
    copy = page.get_by_role('button', name='复制', exact=True)
    browser_context = page.context
    browser_context.grant_permissions(['clipboard-read', 'clipboard-write'], origin='https://local.test')
    copy.click()
    page.wait_for_selector('[data-message]:has-text("已复制")')
    copied = page.evaluate('navigator.clipboard.readText()')
    assert copied == page.inner_text('code') and len(copied) == 24
    page.evaluate('''() => {
        navigator.clipboard.writeText = async () => { throw new DOMException("Denied", "NotAllowedError"); };
    }''')
    copy.click()
    page.wait_for_selector('[data-message]:has-text("手动复制")')
    assert page.evaluate('window.getSelection().toString()') == copied
    grant = call(copied, {'action': 'pair'})['body']
    assert grant['tasks'][0]['done'] and grant['tasks'][0]['remind_at']
    page.click('text=刷新设备')
    page.wait_for_selector('text=撤销授权')
    page.on('dialog', lambda d: d.accept())
    page.click('text=撤销授权')
    page.wait_for_selector('text=尚无已绑定设备')
    assert call(grant['token'], dict(uid=9, action='sync', revision=0))['status'] == 401
    page.reload()
    page.wait_for_selector('.rm-done')
    for width in (1060, 375, 320):
        page.set_viewport_size({'width': width, 'height': 820})
        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth')
        page.locator('#reminders').screenshot(path=f'target/workbench-{width}.png')
    page.click('text=删除')
    page.wait_for_selector('.rm-text', state='detached')
    assert not call(9, dict(action='sync', revision=-1))['body']['tasks']
    assert not errors, errors
    browser.close()
    print('Workbench add, edit, reminder, toggle, copy, manual fallback, pair, revoke, reload, delete and three widths passed')
