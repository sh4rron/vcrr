// VCRR's community server on Cloudflare Workers (free tier): GitHub sign-in, chat rooms (one
// Durable Object each, WebSockets that sleep when quiet) and the forum, files and moderation
// (one Durable Object, `Hub`). The launcher talks to it, and phones read and write the rooms
// through the page at `/chat`.

import { sign, verify } from './session.js';
import { chatPage } from './chat.js';

export { Hub } from './hub.js';
export { Room } from './room.js';

export const ROOMS = ['general', 'help', 'bugs', 'showcase'];

const CORS = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
  'Access-Control-Allow-Headers': 'Authorization, Content-Type',
  'Access-Control-Max-Age': '86400',
};

export function json(body, status = 200, headers = {}) {
  return new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json', ...CORS, ...headers } });
}

function withCors(res) {
  const out = new Response(res.body, res);
  for (const [k, v] of Object.entries(CORS)) out.headers.set(k, v);
  return out;
}

const UA = { 'User-Agent': 'vcrr-community', Accept: 'application/json' };

/** GitHub's device flow, started: the code the player types at github.com/login/device. */
async function authStart(env) {
  if (!env.GITHUB_CLIENT_ID) return json({ error: 'not-configured' }, 503);
  const res = await fetch('https://github.com/login/device/code', {
    method: 'POST',
    headers: { ...UA, 'Content-Type': 'application/json' },
    body: JSON.stringify({ client_id: env.GITHUB_CLIENT_ID, scope: '' }),
  });
  const d = await res.json();
  if (!d.device_code) return json({ error: 'github', detail: d.error ?? res.status }, 502);
  return json({ device_code: d.device_code, user_code: d.user_code, verification_uri: d.verification_uri, interval: d.interval ?? 5, expires_in: d.expires_in });
}

/** The device flow, asked again: still waiting, or the player's session once they said yes. */
async function authPoll(req, env) {
  const { device_code } = await req.json().catch(() => ({}));
  if (typeof device_code !== 'string') return json({ error: 'bad-request' }, 400);
  const res = await fetch('https://github.com/login/oauth/access_token', {
    method: 'POST',
    headers: { ...UA, 'Content-Type': 'application/json' },
    body: JSON.stringify({ client_id: env.GITHUB_CLIENT_ID, device_code, grant_type: 'urn:ietf:params:oauth:grant-type:device_code' }),
  });
  const d = await res.json();
  if (!d.access_token) return json({ pending: true, error: d.error ?? null, interval: d.interval ?? null });
  const me = await fetch('https://api.github.com/user', { headers: { ...UA, Authorization: `Bearer ${d.access_token}` } });
  if (!me.ok) return json({ error: 'github-user' }, 502);
  const gh = await me.json();
  const user = { id: gh.id, login: gh.login, avatar: gh.avatar_url };
  // The GitHub token is dropped here: only our own session lives on.
  const hub = env.HUB.get(env.HUB.idFromName('hub'));
  const seen = await hub.fetch('https://hub/internal/seen', { method: 'POST', body: JSON.stringify(user) });
  const status = await seen.json();
  return json({ session: await sign(user, env.SESSION_SECRET), user: { ...user, role: status.role } });
}

/** GIPHY's search (or trending, with no words), rated PG-13, through us so its key stays here. */
async function gifs(url, env) {
  if (!env.GIPHY_KEY) return json({ gifs: [] });
  const q = (url.searchParams.get('q') ?? '').trim().slice(0, 50);
  const params = new URLSearchParams({ api_key: env.GIPHY_KEY, limit: '24', rating: 'pg-13', ...(q ? { q } : {}) });
  const res = await fetch(`https://api.giphy.com/v1/gifs/${q ? 'search' : 'trending'}?${params}`, { cf: { cacheTtl: 600 } });
  if (!res.ok) return json({ gifs: [] });
  const d = await res.json();
  return json(
    { gifs: (d.data ?? []).map((g) => ({ url: g.images?.fixed_height?.url, preview: g.images?.fixed_width_small?.url ?? g.images?.fixed_height_small?.url })).filter((g) => g.url && g.preview) },
    200,
    { 'Cache-Control': 'public, max-age=600' },
  );
}

/** The signed-in player of a request, from `Authorization: Bearer` or `?token=` (WebSockets). */
async function who(req, env) {
  const url = new URL(req.url);
  const auth = req.headers.get('Authorization') ?? '';
  const token = auth.startsWith('Bearer ') ? auth.slice(7) : url.searchParams.get('token');
  return token ? verify(token, env.SESSION_SECRET) : null;
}

export default {
  async fetch(req, env) {
    const url = new URL(req.url);
    if (req.method === 'OPTIONS') return new Response(null, { headers: CORS });
    const path = url.pathname;
    try {
      if (path === '/' || path === '/health') return json({ ok: true, rooms: ROOMS });
      if ((path === '/chat' || path === '/chat/') && req.method === 'GET') return chatPage();
      if (path === '/auth/start' && req.method === 'POST') return await authStart(env);
      if (path === '/auth/poll' && req.method === 'POST') return await authPoll(req, env);
      if (path === '/api/gifs') return await gifs(url, env);
      const user = await who(req, env);
      const headers = new Headers(req.headers);
      headers.delete('X-User');
      if (user) headers.set('X-User', JSON.stringify(user));
      const inner = new Request(req, { headers });
      const room = path.match(/^\/ws\/([a-z]+)$/);
      if (room) {
        if (!ROOMS.includes(room[1])) return json({ error: 'no-room' }, 404);
        if (req.headers.get('Upgrade') !== 'websocket') return json({ error: 'websocket-only' }, 426);
        return env.ROOM.get(env.ROOM.idFromName(room[1])).fetch(inner);
      }
      if (path.startsWith('/api/') || path.startsWith('/media/')) {
        return withCors(await env.HUB.get(env.HUB.idFromName('hub')).fetch(inner));
      }
      return json({ error: 'not-found' }, 404);
    } catch (e) {
      return json({ error: 'server', detail: String(e?.message ?? e) }, 500);
    }
  },
};
