// The Hub: one Durable Object with SQLite for the players (roles, strikes, mutes, bans), the
// forum (threads, replies, reactions, reports), uploaded files and the owner's moderation.

import { DurableObject } from 'cloudflare:workers';
import { badWords, judge, punish, DEFAULT_WORDS, DEFAULT_BLOCKED_HOSTS } from './automod.js';
import { accept, sweep, KINDS } from './media.js';
import { json, ROOMS } from './index.js';

const DAY = 86_400_000;
/** How long a presence report holds: the launcher reports every few minutes while it or the game runs. */
export const PRESENCE_MS = 10 * 60_000;
const SONG_MAX = 140;
const TAGS = ['general', 'help', 'bug', 'performance', 'showcase', 'guide'];
const HIDE_AT_REPORTS = 3;

export class Hub extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    this.sql = ctx.storage.sql;
    ctx.blockConcurrencyWhile(async () => {
      this.sql.exec(`
        CREATE TABLE IF NOT EXISTS users (id INTEGER PRIMARY KEY, login TEXT, avatar TEXT, role TEXT DEFAULT 'player',
          joined INTEGER, strikes TEXT DEFAULT '[]', mute_until INTEGER DEFAULT 0, ban_until INTEGER DEFAULT 0,
          game_until INTEGER DEFAULT 0, song TEXT DEFAULT '', song_until INTEGER DEFAULT 0,
          song_pos INTEGER DEFAULT 0, song_len INTEGER DEFAULT 0, song_at INTEGER DEFAULT 0);
        CREATE TABLE IF NOT EXISTS config (key TEXT PRIMARY KEY, value TEXT);
        CREATE TABLE IF NOT EXISTS threads (id INTEGER PRIMARY KEY AUTOINCREMENT, author INTEGER, title TEXT, body TEXT,
          tag TEXT, media TEXT DEFAULT '[]', created INTEGER, bumped INTEGER, replies INTEGER DEFAULT 0, hidden INTEGER DEFAULT 0, pinned INTEGER DEFAULT 0);
        CREATE TABLE IF NOT EXISTS replies (id INTEGER PRIMARY KEY AUTOINCREMENT, thread INTEGER, author INTEGER, body TEXT,
          media TEXT DEFAULT '[]', created INTEGER, hidden INTEGER DEFAULT 0);
        CREATE TABLE IF NOT EXISTS reactions (target TEXT, user INTEGER, emoji TEXT, PRIMARY KEY (target, user, emoji));
        CREATE TABLE IF NOT EXISTS reports (target TEXT, user INTEGER, reason TEXT, created INTEGER, PRIMARY KEY (target, user));
        CREATE TABLE IF NOT EXISTS media (id TEXT PRIMARY KEY, owner INTEGER, kind TEXT, size INTEGER, at INTEGER, data BLOB);
        CREATE TABLE IF NOT EXISTS modlog (at INTEGER, actor TEXT, action TEXT, target TEXT, detail TEXT);
        CREATE INDEX IF NOT EXISTS threads_bumped ON threads (bumped);
        CREATE INDEX IF NOT EXISTS replies_thread ON replies (thread, id);
        CREATE INDEX IF NOT EXISTS media_owner ON media (owner, at);
      `);
      if ((await ctx.storage.getAlarm()) == null) await ctx.storage.setAlarm(Date.now() + DAY);
    });
  }

  // ---------- state ----------

  config(key, fallback) {
    const row = this.sql.exec('SELECT value FROM config WHERE key = ?', key).toArray()[0];
    return row ? JSON.parse(row.value) : fallback;
  }

  setConfig(key, value) {
    this.sql.exec('INSERT INTO config (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value', key, JSON.stringify(value));
  }

  /** What automod checks against now: the owner's lists, else the defaults. */
  rules() {
    return { words: this.config('words', DEFAULT_WORDS), blocked: this.config('blocked', DEFAULT_BLOCKED_HOSTS) };
  }

  user(id) {
    return this.sql.exec('SELECT * FROM users WHERE id = ?', id).toArray()[0] ?? null;
  }

  isMod(u) {
    return u && (u.role === 'owner' || u.role === 'mod');
  }

  /** Why a player may not post now, or null. */
  barred(u, now = Date.now()) {
    if (!u) return 'sign-in';
    if (u.ban_until > now) return 'banned';
    if (u.mute_until > now) return 'muted';
    return null;
  }

  /** One more strike for `id`: the ladder's step, kept, logged and told to every room. */
  async strike(id, rule, now = Date.now()) {
    const u = this.user(id);
    if (!u) return { action: 'none' };
    const strikes = JSON.parse(u.strikes).filter((t) => now - t < DAY);
    strikes.push(now);
    const p = punish(strikes.length, now);
    const mute = p.action === 'mute' ? p.until : u.mute_until;
    const ban = p.action === 'ban' ? p.until : u.ban_until;
    this.sql.exec('UPDATE users SET strikes = ?, mute_until = ?, ban_until = ? WHERE id = ?', JSON.stringify(strikes), mute, ban, id);
    this.log('automod', p.action, u.login, rule);
    if (p.action !== 'warn') await this.tellRooms({ t: 'user', id, mute_until: mute, ban_until: ban });
    return p;
  }

  log(actor, action, target, detail = '') {
    this.sql.exec('INSERT INTO modlog VALUES (?, ?, ?, ?, ?)', Date.now(), actor, action, String(target), String(detail));
  }

  /** A change every chat room must know at once (a mute, a ban, the word list). */
  async tellRooms(event) {
    await Promise.all(
      ROOMS.map((r) =>
        this.env.ROOM.get(this.env.ROOM.idFromName(r))
          .fetch('https://room/internal/event', { method: 'POST', body: JSON.stringify(event) })
          .catch(() => null),
      ),
    );
  }

  /** The author shown beside a post. */
  author(id) {
    const u = this.user(id);
    return u ? { id: u.id, login: u.login, avatar: u.avatar, role: u.role } : { id, login: 'unknown', avatar: '', role: 'player' };
  }

  /** In game and now playing, as last reported (and not yet stale). */
  presence(u, now = Date.now()) {
    const song = u.song_until > now && u.song ? u.song : null;
    const out = { game: u.game_until > now, song };
    // Where the song is now (ms), moved on from the report; with its length, for the timestamp.
    if (song && u.song_len > 0) Object.assign(out, { song_len: u.song_len, song_pos: Math.min(u.song_len, u.song_pos + (now - u.song_at)) });
    return out;
  }

  /** The launcher's report: `game` while VCRR runs, `song` what Spotify plays ('' for nothing). */
  setPresence(body, u) {
    if (!u) return json({ error: 'sign-in' }, 401);
    const now = Date.now();
    let song = typeof body?.song === 'string' ? body.song.replace(/[\u0000-\u001f\u007f]/g, ' ').trim().slice(0, SONG_MAX) : '';
    if (song && badWords(song, this.rules().words).length) song = '';
    const ms = (v) => (Number.isFinite(v) && v >= 0 ? Math.min(Math.floor(v), 6 * 3_600_000) : 0);
    const len = song ? ms(body?.len) : 0;
    this.sql.exec('UPDATE users SET game_until = ?, song = ?, song_until = ?, song_pos = ?, song_len = ?, song_at = ? WHERE id = ?',
      body?.game ? now + PRESENCE_MS : 0, song, song ? now + PRESENCE_MS : 0, len ? Math.min(ms(body?.pos), len) : 0, len, now, u.id);
    return json(this.presence(this.user(u.id), now));
  }

  /** Presence of up to 100 users, by id. */
  presenceOf(url) {
    const ids = (url.searchParams.get('ids') ?? '').split(',').map(Number).filter((n) => Number.isInteger(n) && n > 0).slice(0, 100);
    const out = {};
    for (const id of ids) {
      const u = this.user(id);
      if (u) out[id] = this.presence(u);
    }
    return json(out);
  }

  /** A player's profile card. */
  profile(login) {
    const u = this.sql.exec('SELECT * FROM users WHERE login = ? COLLATE NOCASE', login).toArray()[0];
    if (!u) return json({ error: 'not-found' }, 404);
    const count = (sql) => this.sql.exec(sql, u.id).one().n;
    return json({
      ...this.author(u.id), joined: u.joined, ...this.presence(u),
      threads: count('SELECT COUNT(*) AS n FROM threads WHERE author = ? AND hidden = 0'),
      replies: count('SELECT COUNT(*) AS n FROM replies WHERE author = ? AND hidden = 0'),
    });
  }

  reactionsOf(target) {
    const rows = this.sql.exec('SELECT emoji, COUNT(*) AS n FROM reactions WHERE target = ? GROUP BY emoji', target).toArray();
    return Object.fromEntries(rows.map((r) => [r.emoji, r.n]));
  }

  // ---------- requests ----------

  async fetch(req) {
    const url = new URL(req.url);
    const path = url.pathname;
    const me = req.headers.get('X-User') ? JSON.parse(req.headers.get('X-User')) : null;
    const u = me ? this.user(me.id) : null;
    const body = req.method === 'POST' && !path.startsWith('/api/media') ? await req.json().catch(() => ({})) : null;

    // Only the Worker and the rooms reach these.
    if (path === '/internal/seen') return this.seen(body);
    if (path === '/internal/strike') return json(await this.strike(body.id, body.rule));
    if (path === '/internal/status') return json(this.status(body.id));

    if (path.startsWith('/media/')) return this.getMedia(path.slice(7));
    if (path === '/api/me') return u ? json({ ...this.author(u.id), mute_until: u.mute_until, ban_until: u.ban_until }) : json({ error: 'sign-in' }, 401);
    if (path === '/api/presence' && req.method === 'POST') return this.setPresence(body, u);
    if (path === '/api/presence') return this.presenceOf(url);
    const pu = path.match(/^\/api\/users\/([A-Za-z0-9-]{1,39})$/);
    if (pu) return this.profile(pu[1]);
    if (path === '/api/threads' && req.method === 'GET') return this.listThreads(url, u);
    if (path === '/api/threads' && req.method === 'POST') return this.newThread(body, u);
    const t = path.match(/^\/api\/threads\/(\d+)$/);
    if (t && req.method === 'GET') return this.getThread(Number(t[1]), u);
    const r = path.match(/^\/api\/threads\/(\d+)\/replies$/);
    if (r && req.method === 'POST') return this.reply(Number(r[1]), body, u);
    if (path === '/api/react') return this.react(body, u);
    if (path === '/api/report') return this.report(body, u);
    if (path === '/api/media' && req.method === 'POST') return this.upload(req, u);
    if (path.startsWith('/api/mod/')) return this.mod(path.slice(9), req.method, body, url, u);
    return json({ error: 'not-found' }, 404);
  }

  /** A player signed in: kept with GitHub's current name and picture; the owner is named once. */
  seen(user) {
    const now = Date.now();
    const role = user.login.toLowerCase() === String(this.env.OWNER_LOGIN ?? '').toLowerCase() ? 'owner' : null;
    this.sql.exec(
      `INSERT INTO users (id, login, avatar, joined, role) VALUES (?, ?, ?, ?, COALESCE(?, 'player'))
       ON CONFLICT (id) DO UPDATE SET login = excluded.login, avatar = excluded.avatar, role = COALESCE(?, users.role)`,
      user.id, user.login, user.avatar, now, role, role,
    );
    return json(this.status(user.id));
  }

  status(id) {
    const u = this.user(id);
    if (!u) return { role: 'player', mute_until: 0, ban_until: 0, words: this.rules().words, blocked: this.rules().blocked };
    return { role: u.role, mute_until: u.mute_until, ban_until: u.ban_until, ...this.rules() };
  }

  /** The recent posts of a player, for automod's flood and repeat checks. */
  recentOf(id) {
    const since = Date.now() - 60_000;
    return this.sql
      .exec(
        `SELECT title || ' ' || body AS text, created AS at FROM threads WHERE author = ? AND created > ?
         UNION ALL SELECT body AS text, created AS at FROM replies WHERE author = ? AND created > ? ORDER BY at`,
        id, since, id, since,
      )
      .toArray();
  }

  /** Automod over a post; a refusal answered, with the ladder's step when it was a strike. */
  async screen(u, text) {
    const verdict = judge(text, { recent: this.recentOf(u.id), ...this.rules() });
    if (verdict.ok) return null;
    const step = verdict.strike ? await this.strike(u.id, verdict.rule) : null;
    return json({ error: 'automod', rule: verdict.rule, detail: verdict.detail ?? null, step }, 422);
  }

  media(list, u) {
    if (!Array.isArray(list)) return [];
    return list
      .filter((id) => typeof id === 'string')
      .slice(0, 4)
      .filter((id) => this.sql.exec('SELECT 1 FROM media WHERE id = ? AND owner = ?', id, u.id).toArray().length);
  }

  listThreads(url, u) {
    const before = Number(url.searchParams.get('before')) || Number.MAX_SAFE_INTEGER;
    const tag = url.searchParams.get('tag');
    const q = (url.searchParams.get('q') ?? '').trim();
    const shown = this.isMod(u) ? '' : 'AND hidden = 0';
    const rows = this.sql
      .exec(
        `SELECT * FROM threads WHERE bumped < ? ${shown} ${tag ? 'AND tag = ?' : ''} ${q ? 'AND (title LIKE ? OR body LIKE ?)' : ''}
         ORDER BY pinned DESC, bumped DESC LIMIT 30`,
        ...[before, ...(tag ? [tag] : []), ...(q ? [`%${q}%`, `%${q}%`] : [])],
      )
      .toArray();
    return json({
      threads: rows.map((t) => ({
        id: t.id, title: t.title, excerpt: t.body.slice(0, 180), tag: t.tag, created: t.created, bumped: t.bumped,
        replies: t.replies, hidden: !!t.hidden, pinned: !!t.pinned, author: this.author(t.author), reactions: this.reactionsOf(`t${t.id}`),
      })),
    });
  }

  async newThread(b, u) {
    const why = this.barred(u);
    if (why) return json({ error: why }, 403);
    const title = String(b.title ?? '').trim().slice(0, 140);
    const text = String(b.body ?? '').trim();
    const tag = TAGS.includes(b.tag) ? b.tag : 'general';
    if (title.length < 4) return json({ error: 'title-short' }, 400);
    const refused = await this.screen(u, `${title}\n${text}`);
    if (refused) return refused;
    const now = Date.now();
    const row = this.sql
      .exec('INSERT INTO threads (author, title, body, tag, media, created, bumped) VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id', u.id, title, text, tag, JSON.stringify(this.media(b.media, u)), now, now)
      .one();
    return json({ id: row.id });
  }

  getThread(id, u) {
    const t = this.sql.exec('SELECT * FROM threads WHERE id = ?', id).toArray()[0];
    if (!t || (t.hidden && !this.isMod(u))) return json({ error: 'not-found' }, 404);
    const shown = this.isMod(u) ? '' : 'AND hidden = 0';
    const replies = this.sql.exec(`SELECT * FROM replies WHERE thread = ? ${shown} ORDER BY id LIMIT 500`, id).toArray();
    return json({
      thread: { id: t.id, title: t.title, body: t.body, tag: t.tag, media: JSON.parse(t.media), created: t.created, hidden: !!t.hidden, pinned: !!t.pinned, author: this.author(t.author), reactions: this.reactionsOf(`t${t.id}`) },
      replies: replies.map((r) => ({ id: r.id, body: r.body, media: JSON.parse(r.media), created: r.created, hidden: !!r.hidden, author: this.author(r.author), reactions: this.reactionsOf(`r${r.id}`) })),
    });
  }

  async reply(thread, b, u) {
    const why = this.barred(u);
    if (why) return json({ error: why }, 403);
    if (!this.sql.exec('SELECT 1 FROM threads WHERE id = ? AND hidden = 0', thread).toArray().length) return json({ error: 'not-found' }, 404);
    const text = String(b.body ?? '').trim();
    const refused = await this.screen(u, text);
    if (refused) return refused;
    const now = Date.now();
    const row = this.sql.exec('INSERT INTO replies (thread, author, body, media, created) VALUES (?, ?, ?, ?, ?) RETURNING id', thread, u.id, text, JSON.stringify(this.media(b.media, u)), now).one();
    this.sql.exec('UPDATE threads SET replies = replies + 1, bumped = ? WHERE id = ?', now, thread);
    return json({ id: row.id });
  }

  react(b, u) {
    if (this.barred(u)) return json({ error: this.barred(u) }, 403);
    const emoji = ['👍', '❤️', '😂', '🔥', '😮', '😢'].includes(b.emoji) ? b.emoji : null;
    if (!emoji || !/^[tr]\d+$/.test(String(b.target))) return json({ error: 'bad-request' }, 400);
    const had = this.sql.exec('SELECT 1 FROM reactions WHERE target = ? AND user = ? AND emoji = ?', b.target, u.id, emoji).toArray().length;
    if (had) this.sql.exec('DELETE FROM reactions WHERE target = ? AND user = ? AND emoji = ?', b.target, u.id, emoji);
    else this.sql.exec('INSERT INTO reactions VALUES (?, ?, ?)', b.target, u.id, emoji);
    return json({ reactions: this.reactionsOf(b.target) });
  }

  /** A report; three players reporting the same post hide it until a moderator looks. */
  report(b, u) {
    if (!u) return json({ error: 'sign-in' }, 401);
    const target = String(b.target ?? '');
    if (!/^[tr]\d+$/.test(target)) return json({ error: 'bad-request' }, 400);
    this.sql.exec('INSERT OR IGNORE INTO reports VALUES (?, ?, ?, ?)', target, u.id, String(b.reason ?? '').slice(0, 300), Date.now());
    const n = this.sql.exec('SELECT COUNT(*) AS n FROM reports WHERE target = ?', target).one().n;
    if (n >= HIDE_AT_REPORTS) this.setHidden(target, true, 'reports');
    return json({ ok: true });
  }

  setHidden(target, hidden, actor) {
    const table = target[0] === 't' ? 'threads' : 'replies';
    this.sql.exec(`UPDATE ${table} SET hidden = ? WHERE id = ?`, hidden ? 1 : 0, Number(target.slice(1)));
    this.log(actor, hidden ? 'hide' : 'unhide', target);
  }

  async upload(req, u) {
    const why = this.barred(u);
    if (why) return json({ error: why }, 403);
    const bytes = new Uint8Array(await req.arrayBuffer());
    const week = Date.now() - 7 * DAY;
    const used = this.sql.exec('SELECT COALESCE(SUM(size), 0) AS n FROM media WHERE owner = ? AND at > ?', u.id, week).one().n;
    const ok = accept(bytes, { usedThisWeek: used });
    if (!ok.ok) return json({ error: 'file', why: ok.why }, 422);
    const id = (ok.kind === 'log' ? 'log-' : '') + crypto.randomUUID().replace(/-/g, '');
    this.sql.exec('INSERT INTO media VALUES (?, ?, ?, ?, ?, ?)', id, u.id, ok.kind, bytes.length, Date.now(), bytes.buffer);
    return json({ id, kind: ok.kind, url: `/media/${id}` });
  }

  getMedia(id) {
    const row = this.sql.exec('SELECT kind, data FROM media WHERE id = ?', id).toArray()[0];
    if (!row) return new Response('gone', { status: 404 });
    const name = row.kind === 'log' ? { 'Content-Disposition': `attachment; filename="${id}.log.gz"` } : {};
    return new Response(row.data, { headers: { 'Content-Type': KINDS[row.kind].type, 'Cache-Control': 'public, max-age=604800, immutable', 'X-Content-Type-Options': 'nosniff', ...name } });
  }

  // ---------- moderation (owner and moderators) ----------

  async mod(action, method, b, url, u) {
    if (!this.isMod(u)) return json({ error: 'forbidden' }, 403);
    const now = Date.now();
    switch (action) {
      case 'reports': {
        const rows = this.sql.exec("SELECT target, COUNT(*) AS n, MAX(created) AS last, GROUP_CONCAT(reason, ' | ') AS reasons FROM reports GROUP BY target ORDER BY last DESC LIMIT 100").toArray();
        return json({ reports: rows });
      }
      case 'hide':
      case 'unhide':
        this.setHidden(String(b.target), action === 'hide', u.login);
        if (action === 'unhide') this.sql.exec('DELETE FROM reports WHERE target = ?', String(b.target));
        return json({ ok: true });
      case 'pin':
        this.sql.exec('UPDATE threads SET pinned = ? WHERE id = ?', b.pinned ? 1 : 0, Number(b.id));
        return json({ ok: true });
      case 'mute':
      case 'ban': {
        const target = this.sql.exec('SELECT * FROM users WHERE login = ? COLLATE NOCASE', String(b.login)).toArray()[0];
        if (!target || target.role === 'owner') return json({ error: 'no-user' }, 404);
        const until = now + Math.max(1, Number(b.minutes) || 60) * 60_000;
        this.sql.exec(`UPDATE users SET ${action}_until = ? WHERE id = ?`, until, target.id);
        this.log(u.login, action, target.login, `${b.minutes} min`);
        await this.tellRooms({ t: 'user', id: target.id, mute_until: action === 'mute' ? until : target.mute_until, ban_until: action === 'ban' ? until : target.ban_until });
        return json({ ok: true, until });
      }
      case 'unban': {
        const target = this.sql.exec('SELECT * FROM users WHERE login = ? COLLATE NOCASE', String(b.login)).toArray()[0];
        if (!target) return json({ error: 'no-user' }, 404);
        this.sql.exec("UPDATE users SET mute_until = 0, ban_until = 0, strikes = '[]' WHERE id = ?", target.id);
        this.log(u.login, 'unban', target.login);
        await this.tellRooms({ t: 'user', id: target.id, mute_until: 0, ban_until: 0 });
        return json({ ok: true });
      }
      case 'role': {
        if (u.role !== 'owner') return json({ error: 'forbidden' }, 403);
        const role = b.role === 'mod' ? 'mod' : 'player';
        this.sql.exec("UPDATE users SET role = ? WHERE login = ? COLLATE NOCASE AND role != 'owner'", role, String(b.login));
        this.log(u.login, 'role', b.login, role);
        return json({ ok: true });
      }
      case 'rules': {
        if (method === 'POST') {
          const clean = (list) => (Array.isArray(list) ? [...new Set(list.map((w) => String(w).trim().toLowerCase()).filter(Boolean))].slice(0, 2000) : null);
          if (clean(b.words)) this.setConfig('words', clean(b.words));
          if (clean(b.blocked)) this.setConfig('blocked', clean(b.blocked));
          this.log(u.login, 'rules', 'automod');
          await this.tellRooms({ t: 'rules', ...this.rules() });
        }
        return json(this.rules());
      }
      case 'stats': {
        const n = (q) => this.sql.exec(q).one().n;
        return json({
          bytes: this.ctx.storage.sql.databaseSize, quota: 5 * 1024 ** 3,
          users: n('SELECT COUNT(*) AS n FROM users'), threads: n('SELECT COUNT(*) AS n FROM threads'),
          replies: n('SELECT COUNT(*) AS n FROM replies'), media: n('SELECT COUNT(*) AS n FROM media'),
          media_bytes: n('SELECT COALESCE(SUM(size), 0) AS n FROM media'),
        });
      }
      case 'log':
        return json({ log: this.sql.exec('SELECT * FROM modlog ORDER BY at DESC LIMIT 200').toArray() });
      default:
        return json({ error: 'not-found' }, 404);
    }
  }

  /** Once a day: expired files go, and the oldest when the store fills (`media.sweep`). */
  async alarm() {
    const files = this.sql.exec('SELECT id, kind, size, at FROM media').toArray();
    const gone = sweep(files, { quota: 5 * 1024 ** 3 - (this.ctx.storage.sql.databaseSize - files.reduce((n, f) => n + f.size, 0)) });
    for (const id of gone) this.sql.exec('DELETE FROM media WHERE id = ?', id);
    if (gone.length) this.log('sweep', 'media', gone.length);
    await this.ctx.storage.setAlarm(Date.now() + DAY);
  }
}
