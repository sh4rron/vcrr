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

/** Escaped text with its http(s) links as anchors the tab opens in the browser. */
function cmLinkify(text, escape) {
  let out = '';
  let last = 0;
  for (const m of String(text).matchAll(/https?:\/\/[^\s<>"')]+/gi)) {
    out += escape(text.slice(last, m.index));
    out += `<a data-href="${escape(m[0])}">${escape(m[0])}</a>`;
    last = m.index + m[0].length;
  }
  return out + escape(String(text).slice(last));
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

if (typeof module !== 'undefined') module.exports = { cmLinkify, cmYoutubeId, cmJoined };

// ---------- the tab ----------
if (typeof window !== 'undefined' && window.__TAURI__) (() => {
  const C = {
    session: null, me: null, tab: 'chat', room: 'general', ws: null, retry: 0, retryTimer: null,
    msgs: [], unread: {}, reply: null, attach: [], formAttach: [], thread: null, shown: false, up: null,
    presence: {}, spotify: true,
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
          invoke('open_link', { url: start.verification_uri });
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
        renderMe(); reconnect(); if (C.tab === 'threads') loadThreads();
        return;
      }
    }
  }
  function signOut() {
    C.session = null; C.me = null; C.presence = {}; keep(); renderMe(); reconnect();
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
  function renderRooms() {
    $('cm-rooms').innerHTML = CM_ROOMS.map(r => `<button data-room="${r}" class="${r === C.room ? 'on' : ''}">${icon('i-hash', 'ic sm')}<span>${esc(t('cm.room.' + r))}</span>${C.unread[r] ? '<i></i>' : ''}</button>`).join('');
    $$('#cm-rooms button').forEach(b => b.onclick = () => { C.room = b.dataset.room; keep(); renderRooms(); reconnect(); });
    $('cm-room-name').textContent = '# ' + t('cm.room.' + C.room);
    $('cm-topic').textContent = t('cm.topic.' + C.room);
    $('cm-topic').title = t('cm.topic.' + C.room);
  }
  function note(text) {
    $('cm-note').textContent = text || '';
    $('cm-note').classList.toggle('hidden', !text);
  }
  function connect() {
    if (!COMMUNITY_SERVER) return note(t('cm.soon'));
    if (C.ws) return;
    const q = C.session ? '?token=' + encodeURIComponent(C.session) : '';
    const ws = new WebSocket(COMMUNITY_SERVER.replace(/^http/, 'ws') + '/ws/' + C.room + q);
    C.ws = ws;
    ws.onopen = () => { C.retry = 0; note(''); };
    ws.onmessage = e => { try { onEvent(JSON.parse(e.data)); } catch { /* malformed frame */ } };
    ws.onclose = () => {
      if (C.ws !== ws) return;
      C.ws = null;
      if (!C.shown || C.tab !== 'chat') return;
      note(t('cm.offline'));
      const wait = Math.min(30_000, 1000 * 2 ** C.retry++);
      C.retryTimer = setTimeout(connect, wait);
    };
  }
  function disconnect() {
    clearTimeout(C.retryTimer);
    if (C.ws) { const ws = C.ws; C.ws = null; ws.close(); }
  }
  function reconnect() {
    disconnect();
    C.msgs = []; C.reply = null; renderMsgs(); renderReply();
    if (C.shown && C.tab === 'chat') connect();
  }
  function onEvent(e) {
    if (e.t === 'hello') {
      C.msgs = e.history; C.online = e.online;
      if (e.me && C.me) { C.me = { ...C.me, role: e.me.role }; keep(); renderMe(); }
      renderMsgs(true);
    } else if (e.t === 'msg') {
      const stick = atBottom();
      C.msgs.push(e);
      if (C.msgs.length > 300) C.msgs.splice(0, C.msgs.length - 300);
      renderMsgs(stick);
    } else if (e.t === 'deleted') {
      C.msgs = C.msgs.filter(m => m.id !== e.id); renderMsgs();
    } else if (e.t === 'refused' || e.t === 'error') {
      toast(refusal(e.t === 'refused' ? { error: 'automod', ...e } : e));
    } else if (e.t === 'you') {
      if (e.ban_until > Date.now()) toast(t('am.banned', when(e.ban_until)));
      else if (e.mute_until > Date.now()) toast(t('am.muted', clock(e.mute_until)));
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
    return `<div class="cm-m${joined ? ' cont' : ''}" data-id="${m.id}">${avatar(m.author)}
      <div class="cm-who">${name(m.author)}${role(m.author)}${game(m.author)}<time>${esc(clock(m.at))}</time></div>
      ${quoted ? `<div class="cm-quote">↪ ${esc(quoted.author.login)}: ${esc(quoted.text.slice(0, 120))}</div>` : ''}
      ${m.text ? `<div class="cm-body">${cmLinkify(m.text, esc)}</div>` : ''}
      ${mediaHtml(m.media)}${(m.previews || []).map(previewHtml).join('')}
      <div class="cm-tools">${C.me ? `<button data-reply="${m.id}">${esc(t('cm.reply'))}</button>` : ''}${mine ? `<button data-del="${m.id}">${esc(t('cm.delete'))}</button>` : ''}</div></div>`;
  }
  function renderMsgs(scroll) {
    const box = $('cm-msgs');
    $('cm-online').textContent = C.ws && C.online ? t('cm.online', C.online) : '';
    if (!C.msgs.length) { box.innerHTML = `<div class="cm-sys">${esc(!COMMUNITY_SERVER ? t('cm.soon') : C.ws ? t('cm.empty') : t('cm.loading'))}</div>`; return; }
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
  function send() {
    const text = $('cm-text').value;
    if (!C.me) return signIn();
    if (!text.trim() && !C.attach.length) return;
    if (!C.ws || C.ws.readyState !== 1) return toast(t('cm.offline'));
    C.ws.send(JSON.stringify({ t: 'say', text, media: C.attach.map(a => a.id), reply: C.reply }));
    $('cm-text').value = ''; growText();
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
        if (C.ws && C.ws.readyState === 1) C.ws.send(JSON.stringify({ t: 'say', text: '', media: ['gif:' + img.dataset.gif], reply: C.reply }));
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
      <div class="cm-body">${cmLinkify(p.body, esc)}</div>${mediaHtml(p.media)}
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
    $$('#cm-tabs button').forEach(b => b.classList.toggle('on', b.dataset.tab === tab));
    ['chat', 'threads', 'mod'].forEach(x => $('cm-' + x).classList.toggle('on', x === tab));
    note('');
    if (tab === 'chat') { renderRooms(); connect(); } else disconnect();
    if (tab === 'threads') loadThreads();
    if (tab === 'mod') renderMod();
  }
  $$('#cm-tabs button').forEach(b => b.onclick = () => setTab(b.dataset.tab));

  // Clicks inside messages and posts: links, pictures, replies, deletes, reactions, reports.
  $('pg-community').addEventListener('click', async e => {
    const x = e.target.closest('[data-user],[data-href],[data-view],[data-reply],[data-del],[data-thread],[data-emoji],[data-report],[data-mod-hide]');
    if (!x) return;
    if (x.dataset.user) { e.stopPropagation(); return profile(x.dataset.user); }
    if (x.dataset.href) return invoke('open_link', { url: x.dataset.href });
    if (x.dataset.view) {
      const v = el('div', 'cm-viewer', `<img src="${esc(x.dataset.view)}" alt="">`);
      v.onclick = () => v.remove();
      return document.body.append(v);
    }
    if (x.dataset.reply) { C.reply = Number(x.dataset.reply); renderReply(); return $('cm-text').focus(); }
    if (x.dataset.del) return C.ws && C.ws.send(JSON.stringify({ t: 'delete', id: Number(x.dataset.del) }));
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
  $('cm-text').addEventListener('input', growText);
  $('cm-text').addEventListener('keydown', e => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); send(); } });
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
      if (gh) invoke('open_link', { url: 'https://github.com/' + gh.dataset.gh });
    };
    document.body.append(card);
    const box = $('cm-spotify');
    if (box) box.onchange = () => { C.spotify = box.checked; keep(); };
  }

  window.Community = {
    /** The tab shown or left: the socket lives only while it is shown. */
    show(on) {
      C.shown = on;
      $('content').classList.toggle('full', on);
      if (!on) {
        disconnect();
        closeGifs();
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
    if (!C.shown || C.tab !== 'chat') return;
    if (document.hidden) disconnect(); else connect();
  });
})();
