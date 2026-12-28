// Mongo query/update operators against an isolated in-memory collection.
const { Query, update } = require('mingo');
module.exports = function collection() {
    const docs = [];
    const match = filter => docs.find(d => new Query(filter).test(d));
    function write(filter, changes, options = {}) {
        let doc = match(filter);
        if (!doc && options.upsert) {
            doc = structuredClone({ ...filter, ...changes.$setOnInsert });
            docs.push(doc);
        }
        if (doc) {
            for (const [op, value] of Object.entries(changes)) {
                if (op !== '$setOnInsert') update(doc, { [op]: structuredClone(value) });
            }
        }
        return structuredClone(doc);
    }
    return {
        findOne: async filter => structuredClone(match(filter)),
        findOneAndUpdate: async (...args) => write(...args),
        updateOne: async (...args) => ({ matchedCount: Number(Boolean(write(...args))) }),
    };
};
