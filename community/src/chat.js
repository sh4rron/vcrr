// The community chat in a phone's browser (`/chat`): the same rooms as the launcher's Community
// tab, readable without an account, writable after GitHub's device sign-in. One page, no
// libraries, nothing kept but the session token in the browser's own storage. Message text is
// only ever set as text, never as markup.

/** What the page may load: itself, its own socket, GitHub avatars and GIPHY's GIFs. */
export const CHAT_CSP = [
  "default-src 'none'",
  "script-src 'unsafe-inline'",
  "style-src 'unsafe-inline'",
  "img-src 'self' https://avatars.githubusercontent.com https://*.giphy.com",
  "connect-src 'self'",
  "base-uri 'none'",
  "form-action 'none'",
  "frame-ancestors 'none'",
].join('; ');

export function chatPage() {
  return new Response(CHAT_HTML, {
    headers: {
      'Content-Type': 'text/html; charset=utf-8',
      'Content-Security-Policy': CHAT_CSP,
      'X-Content-Type-Options': 'nosniff',
      'Referrer-Policy': 'no-referrer',
      'Cache-Control': 'public, max-age=300',
    },
  });
}

export const CHAT_HTML = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="theme-color" content="#0b0b0d">
<title>VCRR Community</title>
<style>
:root { color-scheme: dark; --bg:#0b0b0d; --panel:#151519; --line:#26262c; --text:#ececf1; --dim:#8b8b96; --accent:#4c8dff; }
* { box-sizing: border-box; }
html, body { margin:0; height:100%; background:var(--bg); color:var(--text);
  font: 15px/1.4 -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; }
body { display:flex; flex-direction:column; height:100dvh; }
header { display:flex; align-items:center; gap:8px; padding:calc(env(safe-area-inset-top) + 10px) 12px 8px;
  border-bottom:1px solid var(--line); background:var(--bg); }
header h1 { font-size:16px; margin:0; flex:1; font-weight:600; }
#online { color:var(--dim); font-size:12px; }
nav { display:flex; gap:6px; padding:8px 12px; overflow-x:auto; border-bottom:1px solid var(--line); }
nav button { border:0; border-radius:999px; padding:6px 14px; background:var(--panel); color:var(--dim); font:inherit; }
nav button.on { background:var(--accent); color:#fff; }
#list { flex:1; overflow-y:auto; padding:8px 12px; -webkit-overflow-scrolling:touch; }
.m { display:flex; gap:10px; padding:6px 0; }
.m img.av { width:32px; height:32px; border-radius:50%; flex:none; background:var(--panel); }
.m .who { font-weight:600; font-size:13px; }
.m .who .r { color:var(--accent); font-weight:500; margin-left:6px; font-size:11px; }
.m .at { color:var(--dim); font-size:11px; margin-left:6px; font-weight:400; }
.m .tx { white-space:pre-wrap; word-wrap:break-word; overflow-wrap:anywhere; }
.m .md img { max-width:min(100%, 280px); border-radius:8px; margin-top:4px; display:block; }
.m .file { color:var(--dim); font-size:12px; }
.note { color:var(--dim); text-align:center; padding:12px; font-size:13px; }
footer { border-top:1px solid var(--line); padding:8px 12px calc(env(safe-area-inset-bottom) + 8px); background:var(--bg); }
#say { display:flex; gap:8px; }
#say textarea { flex:1; resize:none; border:1px solid var(--line); border-radius:18px; background:var(--panel);
  color:var(--text); padding:9px 14px; font:inherit; max-height:120px; }
#say button, #signin button { border:0; border-radius:18px; padding:0 16px; background:var(--accent); color:#fff; font:inherit; font-weight:600; }
#signin { display:flex; flex-direction:column; gap:8px; }
#signin button { padding:10px 16px; }
#code { font: 600 22px/1.2 ui-monospace, Menlo, Consolas, monospace; letter-spacing:2px; text-align:center; }
a { color:var(--accent); }
.hide { display:none !important; }
</style>
</head>
<body>
<header><h1>VCRR Community</h1><span id="online"></span></header>
<nav id="rooms"></nav>
<main id="list"><div class="note">Connecting...</div></main>
<footer>
  <div id="signin">
    <button id="go" type="button">Sign in with GitHub to write</button>
    <div id="device" class="hide">
      <div class="note">Open <a id="link" href="https://github.com/login/device" target="_blank" rel="noopener noreferrer">github.com/login/device</a> and enter:</div>
      <div id="code"></div>
    </div>
  </div>
  <form id="say" class="hide" autocomplete="off">
    <textarea id="text" rows="1" maxlength="2000" placeholder="Message"></textarea>
    <button type="submit">Send</button>
  </form>
</footer>
<script>
(() => {
  const ROOMS = ['general', 'help', 'bugs', 'showcase'];
  const KEY = 'vcrr-chat-session';
  const $ = (id) => document.getElementById(id);
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
  let room = (location.hash.slice(1) || 'general');
  if (!ROOMS.includes(room)) room = 'general';
  let ws = null, me = null, retry = 0, ping = null;
  const token = () => localStorage.getItem(KEY);

  for (const r of ROOMS) {
    const b = el('button', r === room ? 'on' : '', '#' + r);
    b.type = 'button';
    b.onclick = () => { if (r !== room) { room = r; location.hash = r; for (const x of $('rooms').children) x.classList.toggle('on', x === b); connect(); } };
    $('rooms').append(b);
  }

  function time(at) { const d = new Date(at); return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }); }

  function avatar(url) {
    const img = el('img', 'av');
    img.alt = '';
    img.loading = 'lazy';
    try { if (new URL(url).hostname === 'avatars.githubusercontent.com') img.src = url; } catch {}
    return img;
  }

  function media(item) {
    if (typeof item !== 'string') return null;
    if (item.startsWith('gif:')) {
      try { const u = new URL(item.slice(4)); if (u.protocol === 'https:' && u.hostname.endsWith('giphy.com')) { const i = el('img'); i.src = u.href; i.alt = 'GIF'; i.loading = 'lazy'; return i; } } catch {}
      return null;
    }
    if (item.startsWith('log-')) return el('div', 'file', 'A log file (open it in the launcher)');
    if (/^[a-f0-9]{32}$/.test(item)) { const i = el('img'); i.src = '/media/' + item; i.alt = 'Picture'; i.loading = 'lazy'; return i; }
    return null;
  }

  function row(m) {
    const d = el('div', 'm');
    d.dataset.id = m.id;
    d.append(avatar(m.author && m.author.avatar));
    const body = el('div');
    const who = el('div', 'who', (m.author && m.author.login) || 'player');
    if (m.author && (m.author.role === 'owner' || m.author.role === 'mod')) who.append(el('span', 'r', m.author.role));
    who.append(el('span', 'at', time(m.at)));
    body.append(who);
    if (m.text) body.append(el('div', 'tx', m.text));
    const md = el('div', 'md');
    for (const x of (m.media || [])) { const n = media(x); if (n) md.append(n); }
    if (md.childNodes.length) body.append(md);
    d.append(body);
    return d;
  }

  function atBottom() { const l = $('list'); return l.scrollHeight - l.scrollTop - l.clientHeight < 80; }
  function toBottom() { const l = $('list'); l.scrollTop = l.scrollHeight; }

  function signedIn(yes) {
    $('signin').classList.toggle('hide', yes);
    $('say').classList.toggle('hide', !yes);
  }

  function connect() {
    if (ws) { ws.onclose = null; ws.close(); }
    clearInterval(ping);
    $('list').replaceChildren(el('div', 'note', 'Connecting...'));
    const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
    const t = token();
    ws = new WebSocket(proto + '//' + location.host + '/ws/' + room + (t ? '?token=' + encodeURIComponent(t) : ''));
    ws.onmessage = (e) => {
      let m; try { m = JSON.parse(e.data); } catch { return; }
      if (m.t === 'hello') {
        retry = 0;
        me = m.me;
        if (t && !me) localStorage.removeItem(KEY);
        signedIn(!!me);
        $('online').textContent = m.online + ' here';
        const list = $('list');
        list.replaceChildren(...(m.history || []).map(row));
        if (!(m.history || []).length) list.append(el('div', 'note', 'No messages yet.'));
        toBottom();
      } else if (m.t === 'msg') {
        const stick = atBottom();
        $('list').append(row(m));
        if (stick) toBottom();
      } else if (m.t === 'deleted') {
        const gone = $('list').querySelector('[data-id="' + Number(m.id) + '"]');
        if (gone) gone.remove();
      } else if (m.t === 'refused') {
        alert('Not sent: ' + (m.rule || 'refused'));
      } else if (m.t === 'error') {
        alert(m.error === 'muted' ? 'You are muted for now.' : m.error === 'banned' ? 'You are banned.' : 'Sign in to write.');
      }
    };
    ws.onclose = () => { clearInterval(ping); setTimeout(connect, Math.min(30000, 1000 * 2 ** retry++)); };
    ping = setInterval(() => { if (ws.readyState === 1) ws.send('{"t":"ping"}'); }, 30000);
  }

  $('say').onsubmit = (e) => {
    e.preventDefault();
    const text = $('text').value.trim();
    if (!text || !ws || ws.readyState !== 1) return;
    ws.send(JSON.stringify({ t: 'say', text }));
    $('text').value = '';
  };
  $('text').addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); $('say').requestSubmit(); } });

  $('go').onclick = async () => {
    $('go').disabled = true;
    try {
      const start = await (await fetch('/auth/start', { method: 'POST' })).json();
      if (!start.device_code) throw new Error(start.error || 'sign-in');
      $('code').textContent = start.user_code;
      $('device').classList.remove('hide');
      $('go').classList.add('hide');
      let wait = (start.interval || 5) * 1000;
      const until = Date.now() + (start.expires_in || 900) * 1000;
      while (Date.now() < until) {
        await new Promise((r) => setTimeout(r, wait));
        const p = await (await fetch('/auth/poll', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ device_code: start.device_code }) })).json();
        if (p.session) { localStorage.setItem(KEY, p.session); $('device').classList.add('hide'); connect(); return; }
        if (p.error === 'slow_down') wait += 5000;
        if (p.error === 'expired_token' || p.error === 'access_denied') break;
      }
    } catch {}
    $('device').classList.add('hide');
    $('go').classList.remove('hide');
    $('go').disabled = false;
  };

  connect();
})();
</script>
</body>
</html>
`;
