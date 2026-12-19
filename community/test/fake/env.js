// A Durable Object's context over node:sqlite, and an env whose namespaces hand out live objects.
import { DatabaseSync } from 'node:sqlite';

function sqlOf(db) {
  return {
    exec(query, ...args) {
      const statements = query.split(';').map((s) => s.trim()).filter(Boolean);
      let rows = [];
      for (const s of statements) {
        const st = db.prepare(s);
        const bound = args.map((a) => (a instanceof ArrayBuffer ? new Uint8Array(a) : a));
        rows = /^(select|with|pragma)\b|\breturning\b/i.test(s) ? st.all(...bound) : (st.run(...bound), []);
      }
      return {
        toArray: () => rows,
        one: () => {
          if (rows.length !== 1) throw new Error(`expected one row, got ${rows.length}`);
          return rows[0];
        },
      };
    },
    get databaseSize() {
      return db.prepare('SELECT page_count * page_size AS n FROM pragma_page_count(), pragma_page_size()').get().n;
    },
  };
}

export function ctx() {
  let alarm = null;
  const sockets = [];
  return {
    storage: { sql: sqlOf(new DatabaseSync(':memory:')), getAlarm: async () => alarm, setAlarm: async (t) => { alarm = t; } },
    blockConcurrencyWhile: (f) => f(),
    acceptWebSocket: (ws) => sockets.push(ws),
    getWebSockets: () => sockets,
  };
}

/** An env with HUB and ROOM namespaces building each named object once from `classes`. */
export function env(classes, vars = {}) {
  const e = { ...vars };
  for (const [binding, Cls] of Object.entries(classes)) {
    const live = new Map();
    e[binding] = {
      idFromName: (n) => n,
      get: (n) => {
        if (!live.has(n)) live.set(n, new Cls(ctx(), e));
        const obj = live.get(n);
        return { fetch: (req, init) => obj.fetch(typeof req === 'string' ? new Request(req, init) : req), obj };
      },
    };
  }
  return e;
}
