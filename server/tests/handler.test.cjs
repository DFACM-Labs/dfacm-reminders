'use strict';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { transformSync } = require('esbuild');
const store = require('./store.cjs')();
const routes = {}, hooks = {};
const errors = [];
const folder = path.join(__dirname, '..');
const hydro = {
    Handler: class {}, PRIV: { PRIV_USER_PROFILE: 1 }, db: { collection: () => store },
    Logger: class { error(...args) { errors.push(args); } },
    UserModel: { getById: async (_, uid) => ({ hasPriv: () => uid === 7 }) },
};
const source = fs.readFileSync(path.join(folder, 'index.ts'), 'utf8');
const { code } = transformSync(source, { loader: 'ts', format: 'cjs' });
const mod = {};
const load = name => name === 'hydrooj' ? hydro : require('node:module').createRequire(path.join(folder, 'index.ts'))(name);
new Function('require', 'module', '__dirname', code)(load, mod, folder);
mod.exports.apply({
    Route(name, url, handler) { routes[url] = handler; },
    on(name, hook) { hooks[name] = hook; },
});
function handler(id, session = {}, route = '/reminders/web') {
    return Object.assign(new routes[route](), {
        user: { _id: id, hasPriv: () => id > 0 }, session, domain: { _id: 'system' },
        response: { body: '<main><div id="loading"></div></main>', addHeader() {} },
        request: { headers: {}, body: {} }, limitRate: async () => {},
    });
}
const render = hooks['handler/after/WorkbenchPage#get'];
const afterContestPost = hooks['handler/after/ContestDetail#post'];
test('workbench injection, session CSRF, disabled accounts and device credentials', async () => {
    const guest = handler(0);
    render(guest);
    assert.doesNotMatch(guest.response.body, /id="reminders"/);
    const h = handler(7);
    render(h); render(h);
    assert.equal(h.response.body.match(/id="reminders"/g).length, 1);
    assert.ok(h.response.body.includes(h.session.dfacmReminders.token));
    assert.match(h.response.body, /<\/script>\s*<div id="loading"/);
    h.request.body = { action: 'code' };
    await h.post(); assert.equal(h.response.status, 403);
    h.request.body.csrf = h.session.dfacmReminders.token;
    await h.post(); assert.equal(h.response.status, 200);
    const device = handler(0, {}, '/reminders/device');
    device.request.headers['x-dfacm-device'] = h.response.body.code;
    device.request.body.action = 'pair';
    await device.post();
    assert.equal(device.response.body.uid, 7);
    assert.equal(device.request.headers['x-dfacm-device'], undefined);
    h.user._id = 8;
    await h.post(); assert.equal(h.response.status, 403);
    h.response.body = '<main></main>';
    render(h);
    h.request.body.csrf = h.session.dfacmReminders.token;
    await h.post();
    device.request.headers['x-dfacm-device'] = h.response.body.code;
    await device.post(); assert.equal(device.response.status, 401);
});

test('successful contest registration reaches workbench and paired desktop, and remains editable', async t => {
    t.mock.timers.enable({ apis: ['Date'], now: Date.parse('2027-01-01T11:00:00Z') });
    const h = handler(7);
    const contestId = 'ab'.repeat(12);
    h.tdoc = { docId: { toString: () => contestId }, domainId: 'training', rule: 'acm',
        title: '  DFACM\n周赛  ', beginAt: new Date('2027-01-01T12:00:00Z') };
    h.args = { domainId: 'irrelevant', uid: 99 };
    h.request.body = { operation: 'attend', uid: 99 };
    h.response.redirect = '/d/training/contest/' + contestId;
    await Promise.all([afterContestPost(h), afterContestPost(h)]);
    assert.match(h.response.redirect, /\/contest\//);
    assert.equal(await store.findOne({ _id: 99 }), undefined);

    h.response.body = '<main></main>';
    render(h);
    const web = async (action, data) => {
        h.request.body = { csrf: h.session.dfacmReminders.token, action, ...data };
        await h.post();
        assert.equal(h.response.status, 200);
        return h.response.body;
    };
    const { revision, tasks } = await web('sync', { revision: -1 });
    assert.equal(tasks.length, 1);
    const at = Date.parse('2027-01-01T12:00:00Z') / 1000;
    assert.match(tasks[0].id, /^[a-f0-9]{32}$/);
    assert.deepEqual(tasks[0], { id: tasks[0].id, title: '参加比赛：DFACM 周赛', done: false,
        event_key: 'contest:training:' + contestId, event_at: at, remind_at: at - 900 });

    const device = handler(0, {}, '/reminders/device');
    const { code } = await web('code');
    device.request.headers['x-dfacm-device'] = code;
    device.request.body = { action: 'pair' };
    await device.post();
    assert.deepEqual(device.response.body.tasks, tasks);
    const { token } = device.response.body;
    const edited = [{ ...tasks[0], done: true }];
    assert.equal((await web('sync', { revision, tasks: edited })).accepted, true);
    device.request.headers['x-dfacm-device'] = token;
    device.request.body = { action: 'sync', uid: 7, revision };
    await device.post();
    assert.deepEqual(device.response.body.tasks, edited);
    device.request.headers['x-dfacm-device'] = token;
    device.request.body = { action: 'sync', uid: 7, revision: device.response.body.revision, tasks: [] };
    await device.post();
    assert.equal(device.response.body.accepted, true);
});

test('contest hook ignores other operations, homework, guests, and sudo sessions', async () => {
    for (const [uid, operation, rule, session] of [
        [41, 'subscribe', 'acm', {}], [42, 'attend', 'homework', {}],
        [0, 'attend', 'acm', {}], [43, 'attend', 'acm', { sudoUid: 7 }],
        [44, undefined, 'acm', {}],
    ]) {
        const h = handler(uid, session);
        h.tdoc = { docId: 'aa'.repeat(12), domainId: 'system', rule, beginAt: new Date() };
        h.request.body = { operation };
        await afterContestPost(h);
        assert.equal(await store.findOne({ _id: uid }), undefined);
    }
});

test('reminder store failure is logged without changing the registration response', async t => {
    const h = handler(55);
    h.tdoc = { docId: 'aa'.repeat(12), domainId: 'system', rule: 'acm', beginAt: new Date() };
    h.request.body = { operation: 'attend' };
    h.response.redirect = '/contest/test';
    t.mock.method(store, 'updateOne', async () => { throw new Error('store unavailable'); });
    const previous = errors.length;
    await afterContestPost(h);
    assert.equal(errors.length, previous + 1);
    assert.equal(h.response.redirect, '/contest/test');
    assert.equal(h.response.status, undefined);
});
