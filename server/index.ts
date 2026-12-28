import { randomBytes, timingSafeEqual } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { Context, db, Handler, Logger, PRIV, UserModel } from 'hydrooj';

const { service } = require('./service.cjs');
const panel = readFileSync(join(__dirname, 'panel.html'), 'utf8')
    .replace('/*REMINDERS_JS*/', () => readFileSync(join(__dirname, 'panel.js'), 'utf8'));
const store = () => service(db.collection('dfacmReminders' as any));
const member = (h: Handler) => h.user._id > 0 && !h.session?.sudoUid && h.user.hasPriv(PRIV.PRIV_USER_PROFILE);
const logger = new Logger('dfacm-reminders');

type ContestDocument = { domainId: string; docId: { toString(): string }; title: string; rule: string; beginAt: Date };

async function syncContestRegistration(h: Handler & { tdoc?: ContestDocument }) {
    // Hydro emits the HTTP method hook after a successful postAttend operation.
    if (h.request.body?.operation !== 'attend' || !member(h) || !h.tdoc || h.tdoc.rule === 'homework') return;
    try {
        await store().addContest(h.user._id, h.tdoc);
    } catch (error) {
        logger.error('站内比赛报名成功，但同步待办失败', error);
    }
}

function respond(h: Handler, { status, body }: { status: number, body: object }) {
    h.response.addHeader('Cache-Control', 'private, no-store');
    h.response.status = status;
    h.response.type = 'application/json';
    h.response.body = body;
}

function workbench(h: Handler) {
    const html = h.response.body;
    if (!member(h) || typeof html !== 'string' || html.includes('id="reminders"')) return;
    const marker = html.includes('<div id="loading"') ? '<div id="loading"' : '</main>';
    if (!html.includes(marker)) return;
    if (h.session.dfacmReminders?.uid !== h.user._id) {
        h.session.dfacmReminders = { uid: h.user._id, token: randomBytes(32).toString('hex') };
    }
    h.response.addHeader('Cache-Control', 'private, no-store');
    const section = panel.replace('__CSRF__', h.session.dfacmReminders.token).replace('__UID__', String(h.user._id));
    h.response.body = html.replace(marker, () => section + marker);
}

class RemindersWebHandler extends Handler {
    async post() {
        const csrf = this.session?.dfacmReminders;
        const body = this.request.body || {};
        if (!member(this) || csrf?.uid !== this.user._id || typeof body.csrf !== 'string'
            || !/^[a-f0-9]{64}$/.test(body.csrf) || !timingSafeEqual(Buffer.from(csrf.token), Buffer.from(body.csrf))) {
            return respond(this, { status: 403, body: { ok: false } });
        }
        await this.limitRate('dfacm_reminders_web', 60, 90, 'u' + this.user._id);
        respond(this, await store().web(this.user._id, body));
    }
}

class RemindersDeviceHandler extends Handler {
    async post() {
        const secret = this.request.headers?.['x-dfacm-device'];
        if (this.request.headers) delete this.request.headers['x-dfacm-device'];
        const body = this.request.body || {};
        if (body.action === 'pair') await this.limitRate('dfacm_reminders_pair', 60, 20, this.request.ip);
        else await this.limitRate('dfacm_reminders_device', 60, 180, this.request.ip);
        const allowed = async (uid: number) =>
            (await UserModel.getById(this.domain._id, uid))?.hasPriv(PRIV.PRIV_USER_PROFILE) === true;
        respond(this, await store().desktop(secret, body, allowed));
    }
}

export function apply(ctx: Context) {
    ctx.Route('dfacm_reminders_web', '/reminders/web', RemindersWebHandler, PRIV.PRIV_USER_PROFILE);
    ctx.Route('dfacm_reminders_device', '/reminders/device', RemindersDeviceHandler);
    ctx.on('handler/after/WorkbenchPage#get', workbench);
    ctx.on('handler/after/ContestDetail#post', syncContestRegistration);
}
