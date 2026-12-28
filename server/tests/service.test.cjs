'use strict';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const store = require('./store.cjs')();
const { service, validate } = require('../service.cjs');
let now = Date.now();
const api = service(store, () => now);
const todo = { id: '1'.repeat(32), title: '比赛 🎈', done: false, remind_at: 1893488400 };
const code = async uid => (await api.web(uid, { action: 'code' })).body.code;
const pair = async uid => (await api.desktop(await code(uid), { action: 'pair' })).body;
const sync = (token, uid, revision, tasks) => api.desktop(token, { action: 'sync', uid, revision, tasks });

test('pairing expires, issuing replaces the previous code, simultaneous use succeeds once', async () => {
    const first = await code(1), second = await code(1);
    const use = key => api.desktop(key, { action: 'pair' });
    assert.equal((await use(first)).status, 401);
    now += 300001;
    assert.equal((await use(second)).status, 401);
    const third = await code(1);
    const results = await Promise.all([use(third), use(third)]);
    assert.deepEqual(results.map(r => r.status).sort(), [200, 401]);
    const doc = await store.findOne({ _id: 1 });
    assert.equal(doc.pairing, undefined);
    assert.equal(doc.devices.length, 1);
    assert.ok(!JSON.stringify(doc).includes(results.find(r => r.status === 200).body.token));
});
test('cross-account isolation, multi-device sync, stale saves, web edits, deletion', async () => {
    const a = await pair(2), b = await pair(2), other = await pair(3);
    assert.equal((await sync(other.token, 2, 0, [todo])).status, 401);
    assert.equal((await sync(a.token, 2, 0, [todo])).body.accepted, true);
    const stale = await sync(b.token, 2, 0, []);
    assert.ok(!stale.body.accepted);
    assert.deepEqual(stale.body.tasks, [todo]);
    assert.deepEqual((await sync(other.token, 3, -1)).body.tasks, []);
    const edits = [{ ...todo, done: true }];
    assert.equal((await api.web(2, { action: 'sync', revision: 1, tasks: edits })).body.revision, 2);
    assert.deepEqual((await sync(b.token, 2, 1)).body.tasks, edits);
    assert.equal((await sync(a.token, 2, 2)).body.tasks, undefined);
    const writes = await Promise.all([sync(a.token, 2, 2, []), sync(b.token, 2, 2, [todo])]);
    assert.equal(writes.filter(r => r.body.accepted).length, 1);
    assert.deepEqual(writes[0].body.tasks, writes[1].body.tasks);
    await sync(b.token, 2, 3, []);
    assert.deepEqual((await api.web(2, { action: 'sync', revision: 3 })).body.tasks, []);
});
test('remote revocation, local unlink, automatic expiry', async () => {
    const { token } = await pair(4);
    const { devices } = (await api.web(4, { action: 'devices' })).body;
    assert.deepEqual(Object.keys(devices[0]).sort(), ['created', 'expires', 'id']);
    await api.web(4, { action: 'revoke', id: devices[0].id });
    assert.equal((await sync(token, 4, 0, [todo])).status, 401);
    const b = await pair(4);
    await api.desktop(b.token, { action: 'revoke', uid: 4 });
    assert.equal((await sync(b.token, 4, 0)).status, 401);
    const c = await pair(4);
    now += 91 * 86400000;
    assert.equal((await sync(c.token, 4, 0, [todo])).status, 401);
});
test('only task fields sync, validation rejects invalid snapshots', () => {
    assert.deepEqual(validate([{ ...todo, notified: true, theme: 'dark' }]), [todo]);
    const event = { ...todo, event_key: 'start:abc', event_at: 1900000000 };
    assert.deepEqual(validate([event]), [event]);
    for (const invalid of [[todo, todo], [{ ...todo, title: ' ' }], [{ ...todo, done: 'true' }],
        [{ ...todo, remind_at: -1 }], [event, { ...event, id: '2'.repeat(32) }], [{ ...todo, event_key: 'x' }]]) {
        assert.equal(validate(invalid), null);
    }
});

test('contest sync retries a revision conflict, preserves other edits, and does not reset an existing task', async () => {
    const backing = require('./store.cjs')();
    const uid = 90;
    const edit = { ...todo, title: 'Edited while registering' };
    let conflicted = false;
    const contests = service({ ...backing, async updateOne(filter, update, options) {
        if (filter.revision === 0 && !conflicted) {
            conflicted = true;
            await backing.updateOne(filter, { $inc: { revision: 1 }, $set: { tasks: [edit] } });
        }
        return backing.updateOne(filter, update, options);
    } }, () => 1893488400 * 1000);
    const contest = { docId: 'ab'.repeat(12), domainId: 'system', title: 'Weekend contest',
        beginAt: new Date(1893488430 * 1000) };
    await contests.addContest(uid, contest);
    const snapshot = await backing.findOne({ _id: uid });
    assert.equal(conflicted, true);
    assert.equal(snapshot.revision, 2);
    assert.deepEqual(snapshot.tasks[0], edit);
    assert.equal(snapshot.tasks[1].remind_at, 1893488401);
    assert.equal(snapshot.tasks[1].event_key, 'contest:system:' + contest.docId);
    const tasks = [edit, { ...snapshot.tasks[1], title: 'My own title', done: true }];
    await backing.updateOne({ _id: uid }, { $set: { tasks }, $inc: { revision: 1 } });
    await contests.addContest(uid, contest);
    assert.deepEqual(await backing.findOne({ _id: uid }), { ...snapshot, revision: 3, tasks });
});

test('ongoing contests have no past reminder and invalid contest data is ignored', async () => {
    const backing = require('./store.cjs')();
    const contests = service(backing, () => 1893488400 * 1000);
    const contest = { docId: 'bc'.repeat(12), domainId: 'system', title: '🏆'.repeat(130),
        beginAt: new Date(1893488300 * 1000) };
    await contests.addContest(91, { ...contest, beginAt: new Date(NaN) });
    await contests.addContest(91, { ...contest, beginAt: 'unknown' });
    await contests.addContest(91, { ...contest, docId: undefined });
    assert.equal(await backing.findOne({ _id: 91 }), undefined);
    await contests.addContest(91, contest);
    const doc = await backing.findOne({ _id: 91 });
    assert.equal(doc.revision, 1);
    assert.equal(doc.tasks[0].event_at, 1893488300);
    assert.equal(doc.tasks[0].remind_at, undefined);
    assert.equal([...doc.tasks[0].title].length, 120);
    assert.deepEqual(validate(doc.tasks), doc.tasks);
});
