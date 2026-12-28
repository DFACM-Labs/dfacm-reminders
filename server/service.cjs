'use strict';
const { randomBytes, createHash } = require('node:crypto');
const random = bytes => randomBytes(bytes).toString('hex');
const hash = value => createHash('sha256').update(value).digest('hex');
const hex = (value, size) => typeof value === 'string' && value.length === size && /^[a-f0-9]+$/.test(value);
const timestamp = v => v == null || (Number.isSafeInteger(v) && v > 0 && v <= 253402300799);
const contestKey = /^contest:[^:\s\x00-\x1f]+:[a-f0-9]{24}$/u;
const deny = status => ({ status, body: { ok: false } });
const success = data => ({ status: 200, body: { ok: true, ...data } });

// Project only shared fields. Notification receipts and desktop preferences stay local.
function validate(rows) {
    if (!Array.isArray(rows) || rows.length > 1000 || Buffer.byteLength(JSON.stringify(rows)) > 768 * 1024) return null;
    const ids = new Set(), events = new Set(), tasks = [];
    for (const row of rows) {
        if (!row || !hex(row.id, 32) || ids.has(row.id) || typeof row.title !== 'string'
            || !row.title.trim() || [...row.title].length > 120 || /[\x00-\x1f]/.test(row.title)
            || typeof row.done !== 'boolean' || !timestamp(row.remind_at) || !timestamp(row.event_at)) return null;
        ids.add(row.id);
        const task = { id: row.id, title: row.title, done: row.done };
        if (row.remind_at != null) task.remind_at = row.remind_at;
        if (row.event_key != null || row.event_at != null) {
            if (!row.event_at || typeof row.event_key !== 'string'
                || !(/^(start|reg):.+$/u.test(row.event_key) || contestKey.test(row.event_key))
                || Buffer.byteLength(row.event_key) > 262 || events.has(row.event_key)) return null;
            events.add(row.event_key);
            task.event_key = row.event_key;
            task.event_at = row.event_at;
        }
        tasks.push(task);
    }
    return tasks.sort((a, b) => Number(a.done) - Number(b.done));
}

// One Mongo document per UID. Every write checks authorization and the list
// revision in the same operation. Never trust a desktop-supplied UID alone.
function service(store, clock = Date.now) {
    const initial = { revision: 0, tasks: [], devices: [] };
    const after = { returnDocument: 'after', includeResultMetadata: false };
    const unwrap = result => result && (result._id != null ? result : result.value);
    async function addContest(uid, contest) {
        if (!(contest?.beginAt instanceof Date)) return;
        const key = 'contest:' + (contest.domainId || '') + ':' + (contest.docId || '');
        const at = Math.floor(contest.beginAt.getTime() / 1000);
        if (!Number.isSafeInteger(uid) || uid <= 0 || !contestKey.test(key)
            || Buffer.byteLength(key) > 262 || !timestamp(at)) return;
        const now = Math.floor(clock() / 1000);
        const name = String(contest.title || '').replace(/[\s\x00-\x1f]+/gu, ' ').trim() || '站内比赛';
        const task = {
            id: hash('dfacm-hydro-contest:' + key).slice(0, 32),
            title: '参加比赛：' + [...name].slice(0, 115).join(''),
            done: false,
            event_key: key,
            event_at: at,
        };
        if (at > now) task.remind_at = Math.max(now + 1, at - 900);

        const owner = { _id: uid };
        await store.updateOne(owner, { $setOnInsert: initial }, { upsert: true });
        for (let attempt = 0; attempt < 8; attempt++) {
            const current = await store.findOne(owner, { projection: { tasks: 1, revision: 1 } });
            if (current.tasks.some(row => row.event_key === key || row.id === task.id)) return;
            const tasks = [...current.tasks, task].sort((a, b) => Number(a.done) - Number(b.done));
            if (!validate(tasks)) throw new Error('Cannot append contest to the reminders snapshot');
            const saved = await store.updateOne({ ...owner, revision: current.revision }, {
                $inc: { revision: 1 }, $set: { tasks },
            });
            if (saved.matchedCount) return;
        }
        throw new Error('Reminders revision conflict');
    }
    async function sync(owner, body) {
        const { revision, tasks } = body;
        if (!Number.isSafeInteger(revision) || revision < -1) return deny(400);
        if (tasks !== undefined) {
            const clean = validate(tasks);
            if (!clean || revision < 0) return deny(400);
            const saved = await store.updateOne({ ...owner, revision }, { $inc: { revision: 1 }, $set: { tasks: clean } });
            if (saved.matchedCount) return success({ uid: owner._id, revision: revision + 1, tasks: clean, accepted: true });
        }
        const doc = await store.findOne(owner);
        if (!doc) return deny(401);
        return success({ uid: doc._id, revision: doc.revision,
            ...(doc.revision === revision && tasks === undefined ? {} : { tasks: doc.tasks }) });
    }
    async function web(uid, body) {
        const owner = { _id: uid }, now = clock();
        await store.updateOne(owner, { $setOnInsert: initial }, { upsert: true });
        if (body.action === 'code') {
            const code = random(12);
            await store.updateOne(owner, { $set: { pairing: { digest: hash(code), expires: now + 300000 } },
                $pull: { devices: { expires: { $lte: now } } } });
            return success({ code });
        }
        if (body.action === 'devices') {
            const doc = await store.findOne(owner);
            return success({ devices: doc.devices.filter(d => d.expires > now)
                .map(({ id, created, expires }) => ({ id, created, expires })) });
        }
        if (body.action === 'revoke' && hex(body.id, 16)) {
            await store.updateOne(owner, { $pull: { devices: { id: body.id } } });
            return success();
        }
        if (body.action === 'sync') return sync(owner, body);
        return deny(400);
    }
    async function desktop(secret, body, allowed = async () => true) {
        const now = clock();
        if (body.action === 'pair') {
            if (!hex(secret, 24)) return deny(400);
            const token = random(32);
            const device = { id: random(8), digest: hash(token), created: now, expires: now + 90 * 86400000 };
            const doc = unwrap(await store.findOneAndUpdate({ 'pairing.digest': hash(secret),
                'pairing.expires': { $gt: now }, 'devices.19': { $exists: false } },
                { $unset: { pairing: '' }, $push: { devices: device } }, after));
            if (!doc) return deny(401);
            if (!await allowed(doc._id)) {
                await store.updateOne({ _id: doc._id }, { $pull: { devices: { id: device.id } } });
                return deny(401);
            }
            return success({ uid: doc._id, token, device: device.id.slice(-6), revision: doc.revision, tasks: doc.tasks });
        }
        if (!hex(secret, 64) || !Number.isSafeInteger(body.uid) || body.uid <= 0) return deny(401);
        const grant = { digest: hash(secret), expires: { $gt: now } };
        const owner = { _id: body.uid, devices: { $elemMatch: grant } };
        if (body.action === 'revoke') {
            await store.updateOne(owner, { $pull: { devices: { digest: grant.digest } } });
            return success();
        }
        if (body.action === 'sync' && await store.findOne(owner, { projection: { _id: 1 } })) {
            if (!await allowed(body.uid)) return deny(401);
            return sync(owner, body);
        }
        if (body.action === 'sync') return deny(401);
        return deny(400);
    }
    return { web, desktop, addContest };
}
module.exports = { service, validate };
