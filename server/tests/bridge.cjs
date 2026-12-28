// JSON lines on stdin/stdout, isolated account state for desktop and UI tests.
const { createInterface } = require('node:readline');
const { service } = require('../service.cjs');
const api = service(require('./store.cjs')());
(async () => {
    for await (const line of createInterface({ input: process.stdin })) {
        const { key, body, contest } = JSON.parse(line);
        // Only this test harness can simulate a registration. Neither sync API accepts one.
        if (contest) {
            await api.addContest(key, { ...contest, beginAt: new Date(contest.beginAt) });
            console.log(JSON.stringify({ status: 200, body: { ok: true } }));
            continue;
        }
        const result = typeof key === 'number' ? await api.web(key, body) : await api.desktop(key, body);
        console.log(JSON.stringify(result));
    }
})();
