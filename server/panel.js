(() => {
    const root = document.getElementById('reminders');
    const find = selector => root.querySelector(selector);
    const form = find('form'), title = form.elements.title, at = form.elements.at;
    const status = find('[role=status]'), message = find('[data-message]');
    const code = find('code'), copy = find('[data-rm-copy-code]');
    let revision = -1, tasks = [], editing = null, originalTime = '', busy = false, expires;
    const date = ms => new Date(ms).toLocaleString('zh-CN', { hour12: false });
    function element(tag, text) {
        const el = document.createElement(tag);
        el.textContent = text;
        return el;
    }
    function button(text, click) {
        const el = element('button', text);
        el.type = 'button';
        el.onclick = click;
        return el;
    }
    async function request(action, data = {}) {
        const response = await fetch('/reminders/web', {
            method: 'POST', credentials: 'same-origin', cache: 'no-store', redirect: 'error',
            headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
            body: JSON.stringify({ csrf: root.dataset.csrf, action, ...data }),
        });
        if (response.status === 403) throw Error('登录已过期，请刷新工作台。');
        if ([400, 413].includes(response.status)) throw Error('请检查标题、提醒时间或清单容量。');
        if (!response.ok) throw Error('暂时无法同步，请稍后重试。');
        const result = await response.json();
        if (!result.ok) throw Error('请刷新工作台后重试。');
        return result;
    }
    function edit(task) {
        editing = task || null;
        title.value = task?.title || '';
        at.value = '';
        if (task?.remind_at) {
            const d = new Date(task.remind_at * 1000);
            at.value = new Date(+d - d.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
        }
        originalTime = at.value;
        find('[type=submit]').textContent = task ? '保存' : '添加';
        find('[data-cancel]').hidden = !task;
        if (task) title.focus();
    }
    function render() {
        find('[data-count]').textContent = tasks.filter(t => !t.done).length + ' 项未完成';
        const list = find('[data-list]');
        list.replaceChildren();
        for (const task of tasks) {
            const row = document.createElement('div');
            row.className = 'rm-row';
            const check = document.createElement('input');
            check.type = 'checkbox';
            check.checked = task.done;
            check.setAttribute('aria-label', (task.done ? '恢复 ' : '完成 ') + task.title);
            check.onchange = () => sync(tasks.map(t => t === task ? { ...task, done: check.checked } : t));
            const label = element('span', task.title);
            label.className = 'rm-text' + (task.done ? ' rm-done' : '');
            if (task.remind_at) label.append(element('time', '桌面提醒 · ' + date(task.remind_at * 1000)));
            row.append(check, label, button('编辑', () => edit(task)), button('删除', () => {
                if (confirm('从账号和所有同步设备删除“' + task.title + '”？')) sync(tasks.filter(t => t !== task));
            }));
            list.append(row);
        }
    }
    async function sync(changes, savingForm = false) {
        if (busy) return;
        busy = true;
        const writing = changes !== undefined;
        root.querySelectorAll('form button,[data-list] input,[data-list] button').forEach(el => { el.disabled = true; });
        if (writing) title.disabled = at.disabled = true;
        try {
            const result = await request('sync', { revision, tasks: changes });
            if (result.tasks) {
                tasks = result.tasks;
                if (editing) {
                    const fresh = tasks.find(t => t.id === editing.id);
                    if (fresh && fresh.title === editing.title && fresh.remind_at === editing.remind_at) editing = fresh;
                }
            }
            revision = result.revision;
            if (writing && !result.accepted) {
                status.textContent = '其他设备已修改清单。已加载新版，请核对后重试。';
            } else {
                if (writing && savingForm) edit(null);
                status.textContent = tasks.length ? '' : '还没有待办，添加后会同步到已绑定的电脑。';
            }
        } catch (error) { status.textContent = '同步失败。' + error.message; }
        finally {
            busy = false;
            title.disabled = at.disabled = false;
            render();
            form.querySelectorAll('button').forEach(el => { el.disabled = false; });
            find('[type=submit]').disabled = revision < 0;
        }
    }
    form.onsubmit = event => {
        event.preventDefault();
        if (busy || revision < 0 || !title.value.trim()) return;
        if (editing && !tasks.includes(editing)) {
            status.textContent = '此项已变化，请重新选择要编辑的待办。';
            return;
        }
        const task = { ...(editing || { id: crypto.randomUUID().replaceAll('-', ''), done: false }), title: title.value.trim() };
        if (at.value !== originalTime) {
            if (at.value) task.remind_at = Math.floor(new Date(at.value).getTime() / 1000);
            else delete task.remind_at;
        }
        sync(editing ? tasks.map(t => t === editing ? task : t) : [...tasks, task], true);
    };
    find('[data-cancel]').onclick = () => edit(null);
    find('[data-refresh]').onclick = () => sync();
    function clearCode() {
        clearTimeout(expires);
        code.textContent = message.textContent = '';
        copy.hidden = true;
    }
    find('[data-pair]').onclick = async function () {
        this.disabled = true;
        clearCode();
        try {
            const result = await request('code');
            if (!details.open) return;
            code.textContent = result.code;
            copy.hidden = false;
            message.textContent = '新配对码已生成，旧码已失效。';
            expires = setTimeout(() => { clearCode(); message.textContent = '配对码已过期。'; }, 300000);
        } catch (error) { message.textContent = error.message; }
        finally { this.disabled = false; }
    };
    copy.onclick = async () => {
        const value = code.textContent;
        if (!value) return;
        try {
            await navigator.clipboard.writeText(value);
            if (code.textContent === value) message.textContent = '已复制。请在自己的电脑上粘贴。';
        } catch {
            if (code.textContent !== value) return;
            window.getSelection()?.selectAllChildren(code);
            message.textContent = '无法自动复制，请手动复制配对码（Ctrl+C）。';
        }
    };
    async function devices() {
        try {
            const result = await request('devices');
            const list = find('[data-devices]');
            list.replaceChildren(button('刷新设备', devices));
            if (!result.devices.length) list.append(element('p', '尚无已绑定设备。'));
            for (const item of result.devices) {
                const row = document.createElement('div');
                row.className = 'rm-row';
                row.append(element('small', '电脑 ' + item.id.slice(-6) + ' · 绑定于 ' + date(item.created)), button('撤销授权', async () => {
                    if (!confirm('停止这台电脑同步？电脑上已下载的数据无法远程擦除。')) return;
                    try { await request('revoke', { id: item.id }); await devices(); }
                    catch (error) { message.textContent = error.message; }
                }));
                list.append(row);
            }
        } catch (error) { message.textContent = error.message; }
    }
    const details = find('details');
    details.ontoggle = () => { if (details.open) devices(); else clearCode(); };
    if (location.hash === '#reminders') details.open = true;
    sync();
    setInterval(() => { if (!document.hidden && !editing && !title.value && !at.value && !root.contains(document.activeElement)) sync(); }, 60000);
})();
