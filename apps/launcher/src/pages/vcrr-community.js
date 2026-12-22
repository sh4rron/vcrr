// The Community tab: live chat rooms and threads from VCRR's own server (community/ in the repo).
// Nothing runs until the tab is opened; the chat socket closes when the tab is left, and the
// whole window is destroyed while the game runs, so none of this touches the game's frames.
'use strict';

/** Where the community server answers (`npx wrangler deploy` prints it). Empty: not set up yet. */
const COMMUNITY_SERVER = 'https://vcrr-community.sh4rron.workers.dev';
const CM_ROOMS = ['general', 'help', 'bugs', 'showcase'];
const CM_TAGS = ['general', 'help', 'bug', 'performance', 'showcase', 'guide'];
const CM_REACTS = ['👍', '❤️', '😂', '🔥', '😮', '😢'];
const CM_KEY = 'vcrr.community';

// ---------- pure helpers (also loaded by the tests under Node) ----------

const CM_MENTION_RE = /(^|[^A-Za-z0-9_-])@([A-Za-z0-9](?:[A-Za-z0-9-]{0,38}))/g;

/** Unique lowercase logins mentioned via @username (skips email addresses). */
function cmMentions(text) {
  const seen = new Set();
  for (const m of String(text || '').matchAll(CM_MENTION_RE)) {
    seen.add(m[2].toLowerCase());
  }
  return [...seen];
}

/** Whether `text` tags `meLogin` via @mention (case-insensitive). */
function cmMentionsMe(text, meLogin) {
  return !!meLogin && cmMentions(text).includes(String(meLogin).toLowerCase());
}

/** Active @mention token right before the cursor for composer autocomplete, or null. */
function cmMentionQuery(value, cursor) {
  const s = String(value || '');
  const pos = cursor == null ? s.length : cursor;
  const before = s.slice(0, pos);
  const m = before.match(/(?:^|[\s(])@([A-Za-z0-9-]{0,39})$/);
  if (!m) return null;
  const start = before.length - m[1].length - 1;
  return { start, end: before.length, query: m[1].toLowerCase() };
}

/** Escapes plain text and turns @mentions into clickable spans. */
function cmHighlightMentions(text, escape, meLogin) {
  const s = String(text);
  const me = meLogin ? String(meLogin).toLowerCase() : '';
  let out = '';
  let last = 0;
  for (const m of s.matchAll(CM_MENTION_RE)) {
    const at = m.index + m[1].length;
    const user = m[2];
    out += escape(s.slice(last, at));
    const cls = me && user.toLowerCase() === me ? 'cm-mention me' : 'cm-mention';
    out += `<span class="${cls}" data-user="${escape(user)}">@${escape(user)}</span>`;
    last = at + 1 + user.length;
  }
  return out + escape(s.slice(last));
}

/** Escaped text with http(s) links as anchors and @mentions as profile pills. */
function cmLinkify(text, escape, meLogin) {
  const s = String(text);
  let out = '';
  let last = 0;
  for (const m of s.matchAll(/https?:\/\/[^\s<>"')]+/gi)) {
    out += cmHighlightMentions(s.slice(last, m.index), escape, meLogin);
    out += `<a data-href="${escape(m[0])}">${escape(m[0])}</a>`;
    last = m.index + m[0].length;
  }
  return out + cmHighlightMentions(s.slice(last), escape, meLogin);
}

/** A YouTube link's video id, for its thumbnail. */
function cmYoutubeId(url) {
  try {
    const u = new URL(url);
    const host = u.hostname.replace(/^www\.|^m\./, '');
    if (host === 'youtu.be') return u.pathname.slice(1).split('/')[0] || null;
    if (host === 'youtube.com') return u.searchParams.get('v') || (u.pathname.match(/^\/(?:shorts|live|embed)\/([\w-]+)/) || [])[1] || null;
  } catch { /* not a link */ }
  return null;
}

/** Whether two messages from one author close in time show as one block. */
function cmJoined(prev, m) {
  return !!prev && prev.author.id === m.author.id && m.at - prev.at < 5 * 60_000 && !m.reply;
}



// ---------- the tab ----------
// Ported from vcrr/apps/launcher/ui/community.js
export function initVcrrCommunity() {
  const invoke = window.__TAURI__?.core?.invoke ?? (() => Promise.resolve(null));
  const __i18n = {
  "cm.chat": "Chat",
  "cm.threads": "Threads",
  "cm.mod": "Moderation",
  "cm.signin": "Sign in with GitHub",
  "cm.signout": "Sign out",
  "cm.signin.t": "Sign in with GitHub",
  "cm.signin.s": "Open GitHub and type this code (it is copied for you). Your name and picture come from GitHub, and you stay signed in on this PC.",
  "cm.signin.open": "Open GitHub",
  "cm.signin.wait": "Waiting for GitHub…",
  "cm.hello": "Signed in as {0}",
  "cm.read": "Sign in to write. Reading needs no account.",
  "cm.say": "Message #{0}",
  "cm.online": "{0} here",
  "cm.reply": "Reply",
  "cm.delete": "Delete",
  "cm.replying": "Replying to {0}",
  "cm.attach": "Send a picture",
  "cm.gif": "GIF",
  "cm.log": "Send my last game log",
  "cm.nolog": "No game log yet: play once first.",
  "cm.gif.search": "Search GIFs",
  "cm.nogif": "No GIFs found.",
  "cm.offline": "Can’t reach the community server. Retrying…",
  "cm.soon": "The community server is not set up yet. It arrives with an update.",
  "cm.empty": "Nothing here yet. Say hi!",
  "cm.loading": "Loading…",
  "cm.new": "New thread",
  "cm.title": "Title",
  "cm.title.short": "The title is too short.",
  "cm.body": "What’s up? For help, add your GPU, settings and your log.",
  "cm.post": "Post",
  "cm.cancel": "Cancel",
  "cm.search": "Search threads",
  "cm.all": "All",
  "cm.back": "Back",
  "cm.write": "Write a reply",
  "cm.report": "Report",
  "cm.reported": "Reported. Thanks.",
  "cm.open": "Open",
  "cm.room.general": "general",
  "cm.room.help": "help",
  "cm.room.bugs": "bugs",
  "cm.room.showcase": "showcase",
  "cm.topic.general": "Chat about anything VCRR: builds, settings, the game.",
  "cm.topic.help": "Stuck? Ask here: setup, crashes, performance.",
  "cm.topic.bugs": "Found a bug? Your GPU, driver, what happened, and the log.",
  "cm.topic.showcase": "Screenshots, clips and benchmarks of your best runs.",
  "cm.ingame": "In game",
  "cm.listening": "Listening on Spotify",
  "cm.joined": "Joined {0}",
  "cm.posts": "{0} threads, {1} replies",
  "cm.github": "GitHub profile",
  "cm.spotify": "Show what I’m listening to on Spotify",
  "cm.spotify.d": "The song, artist and time Spotify shows in Windows’ media controls, nothing else.",
  "cm.tag.general": "General",
  "cm.tag.help": "Help",
  "cm.tag.bug": "Bug",
  "cm.tag.performance": "Performance",
  "cm.tag.showcase": "Showcase",
  "cm.tag.guide": "Guide",
  "cm.role.owner": "Dev",
  "cm.role.mod": "Mod",
  "cm.mod.usage": "Storage: {0} of {1}",
  "cm.mod.counts": "{0} players, {1} threads, {2} replies, {3} files",
  "cm.mod.users": "Mute or ban",
  "cm.mod.login": "GitHub name",
  "cm.mod.mute": "Mute",
  "cm.mod.ban": "Ban",
  "cm.mod.unban": "Lift",
  "cm.mod.makemod": "Make moderator",
  "cm.mod.nouser": "No player with that name.",
  "cm.mod.reports": "Reports",
  "cm.mod.log": "Moderation log",
  "cm.mod.words": "Blocked words, one per line",
  "cm.mod.hosts": "Blocked sites, one per line",
  "cm.mod.save": "Save",
  "cm.mod.hide": "Hide",
  "cm.mod.unhide": "Show again",
  "cm.notif.reply": "{0} replied to you in #{1}",
  "cm.notif.mention": "{0} mentioned you in #{1}",
  "cm.notif.media": "Sent an attachment"
};
  const t = (k, ...vals) => {
    let s = __i18n[k] || k;
    vals.forEach((v, i) => { s = s.replaceAll('{' + i + '}', String(v ?? '')); });
    if (vals.length === 1 && typeof vals[0] === 'object' && vals[0] !== null) {
      for (const [a, b] of Object.entries(vals[0])) s = s.replaceAll('{' + a + '}', String(b));
    }
    return s;
  };
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const $ = (id) => document.getElementById(id);
  const $$ = (sel) => Array.from(document.querySelectorAll(sel));
  const toast = (msg) => {
    const note = document.getElementById('cm-note');
    if (note) { note.textContent = String(msg); note.classList.remove('hidden'); setTimeout(() => note.classList.add('hidden'), 3000); }
  };
  const lang = navigator.language || 'en';
  const icon = (name, cls = 'ic') => {
    const map = {
      'i-github': '<svg class="' + cls + '" viewBox="0 0 16 16" fill="currentColor"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0016 8c0-4.42-3.58-8-8-8z"/></svg>',
      'i-music': '<svg class="' + cls + '" viewBox="0 0 16 16" fill="currentColor"><path d="M9 13c0 1.105-1.12 2-2.5 2S4 14.105 4 13s1.12-2 2.5-2 2.5.895 2.5 2z"/><path fill-rule="evenodd" d="M9 3v10H8V3h1z"/><path d="M8 2.82a1 1 0 01.804-.98l3-.6A1 1 0 0113 2.22V4L8 5V2.82z"/></svg>',
      'i-reply': '<svg class="' + cls + '" viewBox="0 0 16 16" fill="currentColor"><path d="M6.598 5.013a.144.144 0 01.202.134V6.3a.5.5 0 00.5.5c.667 0 2.013.005 3.3.822.984.624 1.99 1.76 2.595 3.876-1.02-.983-2.185-1.516-3.205-1.799a8.74 8.74 0 00-1.921-.306 7.404 7.404 0 00-.798.008h-.013l-.005.001h-.001L7.3 9.9l-.05-.498a.5.5 0 00-.45.498v1.153c0 .108-.11.176-.202.134L2.614 8.254a.503.503 0 00-.042-.028.147.147 0 010-.252.499.499 0 00.042-.028l3.984-2.933z"/></svg>',
      'i-trash': '<svg class="' + cls + '" viewBox="0 0 16 16" fill="currentColor"><path d="M5.5 5.5A.5.5 0 016 6v6a.5.5 0 01-1 0V6a.5.5 0 01.5-.5zm2.5 0a.5.5 0 01.5.5v6a.5.5 0 01-1 0V6a.5.5 0 01.5-.5zm3 .5a.5.5 0 00-1 0v6a.5.5 0 001 0V6z"/><path fill-rule="evenodd" d="M14.5 3a1 1 0 01-1 1H13v9a2 2 0 01-2 2H5a2 2 0 01-2-2V4h-.5a1 1 0 01-1-1V2a1 1 0 011-1H6a1 1 0 011-1h2a1 1 0 011 1h3.5a1 1 0 011 1v1zM4.118 4L4 4.059V13a1 1 0 001 1h6a1 1 0 001-1V4.059L11.882 4H4.118zM2.5 3V2h11v1h-11z"/></svg>',
    };
    return map[name] || '<span class="' + cls + '">•</span>';
  };
  const el = (tag, cls, html) => { const n = document.createElement(tag); if (cls) n.className = cls; if (html !== undefined) n.innerHTML = html; return n; };
  const T = window.__TAURI__;

  const C = {
    session: null, me: null, tab: 'chat', room: 'general',
    socks: {}, retries: {}, retryTimers: {}, roomMsgs: {}, roomAuthors: {}, roomOnline: {},
    knownUsers: new Map(), mentionState: null, mentionIdx: 0,
    msgs: [], unread: {}, reply: null, attach: [], formAttach: [], thread: null, shown: false, up: null,
    presence: {}, spotify: true, online: 0,
  };
  try { Object.assign(C, JSON.parse(localStorage.getItem(CM_KEY) || '{}')); } catch { /* fresh */ }
  const keep = () => {
    localStorage.setItem(CM_KEY, JSON.stringify({ session: C.session, me: C.me, room: C.room, spotify: C.spotify }));
    // So the launcher can say "in game" while the game runs (this page is gone then).
    if (COMMUNITY_SERVER) invoke('presence_config', { server: COMMUNITY_SERVER, token: C.session, spotify: C.spotify }).catch(() => {});
  };

  const api = async (path, { method = 'GET', body, raw } = {}) => {
    const headers = {};
    if (C.session) headers.Authorization = 'Bearer ' + C.session;
    if (body !== undefined && !raw) headers['Content-Type'] = 'application/json';
    const res = await fetch(COMMUNITY_SERVER + path, { method, headers, body: raw ? body : body === undefined ? undefined : JSON.stringify(body) });
    const data = await res.json().catch(() => ({}));
    if (res.status === 401 && C.session) signOut();
    if (!res.ok) throw Object.assign(new Error(data.error || res.status), { data });
    return data;
  };
  const when = ms => new Date(ms).toLocaleString(lang, { hour: '2-digit', minute: '2-digit', day: 'numeric', month: 'short' });
  const clock = ms => new Date(ms).toLocaleTimeString(lang, { hour: '2-digit', minute: '2-digit' });
  const ago = ms => {
    const s = (Date.now() - ms) / 1000;
    const f = new Intl.RelativeTimeFormat(lang, { numeric: 'auto' });
    if (s < 60) return f.format(0, 'second');
    if (s < 3600) return f.format(-Math.round(s / 60), 'minute');
    if (s < 86400) return f.format(-Math.round(s / 3600), 'hour');
    return f.format(-Math.round(s / 86400), 'day');
  };
  const avatar = (a, cls = 'cm-av') => {
    const u = a && a.login && !cls.includes('lg') ? ` data-user="${esc(a.login)}"` : '';
    return a && /^https:\/\//.test(a.avatar) ? `<img class="${cls}"${u} src="${esc(a.avatar)}&s=72" loading="lazy" alt="">` : `<span class="${cls}"${u}></span>`;
  };
  const role = a => a.role === 'owner' || a.role === 'mod' ? `<span class="cm-role">${esc(t('cm.role.' + a.role))}</span>` : '';
  /** The "in game" mark beside a name, kept current by [`pollPresence`]. */
  const game = a => `<span class="cm-ingame"${C.presence[a.id] && C.presence[a.id].game ? '' : ' hidden'} data-game="${a.id}">${esc(t('cm.ingame'))}</span>`;
  const name = a => `<b class="cm-name" data-user="${esc(a.login)}">${esc(a.login)}</b>`;
  const mediaUrl = id => {
    if (id.startsWith('gif:')) {
      const u = id.slice(4);
      return /^https:\/\//.test(u) ? u : '';
    }
    return `${COMMUNITY_SERVER}/media/${id}`;
  };

  /** Why a post was refused, in the player's words. */
  function refusal(d) {
    if (!d) return t('cm.offline');
    if (d.error === 'automod') {
      const step = d.step && d.step.action;
      const why = t('am.' + d.rule);
      if (step === 'mute') return why + ' ' + t('am.muted', clock(d.step.until));
      if (step === 'ban') return why + ' ' + t('am.banned', when(d.step.until));
      if (step === 'warn') return why + ' ' + t('am.warn');
      return why;
    }
    if (d.error === 'file') return t('f.' + d.why);
    if (d.error === 'muted' || d.error === 'banned') return t('am.' + d.error, d.until ? when(d.until) : '');
    if (d.error === 'sign-in') return t('cm.read');
    if (d.error === 'title-short') return t('cm.title.short');
    return t('cm.offline');
  }

  // ---------- sign-in (GitHub's device flow) ----------
  async function signIn() {
    if (!COMMUNITY_SERVER) return toast(t('cm.soon'));
    let start;
    try { start = await api('/auth/start', { method: 'POST' }); } catch { return toast(t('cm.offline')); }
    let open = true;
    sheet({ tone: 'ok', icon: 'i-github', title: t('cm.signin.t'), sub: t('cm.signin.s'),
      extra: `<div class="cm-code">${esc(start.user_code)}</div><p class="sub" id="cm-wait">${esc(t('cm.signin.wait'))}</p>`,
      actions: [{ label: t('cancel'), plain: true, run: () => { open = false; } },
        { label: t('cm.signin.open'), primary: true, keep: true, run: () => {
          navigator.clipboard && navigator.clipboard.writeText(start.user_code).catch(() => {});
          invoke('open_link', { name: start.verification_uri });
        } }] });
    let every = (start.interval || 5) * 1000;
    const until = Date.now() + (start.expires_in || 900) * 1000;
    while (open && Date.now() < until && $('scrim').classList.contains('on')) {
      await new Promise(r => setTimeout(r, every));
      let r;
      try { r = await api('/auth/poll', { method: 'POST', body: { device_code: start.device_code } }); } catch { continue; }
      if (r.interval) every = r.interval * 1000;
      if (r.error === 'access_denied' || r.error === 'expired_token') break;
      if (r.session) {
        C.session = r.session; C.me = r.user; keep();
        closeSheet(); toast(t('cm.hello', r.user.login));
        renderMe(); resetAllSockets(); if (C.tab === 'threads') loadThreads();
        return;
      }
    }
  }
  function signOut() {
    C.session = null; C.me = null; C.presence = {}; C.unread = {};
    keep(); updateBadges(); renderMe(); resetAllSockets();
  }
  function renderMe() {
    const box = $('cm-me');
    if (C.me) {
      box.innerHTML = `${avatar(C.me)}${name(C.me)}${role(C.me)}<button class="link" id="cm-out">${esc(t('cm.signout'))}</button>`;
      $('cm-out').onclick = signOut;
    } else {
      box.innerHTML = `<button class="btn primary small" id="cm-in">${icon('i-github', 'ic sm')}<span>${esc(t('cm.signin'))}</span></button>`;
      $('cm-in').onclick = signIn;
    }
    const mod = C.me && (C.me.role === 'owner' || C.me.role === 'mod');
    $('cm-tab-mod').classList.toggle('hidden', !mod);
    $('cm-text').disabled = !C.me;
    $('cm-text').placeholder = C.me ? t('cm.say', C.room) : t('cm.read');
  }

  // ---------- chat ----------
  function rememberUser(a, at) {
    if (!a || !a.login) return;
    const key = a.login.toLowerCase();
    const prev = C.knownUsers.get(key);
    C.knownUsers.set(key, {
      id: a.id, login: a.login, avatar: a.avatar || (prev && prev.avatar) || '',
      role: a.role || (prev && prev.role) || '', at: Math.max(at || 0, prev ? prev.at : 0),
    });
  }
  function recordAuthor(room, id, authorId) {
    let map = C.roomAuthors[room];
    if (!map) map = C.roomAuthors[room] = new Map();
    map.set(id, authorId);
    if (map.size > 300) {
      const first = map.keys().next().value;
      if (first !== undefined) map.delete(first);
    }
  }
  function updateBadges() {
    const total = CM_ROOMS.reduce((n, r) => n + (C.unread[r] || 0), 0);
    const nav = $('nav-chat');
    if (nav) {
      nav.classList.toggle('hidden', total === 0);
      nav.textContent = total > 99 ? '99+' : String(total);
    }
    if (C.shown && C.tab === 'chat') {
      $$('#cm-rooms button').forEach(b => {
        const dot = b.querySelector('i');
        const has = !!C.unread[b.dataset.room];
        if (has && !dot) b.insertAdjacentHTML('beforeend', '<i></i>');
        else if (!has && dot) dot.remove();
      });
    }
  }
  function clearUnread(room) {
    if (!C.unread[room]) return;
    delete C.unread[room];
    updateBadges();
  }
  function activeWs() { return C.socks[C.room] || null; }
  function renderRooms() {
    $('cm-rooms').innerHTML = CM_ROOMS.map(r => `<button data-room="${r}" class="${r === C.room ? 'on' : ''}">${icon('i-hash', 'ic sm')}<span>${esc(t('cm.room.' + r))}</span>${C.unread[r] ? '<i></i>' : ''}</button>`).join('');
    $$('#cm-rooms button').forEach(b => b.onclick = () => switchRoom(b.dataset.room));
    $('cm-room-name').textContent = '# ' + t('cm.room.' + C.room);
    $('cm-topic').textContent = t('cm.topic.' + C.room);
    $('cm-topic').title = t('cm.topic.' + C.room);
    $('cm-text').placeholder = C.me ? t('cm.say', C.room) : t('cm.read');
  }
  function switchRoom(room) {
    if (!CM_ROOMS.includes(room)) return;
    C.room = room;
    C.reply = null;
    closeMentions();
    clearUnread(room);
    keep();
    renderRooms();
    renderReply();
    C.msgs = C.roomMsgs[room] || [];
    C.online = C.roomOnline[room] || 0;
    syncSockets();
    renderMsgs(true);
  }
  function note(text) {
    $('cm-note').textContent = text || '';
    $('cm-note').classList.toggle('hidden', !text);
  }
  function desiredRooms() {
    if (!COMMUNITY_SERVER) return [];
    if (C.me && C.session) return CM_ROOMS;
    if (C.shown && C.tab === 'chat' && !document.hidden) return [C.room];
    return [];
  }
  function connectRoom(room) {
    if (!COMMUNITY_SERVER || C.socks[room]) return;
    clearTimeout(C.retryTimers[room]);
    const q = C.session ? '?token=' + encodeURIComponent(C.session) : '';
    const ws = new WebSocket(COMMUNITY_SERVER.replace(/^http/, 'ws') + '/ws/' + room + q);
    C.socks[room] = ws;
    ws.onopen = () => {
      C.retries[room] = 0;
      if (room === C.room && C.shown && C.tab === 'chat') note('');
    };
    ws.onmessage = e => { try { onEvent(room, JSON.parse(e.data)); } catch { /* malformed frame */ } };
    ws.onclose = () => {
      if (C.socks[room] !== ws) return;
      delete C.socks[room];
      if (!desiredRooms().includes(room)) return;
      if (room === C.room && C.shown && C.tab === 'chat') note(t('cm.offline'));
      const wait = Math.min(30_000, 1000 * 2 ** (C.retries[room] = (C.retries[room] || 0) + 1));
      C.retryTimers[room] = setTimeout(() => { if (desiredRooms().includes(room)) connectRoom(room); }, wait);
    };
  }
  function disconnectRoom(room) {
    clearTimeout(C.retryTimers[room]);
    delete C.retryTimers[room];
    const ws = C.socks[room];
    if (ws) { delete C.socks[room]; ws.close(); }
  }
  function syncSockets() {
    if (!COMMUNITY_SERVER) { if (C.shown) note(t('cm.soon')); return; }
    const want = new Set(desiredRooms());
    for (const r of Object.keys(C.socks)) {
      if (!want.has(r)) disconnectRoom(r);
    }
    for (const r of want) connectRoom(r);
  }
  function resetAllSockets() {
    for (const r of Object.keys(C.socks)) disconnectRoom(r);
    C.roomMsgs = {}; C.roomAuthors = {}; C.roomOnline = {};
    C.msgs = []; C.reply = null; C.online = 0;
    if (C.shown && C.tab === 'chat') { renderMsgs(); renderReply(); }
    syncSockets();
  }
  function onEvent(room, e) {
    const viewing = C.shown && C.tab === 'chat' && room === C.room;
    if (e.t === 'hello') {
      C.roomMsgs[room] = e.history || [];
      C.roomOnline[room] = e.online || 0;
      for (const m of C.roomMsgs[room]) {
        recordAuthor(room, m.id, m.author.id);
        rememberUser(m.author, m.at);
      }
      if (e.me && C.me && e.me.role !== C.me.role) { C.me = { ...C.me, role: e.me.role }; keep(); renderMe(); }
      if (viewing) { C.msgs = C.roomMsgs[room]; C.online = C.roomOnline[room]; renderMsgs(true); }
    } else if (e.t === 'msg') {
      const stick = viewing && atBottom();
      const list = C.roomMsgs[room] || (C.roomMsgs[room] = []);
      list.push(e);
      const cap = viewing ? 300 : 80;
      if (list.length > cap) list.splice(0, list.length - cap);
      recordAuthor(room, e.id, e.author.id);
      rememberUser(e.author, e.at);
      if (viewing) { C.msgs = list; renderMsgs(stick); }
      if (C.me && e.author.id !== C.me.id) {
        const isReply = !!(e.reply && C.roomAuthors[room] && C.roomAuthors[room].get(e.reply) === C.me.id);
        const isMention = cmMentionsMe(e.text, C.me.login);
        if (isReply || isMention) {
          if (!viewing || document.hidden) {
            C.unread[room] = (C.unread[room] || 0) + 1;
            updateBadges();
          }
          const title = t(isReply ? 'cm.notif.reply' : 'cm.notif.mention', e.author.login, t('cm.room.' + room));
          const body = (e.text || '').trim().slice(0, 180) || (e.media && e.media.length ? t('cm.notif.media') : '');
          invoke('notify_chat', { title, body, room, activeRoom: viewing }).catch(() => {});
        }
      }
    } else if (e.t === 'deleted') {
      if (C.roomMsgs[room]) C.roomMsgs[room] = C.roomMsgs[room].filter(m => m.id !== e.id);
      if (viewing) { C.msgs = C.roomMsgs[room] || []; renderMsgs(); }
    } else if (e.t === 'refused' || e.t === 'error') {
      if (viewing) toast(refusal(e.t === 'refused' ? { error: 'automod', ...e } : e));
    } else if (e.t === 'you') {
      if (room === C.room || viewing) {
        if (e.ban_until > Date.now()) toast(t('am.banned', when(e.ban_until)));
        else if (e.mute_until > Date.now()) toast(t('am.muted', clock(e.mute_until)));
      }
    }
  }
  const atBottom = () => { const b = $('cm-msgs'); return b.scrollHeight - b.scrollTop - b.clientHeight < 80; };

  function previewHtml(url) {
    const yt = cmYoutubeId(url);
    let host = '';
    try { host = new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; }
    const img = yt ? `<img src="https://i.ytimg.com/vi/${esc(yt)}/mqdefault.jpg" loading="lazy" alt="">` : '';
    return `<div class="cm-prev" data-href="${esc(url)}">${img}<div><b>${esc(host)}</b><br><span>${esc(url)}</span></div></div>`;
  }
  function mediaHtml(list) {
    if (!list || !list.length) return '';
    return `<div class="cm-media">${list.map(id => id.startsWith('log-')
      ? `<span class="cm-filecard" data-href="${esc(mediaUrl(id))}">${icon('i-file', 'ic sm')} play.log.gz</span>`
      : `<img src="${esc(mediaUrl(id))}" loading="lazy" alt="" data-view="${esc(mediaUrl(id))}">`).join('')}</div>`;
  }
  function msgHtml(m, prev) {
    const joined = cmJoined(prev, m);
    const quoted = m.reply && C.msgs.find(x => x.id === m.reply);
    const mine = C.me && (m.author.id === C.me.id || C.me.role === 'owner' || C.me.role === 'mod');
    const ping = C.me && m.author.id !== C.me.id && ((quoted && quoted.author.id === C.me.id) || cmMentionsMe(m.text, C.me.login));
    return `<div class="cm-m${joined ? ' cont' : ''}${ping ? ' cm-ping' : ''}" data-id="${m.id}">${avatar(m.author)}
      <div class="cm-who">${name(m.author)}${role(m.author)}${game(m.author)}<time>${esc(clock(m.at))}</time></div>
      ${quoted ? `<div class="cm-quote">↪ ${esc(quoted.author.login)}: ${esc(quoted.text.slice(0, 120))}</div>` : ''}
      ${m.text ? `<div class="cm-body">${cmLinkify(m.text, esc, C.me && C.me.login)}</div>` : ''}
      ${mediaHtml(m.media)}${(m.previews || []).map(previewHtml).join('')}
      <div class="cm-tools">${C.me ? `<button data-reply="${m.id}">${esc(t('cm.reply'))}</button>` : ''}${mine ? `<button data-del="${m.id}">${esc(t('cm.delete'))}</button>` : ''}</div></div>`;
  }
  function renderMsgs(scroll) {
    const box = $('cm-msgs');
    const ws = activeWs();
    $('cm-online').textContent = ws && C.online ? t('cm.online', C.online) : '';
    if (!C.msgs.length) { box.innerHTML = `<div class="cm-sys">${esc(!COMMUNITY_SERVER ? t('cm.soon') : ws ? t('cm.empty') : t('cm.loading'))}</div>`; return; }
    box.innerHTML = C.msgs.map((m, i) => msgHtml(m, C.msgs[i - 1])).join('');
    if (scroll) box.scrollTop = box.scrollHeight;
  }
  function renderReply() {
    const m = C.reply && C.msgs.find(x => x.id === C.reply);
    $('cm-replying').classList.toggle('hidden', !m);
    if (m) $('cm-replying-t').textContent = t('cm.replying', m.author.login);
  }
  function freeAttach(list) {
    for (const a of list) { if (a.url) URL.revokeObjectURL(a.url); }
    list.length = 0;
  }
  function closeGifs() {
    $('cm-gifs').classList.add('hidden');
    $('cm-gif-grid').innerHTML = '';
  }
  function closeMentions() {
    C.mentionState = null;
    C.mentionIdx = 0;
    const box = $('cm-mentions');
    if (box) { box.classList.add('hidden'); box.innerHTML = ''; }
  }
  function mentionCandidates(q) {
    const self = C.me ? C.me.login.toLowerCase() : '';
    const all = [...C.knownUsers.values()].filter(u => u.login.toLowerCase() !== self);
    const hits = q ? all.filter(u => u.login.toLowerCase().includes(q)) : all;
    hits.sort((a, b) => {
      if (q) {
        const ap = a.login.toLowerCase().startsWith(q) ? 0 : 1;
        const bp = b.login.toLowerCase().startsWith(q) ? 0 : 1;
        if (ap !== bp) return ap - bp;
      }
      return (b.at || 0) - (a.at || 0);
    });
    return hits.slice(0, 6);
  }
  function applyMention(login) {
    const st = C.mentionState;
    if (!st) return;
    const x = $('cm-text');
    const insert = '@' + login + ' ';
    x.value = x.value.slice(0, st.start) + insert + x.value.slice(st.end);
    const pos = st.start + insert.length;
    x.setSelectionRange(pos, pos);
    closeMentions();
    growText();
    x.focus();
  }
  function updateMentions() {
    if (!C.me) return closeMentions();
    const x = $('cm-text');
    const st = cmMentionQuery(x.value, x.selectionStart);
    if (!st) return closeMentions();
    const list = mentionCandidates(st.query);
    if (!list.length) return closeMentions();
    C.mentionState = { ...st, list };
    if (C.mentionIdx >= list.length) C.mentionIdx = 0;
    const box = $('cm-mentions');
    box.innerHTML = list.map((u, i) => `<button type="button" role="option" class="${i === C.mentionIdx ? 'on' : ''}" data-pick-mention="${esc(u.login)}">${avatar(u, 'cm-av sm')}<b>@${esc(u.login)}</b>${role(u)}</button>`).join('');
    box.classList.remove('hidden');
    box.querySelectorAll('[data-pick-mention]').forEach(b => {
      b.onmousedown = ev => { ev.preventDefault(); applyMention(b.dataset.pickMention); };
    });
  }
  function send() {
    const text = $('cm-text').value;
    if (!C.me) return signIn();
    if (!text.trim() && !C.attach.length) return;
    const ws = activeWs();
    if (!ws || ws.readyState !== 1) return toast(t('cm.offline'));
    ws.send(JSON.stringify({ t: 'say', text, media: C.attach.map(a => a.id), reply: C.reply }));
    $('cm-text').value = ''; closeMentions(); growText();
    freeAttach(C.attach); C.reply = null; renderAttach('cm-attach', C.attach); renderReply();
  }
  function growText() {
    const x = $('cm-text');
    x.style.height = 'auto';
    x.style.height = Math.min(140, x.scrollHeight + 2) + 'px';
  }

  // ---------- files ----------
  /** A picture made small before it leaves: WebP, at most 1920 px wide. GIFs go as they are. */
  async function shrink(file) {
    if (file.type === 'image/gif') return file;
    const bmp = await createImageBitmap(file);
    const scale = Math.min(1, 1920 / bmp.width);
    const c = document.createElement('canvas');
    c.width = Math.round(bmp.width * scale); c.height = Math.round(bmp.height * scale);
    c.getContext('2d').drawImage(bmp, 0, 0, c.width, c.height);
    bmp.close();
    for (const q of [0.85, 0.7, 0.5]) {
      const blob = await new Promise(r => c.toBlob(r, 'image/webp', q));
      if (blob && blob.size < 1_900_000) return blob;
    }
    return null;
  }
  async function upload(blob, kind, list, boxId) {
    if (!C.me) return signIn();
    if (list.length >= 4) return;
    try {
      const r = await api('/api/media', { method: 'POST', body: blob, raw: true });
      list.push({ id: r.id, kind, url: kind === 'log' ? '' : URL.createObjectURL(blob) });
      renderAttach(boxId, list);
    } catch (e) { toast(refusal(e.data)); }
  }
  async function pickPicture(list, boxId) {
    const input = $('cm-file');
    input.value = '';
    input.onchange = async () => {
      const f = input.files[0];
      if (!f) return;
      const blob = await shrink(f).catch(() => null);
      if (!blob) return toast(t('f.too-big'));
      upload(blob, 'picture', list, boxId);
    };
    input.click();
  }
  async function sendLog(list, boxId) {
    if (!C.me) return signIn();
    const text = await invoke('last_log');
    if (!text) return toast(t('cm.nolog'));
    const gz = await new Response(new Blob([text]).stream().pipeThrough(new CompressionStream('gzip'))).blob();
    if (gz.size > 1_900_000) return toast(t('f.too-big'));
    upload(gz, 'log', list, boxId);
  }
  function renderAttach(boxId, list) {
    const box = $(boxId);
    box.classList.toggle('hidden', !list.length && boxId === 'cm-attach');
    box.innerHTML = list.map((a, i) => `<span class="cm-chip">${a.url ? `<img src="${esc(a.url)}" alt="">` : icon('i-file', 'ic sm') + ' play.log'}<button data-i-rm="${i}">&times;</button></span>`).join('');
    box.querySelectorAll('[data-i-rm]').forEach(b => b.onclick = () => {
      const [removed] = list.splice(Number(b.dataset.iRm), 1);
      if (removed && removed.url) URL.revokeObjectURL(removed.url);
      renderAttach(boxId, list);
    });
  }

  // ---------- GIFs ----------
  let gifTimer;
  async function gifs(q) {
    const grid = $('cm-gif-grid');
    try {
      const r = await api('/api/gifs?q=' + encodeURIComponent(q || ''));
      grid.innerHTML = r.gifs.map(g => `<img src="${esc(g.preview)}" data-gif="${esc(g.url)}" loading="lazy" alt="">`).join('') || `<div class="cm-sys">${esc(t('cm.nogif'))}</div>`;
      grid.querySelectorAll('[data-gif]').forEach(img => img.onclick = () => {
        const ws = activeWs();
        if (ws && ws.readyState === 1) ws.send(JSON.stringify({ t: 'say', text: '', media: ['gif:' + img.dataset.gif], reply: C.reply }));
        closeGifs();
      });
    } catch { grid.innerHTML = `<div class="cm-sys">${esc(t('cm.nogif'))}</div>`; }
  }

  // ---------- threads ----------
  function tagOptions(sel, all) {
    sel.innerHTML = (all ? `<option value="">${esc(t('cm.all'))}</option>` : '') + CM_TAGS.map(g => `<option value="${g}">${esc(t('cm.tag.' + g))}</option>`).join('');
  }
  function reactsHtml(target, reactions) {
    return `<div class="cm-reacts" data-target="${target}">${CM_REACTS.map(e => `<button data-emoji="${e}" class="${reactions[e] ? 'n' : ''}">${e}${reactions[e] ? ' ' + reactions[e] : ''}</button>`).join('')}<button class="link" data-report="${target}">${esc(t('cm.report'))}</button></div>`;
  }
  async function loadThreads() {
    if (!COMMUNITY_SERVER) return note(t('cm.soon'));
    $('cm-thread').classList.add('hidden'); $('cm-form').classList.add('hidden'); $('cm-list').classList.remove('hidden');
    const q = $('cm-q').value.trim();
    const tag = $('cm-tag').value;
    $('cm-list').innerHTML = `<div class="cm-sys">${esc(t('cm.loading'))}</div>`;
    try {
      const r = await api(`/api/threads?${new URLSearchParams({ ...(q ? { q } : {}), ...(tag ? { tag } : {}) })}`);
      note('');
      $('cm-list').innerHTML = r.threads.map(th => `<div class="cm-t${th.hidden ? ' cm-hidden-post' : ''}" data-thread="${th.id}">${avatar(th.author)}
        <div><h4>${th.pinned ? '📌 ' : ''}${esc(th.title)}</h4><div class="sub">${esc(th.excerpt)}</div>
        <div class="cm-meta"><span class="cm-tag ${th.tag}">${esc(t('cm.tag.' + th.tag))}</span>${name(th.author)}${role(th.author)}${game(th.author)}<span>${esc(ago(th.bumped))}</span></div></div>
        <div class="cm-count">💬 ${th.replies}</div></div>`).join('') || `<div class="cm-sys">${esc(t('cm.empty'))}</div>`;
    } catch { note(t('cm.offline')); $('cm-list').innerHTML = ''; }
  }
  async function openThread(id) {
    $('cm-list').classList.add('hidden'); $('cm-form').classList.add('hidden');
    const box = $('cm-thread');
    box.classList.remove('hidden');
    box.innerHTML = `<div class="cm-sys">${esc(t('cm.loading'))}</div>`;
    let r;
    try { r = await api('/api/threads/' + id); } catch { box.innerHTML = `<div class="cm-sys">${esc(t('cm.offline'))}</div>`; return; }
    C.thread = id;
    const th = r.thread;
    const mod = C.me && (C.me.role === 'owner' || C.me.role === 'mod');
    const post = (p, target, op) => `<div class="cm-post${op ? ' op' : ''}${p.hidden ? ' cm-hidden-post' : ''}">
      <div class="cm-who">${avatar(p.author, 'cm-av sm')}${name(p.author)}${role(p.author)}${game(p.author)}<time>${esc(when(p.created))}</time>
      ${mod ? `<button class="link" data-mod-hide="${target}" data-hidden="${p.hidden ? 1 : 0}">${esc(t(p.hidden ? 'cm.mod.unhide' : 'cm.mod.hide'))}</button>` : ''}</div>
      ${op ? `<span class="cm-tag ${th.tag}">${esc(t('cm.tag.' + th.tag))}</span><h2>${esc(th.title)}</h2>` : ''}
      <div class="cm-body">${cmLinkify(p.body, esc, C.me && C.me.login)}</div>${mediaHtml(p.media)}
      ${reactsHtml(target, p.reactions)}</div>`;
    box.innerHTML = `<button class="link" id="cm-back">← ${esc(t('cm.back'))}</button>
      ${post(th, 't' + th.id, true)}${r.replies.map(p => post(p, 'r' + p.id)).join('')}
      <div class="card cm-form">${C.me ? `<textarea class="field area" id="cm-r-body" rows="3" data-ph="cm.write" placeholder="${esc(t('cm.write'))}"></textarea>
      <div class="cm-attach" id="cm-r-attach"></div>
      <div class="actions left"><button class="btn primary small" id="cm-r-post">${esc(t('cm.post'))}</button><button class="btn plain small" id="cm-r-pic">${icon('i-image', 'ic sm')}</button><button class="btn plain small" id="cm-r-log">${icon('i-file', 'ic sm')}</button></div>`
        : `<button class="btn primary small" id="cm-r-in">${esc(t('cm.signin'))}</button>`}</div>`;
    $('cm-back').onclick = loadThreads;
    if (!C.me) { $('cm-r-in').onclick = signIn; return; }
    const att = [];
    $('cm-r-pic').onclick = () => pickPicture(att, 'cm-r-attach');
    $('cm-r-log').onclick = () => sendLog(att, 'cm-r-attach');
    $('cm-r-post').onclick = async () => {
      try {
        await api(`/api/threads/${id}/replies`, { method: 'POST', body: { body: $('cm-r-body').value, media: att.map(a => a.id) } });
        openThread(id);
      } catch (e) { toast(refusal(e.data)); }
    };
  }
  function newThread() {
    if (!C.me) return signIn();
    $('cm-list').classList.add('hidden'); $('cm-thread').classList.add('hidden');
    $('cm-form').classList.remove('hidden');
    C.formAttach = []; renderAttach('cm-f-attach', C.formAttach);
  }
  async function postThread() {
    try {
      const r = await api('/api/threads', { method: 'POST', body: { title: $('cm-f-title').value, body: $('cm-f-body').value, tag: $('cm-f-tag').value, media: C.formAttach.map(a => a.id) } });
      $('cm-f-title').value = ''; $('cm-f-body').value = '';
      openThread(r.id);
    } catch (e) { toast(refusal(e.data)); }
  }

  // ---------- moderation ----------
  async function renderMod() {
    const box = $('cm-mod');
    box.innerHTML = `<div class="cm-sys">${esc(t('cm.loading'))}</div>`;
    let stats, reports, rules, log;
    try {
      [stats, reports, rules, log] = await Promise.all([api('/api/mod/stats'), api('/api/mod/reports'), api('/api/mod/rules'), api('/api/mod/log')]);
    } catch { box.innerHTML = `<div class="cm-sys">${esc(t('cm.offline'))}</div>`; return; }
    const gb = n => (n / 1024 ** 3).toFixed(2) + ' GB';
    const share = Math.min(1, stats.bytes / stats.quota);
    box.innerHTML = `<div class="cm-mod-grid">
      <div class="card"><h3>${esc(t('cm.mod.usage', gb(stats.bytes), gb(stats.quota)))}</h3><div class="cm-meter"><i style="width:${(share * 100).toFixed(1)}%;${share > 0.7 ? 'background:var(--orange)' : ''}"></i></div>
        <p class="sub">${esc(t('cm.mod.counts', stats.users, stats.threads, stats.replies, stats.media))}</p></div>
      <div class="card"><h3>${esc(t('cm.mod.users'))}</h3><div class="cm-bar"><input class="field" id="cm-m-login" data-ph="cm.mod.login" placeholder="${esc(t('cm.mod.login'))}"><input class="field" id="cm-m-min" type="number" value="60" style="width:90px"></div>
        <div class="actions left"><button class="btn small" data-m="mute">${esc(t('cm.mod.mute'))}</button><button class="btn small danger" data-m="ban">${esc(t('cm.mod.ban'))}</button><button class="btn small" data-m="unban">${esc(t('cm.mod.unban'))}</button>${C.me.role === 'owner' ? `<button class="btn small" data-m="role">${esc(t('cm.mod.makemod'))}</button>` : ''}</div></div>
      <div class="card"><h3>${esc(t('cm.mod.reports'))}</h3>${reports.reports.map(r => `<div class="row"><div class="grow"><b>${esc(r.target)} (${r.n}×)</b><span class="sub">${esc(r.reasons || '')}</span></div>${r.target[0] === 't' ? `<button class="btn small" data-open="${esc(r.target)}">${esc(t('cm.open'))}</button>` : ''}<button class="btn small" data-unhide="${esc(r.target)}">${esc(t('cm.mod.unhide'))}</button></div>`).join('') || `<p class="sub">${esc(t('cm.empty'))}</p>`}</div>
      <div class="card"><h3>${esc(t('cm.mod.log'))}</h3>${log.log.slice(0, 30).map(l => `<div class="sub">${esc(when(l.at))} · ${esc(l.actor)} · ${esc(l.action)} · ${esc(l.target)} ${esc(l.detail)}</div>`).join('')}</div>
      <div class="card"><h3>${esc(t('cm.mod.words'))}</h3><textarea class="field" id="cm-m-words">${esc(rules.words.join('\n'))}</textarea></div>
      <div class="card"><h3>${esc(t('cm.mod.hosts'))}</h3><textarea class="field" id="cm-m-hosts">${esc(rules.blocked.join('\n'))}</textarea>
        <div class="actions left"><button class="btn primary small" id="cm-m-save">${esc(t('cm.mod.save'))}</button></div></div></div>`;
    box.querySelectorAll('[data-m]').forEach(b => b.onclick = async () => {
      const login = $('cm-m-login').value.trim();
      if (!login) return;
      const body = b.dataset.m === 'role' ? { login, role: 'mod' } : { login, minutes: Number($('cm-m-min').value) || 60 };
      try { await api('/api/mod/' + b.dataset.m, { method: 'POST', body }); toast(t('saved')); renderMod(); } catch { toast(t('cm.mod.nouser')); }
    });
    box.querySelectorAll('[data-unhide]').forEach(b => b.onclick = async () => { await api('/api/mod/unhide', { method: 'POST', body: { target: b.dataset.unhide } }); renderMod(); });
    box.querySelectorAll('[data-open]').forEach(b => b.onclick = () => { setTab('threads'); openThread(Number(b.dataset.open.slice(1))); });
    $('cm-m-save').onclick = async () => {
      const lines = id => $(id).value.split('\n').map(s => s.trim()).filter(Boolean);
      await api('/api/mod/rules', { method: 'POST', body: { words: lines('cm-m-words'), blocked: lines('cm-m-hosts') } });
      toast(t('saved'));
    };
  }

  // ---------- tabs and events ----------
  function setTab(tab) {
    C.tab = tab;
    $$('#cm-tabs button').forEach(b => b.classList.toggle('on', b.dataset.cmTab === tab));
    ['chat', 'threads', 'mod'].forEach(x => $('cm-' + x).classList.toggle('on', x === tab));
    note('');
    if (tab === 'chat') {
      clearUnread(C.room);
      renderRooms();
      C.msgs = C.roomMsgs[C.room] || [];
      C.online = C.roomOnline[C.room] || 0;
      syncSockets();
      renderMsgs(true);
    } else {
      closeMentions();
      syncSockets();
    }
    if (tab === 'threads') loadThreads();
    if (tab === 'mod') renderMod();
  }
  $$('#cm-tabs button').forEach(b => b.onclick = () => setTab(b.dataset.cmTab));

  // Clicks inside messages and posts: links, pictures, replies, deletes, reactions, reports.
  $('pg-community').addEventListener('click', async e => {
    const x = e.target.closest('[data-user],[data-href],[data-view],[data-reply],[data-del],[data-thread],[data-emoji],[data-report],[data-mod-hide]');
    if (!x) return;
    if (x.dataset.user) { e.stopPropagation(); return profile(x.dataset.user); }
    if (x.dataset.href) return invoke('open_link', { name: x.dataset.href });
    if (x.dataset.view) {
      const v = el('div', 'cm-viewer', `<img src="${esc(x.dataset.view)}" alt="">`);
      v.onclick = () => v.remove();
      return document.body.append(v);
    }
    if (x.dataset.reply) { C.reply = Number(x.dataset.reply); renderReply(); return $('cm-text').focus(); }
    if (x.dataset.del) { const ws = activeWs(); return ws && ws.send(JSON.stringify({ t: 'delete', id: Number(x.dataset.del) })); }
    if (x.dataset.thread) return openThread(Number(x.dataset.thread));
    if (x.dataset.emoji) {
      if (!C.me) return signIn();
      const target = x.closest('[data-target]').dataset.target;
      try { await api('/api/react', { method: 'POST', body: { target, emoji: x.dataset.emoji } }); openThread(C.thread); } catch (err) { toast(refusal(err.data)); }
      return;
    }
    if (x.dataset.report) {
      if (!C.me) return signIn();
      try { await api('/api/report', { method: 'POST', body: { target: x.dataset.report } }); toast(t('cm.reported')); } catch { toast(t('cm.offline')); }
      return;
    }
    if (x.dataset.modHide) {
      await api('/api/mod/' + (x.dataset.hidden === '1' ? 'unhide' : 'hide'), { method: 'POST', body: { target: x.dataset.modHide } });
      openThread(C.thread);
    }
  });
  $('cm-send').onclick = send;
  $('cm-text').addEventListener('input', () => { growText(); updateMentions(); });
  $('cm-text').addEventListener('click', updateMentions);
  $('cm-text').addEventListener('blur', () => setTimeout(closeMentions, 120));
  $('cm-text').addEventListener('keydown', e => {
    if (C.mentionState && C.mentionState.list.length) {
      const n = C.mentionState.list.length;
      if (e.key === 'ArrowDown') { e.preventDefault(); C.mentionIdx = (C.mentionIdx + 1) % n; updateMentions(); return; }
      if (e.key === 'ArrowUp') { e.preventDefault(); C.mentionIdx = (C.mentionIdx - 1 + n) % n; updateMentions(); return; }
      if (e.key === 'Enter' || e.key === 'Tab') { e.preventDefault(); applyMention(C.mentionState.list[C.mentionIdx].login); return; }
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeMentions(); return; }
    }
    if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); send(); }
  });
  $('cm-text').addEventListener('paste', async e => {
    const f = [...(e.clipboardData ? e.clipboardData.files : [])].find(x => x.type.startsWith('image/'));
    if (!f) return;
    e.preventDefault();
    const blob = await shrink(f).catch(() => null);
    if (blob) upload(blob, 'picture', C.attach, 'cm-attach');
  });
  $('cm-replying-x').onclick = () => { C.reply = null; renderReply(); };
  $('cm-pic').onclick = () => pickPicture(C.attach, 'cm-attach');
  $('cm-log').onclick = () => sendLog(C.attach, 'cm-attach');
  $('cm-gif-b').onclick = () => {
    if (!C.me) return signIn();
    const open = $('cm-gifs').classList.toggle('hidden') === false;
    if (open) { $('cm-gif-q').value = ''; gifs(''); $('cm-gif-q').focus(); }
    else closeGifs();
  };
  $('cm-gif-q').addEventListener('input', () => { clearTimeout(gifTimer); gifTimer = setTimeout(() => gifs($('cm-gif-q').value), 350); });
  $('cm-new').onclick = newThread;
  $('cm-f-cancel').onclick = loadThreads;
  $('cm-f-post').onclick = postThread;
  $('cm-f-pic').onclick = () => pickPicture(C.formAttach, 'cm-f-attach');
  $('cm-f-log').onclick = () => sendLog(C.formAttach, 'cm-f-attach');
  let qTimer;
  $('cm-q').addEventListener('input', () => { clearTimeout(qTimer); qTimer = setTimeout(loadThreads, 300); });
  $('cm-tag').onchange = loadThreads;

  // ---------- presence and profiles ----------
  /** In game and now playing of everyone on screen, once a minute while the tab is shown. */
  async function pollPresence() {
    if (!COMMUNITY_SERVER || !C.shown) return;
    const ids = [...new Set([...document.querySelectorAll('#pg-community [data-game]')].map(x => x.dataset.game))].slice(0, 100);
    if (!ids.length) return;
    try { Object.assign(C.presence, await api('/api/presence?ids=' + ids.join(','))); } catch { return; }
    document.querySelectorAll('#pg-community [data-game]').forEach(x => { x.hidden = !(C.presence[x.dataset.game] || {}).game; });
  }
  setInterval(pollPresence, 60_000);
  // Our own presence goes from the launcher process (it watches Spotify and the game, and sends
  // only what changed): the page only tells it where and as whom.
  keep();

  const mmss = ms => { const s = Math.floor(ms / 1000); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
  async function profile(login) {
    let p;
    try { p = await api('/api/users/' + encodeURIComponent(login)); } catch { return toast(t('cm.offline')); }
    C.presence[p.id] = { game: p.game, song: p.song };
    const mine = C.me && C.me.id === p.id;
    const card = el('div', 'cm-profile-wrap', `<div class="cm-profile card">
      <div class="cm-profile-top">${avatar(p, 'cm-av lg')}<div><b>${esc(p.login)}</b>${role(p)}
        <div class="sub">${esc(t('cm.joined', new Date(p.joined).toLocaleDateString(lang, { year: 'numeric', month: 'short', day: 'numeric' })))}</div></div></div>
      ${p.game ? `<div class="cm-profile-row"><span class="cm-ingame">${esc(t('cm.ingame'))}</span><span>VCRR</span></div>` : ''}
      ${p.song ? `<div class="cm-profile-row spotify">${icon('i-music', 'ic sm')}<div class="grow"><span class="sub">${esc(t('cm.listening'))}</span><br><b>${esc(p.song)}</b>
        ${p.song_len ? `<div class="cm-track"><i id="cm-track-bar"></i></div><div class="cm-track-t"><span id="cm-track-pos"></span><span>${mmss(p.song_len)}</span></div>` : ''}</div></div>` : ''}
      <div class="cm-profile-row sub">${esc(t('cm.posts', p.threads, p.replies))}</div>
      ${mine ? `<label class="cm-profile-row check"><input type="checkbox" id="cm-spotify"${C.spotify ? ' checked' : ''}><span>${esc(t('cm.spotify'))}<br><span class="sub">${esc(t('cm.spotify.d'))}</span></span></label>` : ''}
      <button class="btn small" data-gh="${esc(p.login)}">${icon('i-github', 'ic sm')}<span>${esc(t('cm.github'))}</span></button>
    </div>`);
    // The song's timestamp moves on while the card is open (one tick a second, gone with it).
    let tick = null, fresh = null, from = Date.now();
    const draw = () => {
      const bar = document.getElementById('cm-track-bar');
      if (!bar || !p.song_len) return;
      const pos = Math.min(p.song_len, p.song_pos + (Date.now() - from));
      bar.style.width = (100 * pos / p.song_len).toFixed(2) + '%';
      document.getElementById('cm-track-pos').textContent = mmss(pos);
    };
    if (p.song && p.song_len) { setTimeout(draw); tick = setInterval(draw, 1000); }
    // Kept in step with their Spotify: seeks, pauses and the next song show within seconds.
    fresh = setInterval(async () => {
      let q;
      try { q = await api('/api/users/' + encodeURIComponent(login)); } catch { return; }
      const was = p.song;
      p = q; from = Date.now();
      if (q.song !== was || !document.getElementById('cm-track-bar') !== !q.song_len) { close(); profile(login); return; }
      draw();
    }, 10_000);
    const close = () => { clearInterval(tick); clearInterval(fresh); card.remove(); };
    card.onclick = e => {
      if (e.target === card) return close();
      const gh = e.target.closest('[data-gh]');
      if (gh) invoke('open_link', { name: 'https://github.com/' + gh.dataset.gh });
    };
    document.body.append(card);
    const box = $('cm-spotify');
    if (box) box.onchange = () => { C.spotify = box.checked; keep(); };
  }

  window.Community = {
    /** Opens a specific chat room (for example after clicking a reply/@mention notification). */
    openRoom(room) {
      if (CM_ROOMS.includes(room)) C.room = room;
      C.tab = 'chat';
      if (C.shown) setTab('chat');
    },
    /** The tab shown or left: signed-in players keep light hibernating sockets for alerts; DOM still clears on leave. */
    show(on) {
      C.shown = on;
      $('content')?.classList.toggle('full', on);
      if (!on) {
        closeGifs();
        closeMentions();
        syncSockets();
        C.msgs = [];
        $('cm-msgs').innerHTML = '';
        $('cm-list').innerHTML = '';
        $('cm-thread').innerHTML = '';
        return;
      }
      tagOptions($('cm-tag'), true); tagOptions($('cm-f-tag'), false);
      ['cm-pic', 'cm-log', 'cm-gif-b'].forEach((id, i) => { $(id).title = t(['cm.attach', 'cm.log', 'cm.gif'][i]); });
      renderMe();
      setTab(C.tab);
      setTimeout(pollPresence, 1500);
    },
  };
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden && C.shown && C.tab === 'chat') clearUnread(C.room);
    syncSockets();
  });
  window.addEventListener('focus', () => {
    if (C.shown && C.tab === 'chat') clearUnread(C.room);
  });
  // Signed-in players keep quiet background room sockets so reply/@mention alerts work from the tray.
  syncSockets();

  window.Community.show(true);
}
