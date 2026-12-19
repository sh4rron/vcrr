// One live chat room: a Durable Object holding the room's WebSockets with the hibernation API
// (the object sleeps between messages and costs nothing while the room is quiet) and its last
// messages in SQLite. Automod runs here on every message before anyone sees it.

import { DurableObject } from 'cloudflare:workers';
import { judge, links, previewed, DEFAULT_WORDS, DEFAULT_BLOCKED_HOSTS } from './automod.js';

const KEEP = 500;

/** Where a GIF from the picker may come from (GIPHY's own servers). */
export const GIF_HOSTS = ['media.giphy.com', 'i.giphy.com', 'media0.giphy.com', 'media1.giphy.com', 'media2.giphy.com', 'media3.giphy.com', 'media4.giphy.com'];

/** A media item a message may carry: one of our files, or a picker GIF from GIPHY. */
export function mediaItem(x) {
  if (typeof x !== 'string') return false;
  if (/^(log-)?[a-f0-9]{32}$/.test(x)) return true;
  if (!x.startsWith('gif:https://') || x.length > 400) return false;
  try {
    return GIF_HOSTS.includes(new URL(x.slice(4)).hostname);
  } catch {
    return false;
  }
}
const HISTORY = 60;

export class Room extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    this.sql = ctx.storage.sql;
    this.rules = null;
    ctx.blockConcurrencyWhile(async () => {
      this.sql.exec(`CREATE TABLE IF NOT EXISTS messages (id INTEGER PRIMARY KEY AUTOINCREMENT, author TEXT, text TEXT,
        media TEXT DEFAULT '[]', reply INTEGER, at INTEGER, deleted INTEGER DEFAULT 0)`);
    });
  }

  hub() {
    return this.env.HUB.get(this.env.HUB.idFromName('hub'));
  }

  async status(id) {
    const res = await this.hub().fetch('https://hub/internal/status', { method: 'POST', body: JSON.stringify({ id }) });
    return res.json();
  }

  async fetch(req) {
    const url = new URL(req.url);
    if (url.pathname === '/internal/event') return this.event(await req.json());
    const user = req.headers.get('X-User') ? JSON.parse(req.headers.get('X-User')) : null;
    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);
    // Readers need no account; writers carry theirs on the socket, kept across hibernation.
    let me = null;
    if (user) {
      const s = await this.status(user.id);
      this.rules = { words: s.words ?? DEFAULT_WORDS, blocked: s.blocked ?? DEFAULT_BLOCKED_HOSTS };
      me = { ...user, role: s.role, mute_until: s.mute_until, ban_until: s.ban_until, recent: [] };
    }
    this.ctx.acceptWebSocket(server);
    server.serializeAttachment(me);
    const rows = this.sql.exec('SELECT * FROM messages WHERE deleted = 0 ORDER BY id DESC LIMIT ?', HISTORY).toArray().reverse();
    server.send(JSON.stringify({ t: 'hello', me, online: this.ctx.getWebSockets().length, history: rows.map(shown) }));
    return new Response(null, { status: 101, webSocket: client });
  }

  /** A change the Hub tells every room: a player muted or banned, the automod lists. */
  event(e) {
    if (e.t === 'rules') this.rules = { words: e.words, blocked: e.blocked };
    if (e.t === 'user') {
      for (const ws of this.ctx.getWebSockets()) {
        const me = ws.deserializeAttachment();
        if (me?.id === e.id) {
          ws.serializeAttachment({ ...me, mute_until: e.mute_until, ban_until: e.ban_until });
          ws.send(JSON.stringify({ t: 'you', mute_until: e.mute_until, ban_until: e.ban_until }));
          if (e.ban_until > Date.now()) ws.close(4003, 'banned');
        }
      }
    }
    if (e.t === 'delete') this.remove(e.id);
    return new Response('ok');
  }

  broadcast(msg) {
    const text = JSON.stringify(msg);
    for (const ws of this.ctx.getWebSockets()) {
      try {
        ws.send(text);
      } catch {
        // gone; its close handler tidies up
      }
    }
  }

  remove(id) {
    this.sql.exec('UPDATE messages SET deleted = 1 WHERE id = ?', id);
    this.broadcast({ t: 'deleted', id });
  }

  async webSocketMessage(ws, raw) {
    let m;
    try {
      m = JSON.parse(raw);
    } catch {
      return;
    }
    if (m.t === 'ping') return ws.send('{"t":"pong"}');
    const me = ws.deserializeAttachment();
    if (!me) return ws.send(JSON.stringify({ t: 'error', error: 'sign-in' }));
    const now = Date.now();
    if (m.t === 'delete') {
      const row = this.sql.exec('SELECT author FROM messages WHERE id = ?', Number(m.id)).toArray()[0];
      const mine = row && JSON.parse(row.author).id === me.id;
      if (mine || me.role === 'owner' || me.role === 'mod') this.remove(Number(m.id));
      return;
    }
    if (m.t !== 'say') return;
    if (me.ban_until > now) return ws.send(JSON.stringify({ t: 'error', error: 'banned', until: me.ban_until }));
    if (me.mute_until > now) return ws.send(JSON.stringify({ t: 'error', error: 'muted', until: me.mute_until }));
    const text = String(m.text ?? '');
    const media = Array.isArray(m.media) ? m.media.filter(mediaItem).slice(0, 4) : [];
    if (!this.rules) {
      const s = await this.status(me.id);
      this.rules = { words: s.words, blocked: s.blocked };
    }
    const verdict = text.trim() || !media.length ? judge(text, { now, recent: me.recent, ...this.rules }) : { ok: true };
    if (!verdict.ok) {
      let step = null;
      if (verdict.strike) {
        const res = await this.hub().fetch('https://hub/internal/strike', { method: 'POST', body: JSON.stringify({ id: me.id, rule: verdict.rule }) });
        step = await res.json();
      }
      return ws.send(JSON.stringify({ t: 'refused', rule: verdict.rule, detail: verdict.detail ?? null, step }));
    }
    me.recent = [...me.recent, { text, at: now }].filter((r) => now - r.at < 60_000).slice(-10);
    ws.serializeAttachment(me);
    const author = JSON.stringify({ id: me.id, login: me.login, avatar: me.avatar, role: me.role });
    const reply = Number.isInteger(m.reply) ? m.reply : null;
    const row = this.sql.exec('INSERT INTO messages (author, text, media, reply, at) VALUES (?, ?, ?, ?, ?) RETURNING *', author, text.trim(), JSON.stringify(media), reply, now).one();
    this.sql.exec('DELETE FROM messages WHERE id <= ?', row.id - KEEP);
    this.broadcast({ t: 'msg', ...shown(row) });
  }

  async webSocketClose(ws, code) {
    try {
      ws.close(code, 'bye');
    } catch {
      // already closed
    }
  }
}

/** A stored message as players get it, with the links that get a preview card. */
function shown(row) {
  return {
    id: row.id, author: JSON.parse(row.author), text: row.text, media: JSON.parse(row.media), reply: row.reply, at: row.at,
    previews: links(row.text).filter((l) => previewed(l.host)).map((l) => l.url).slice(0, 3),
  };
}
