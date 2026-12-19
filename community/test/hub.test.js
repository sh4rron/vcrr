import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Hub } from '../src/hub.js';
import { Room } from '../src/room.js';
import { env } from './fake/env.js';

const owner = { id: 1, login: 'sh4rron', avatar: 'a1' };
const player = { id: 2, login: 'player', avatar: 'a2' };
const other = [3, 4, 5].map((id) => ({ id, login: `p${id}`, avatar: '' }));

function setup() {
  const e = env({ HUB: Hub, ROOM: Room }, { OWNER_LOGIN: 'sh4rron' });
  const hub = e.HUB.get('hub');
  const call = async (path, user, body, method = body === undefined ? 'GET' : 'POST') => {
    const headers = user ? { 'X-User': JSON.stringify(user) } : {};
    const init = { method, headers };
    if (body instanceof Uint8Array) init.body = body;
    else if (body !== undefined) init.body = JSON.stringify(body);
    const res = await hub.fetch(new Request(`https://hub${path}`, init));
    const type = res.headers.get('Content-Type') ?? '';
    return { status: res.status, body: type.includes('json') ? await res.json() : await res.arrayBuffer() };
  };
  return { call };
}

async function signIn(call, ...users) {
  for (const u of users) await call('/internal/seen', null, u);
}

test('the owner is named by login, everyone else is a player, GitHub name and picture are kept fresh', async () => {
  const { call } = setup();
  await signIn(call, owner, player);
  assert.equal((await call('/api/me', owner)).body.role, 'owner');
  assert.equal((await call('/api/me', player)).body.role, 'player');
  await signIn(call, { ...player, login: 'renamed', avatar: 'new' });
  const me = (await call('/api/me', player)).body;
  assert.deepEqual([me.login, me.avatar], ['renamed', 'new']);
});

test('a thread and its replies, and nothing without signing in', async () => {
  const { call } = setup();
  await signIn(call, player);
  assert.equal((await call('/api/threads', null, { title: 'hello', body: 'x' })).status, 403);
  const { id } = (await call('/api/threads', player, { title: 'Series X on a 4060', body: 'runs at 25', tag: 'performance' })).body;
  assert.equal((await call(`/api/threads/${id}/replies`, player, { body: 'try DLSS balanced' })).status, 200);
  const t = (await call(`/api/threads/${id}`, null)).body;
  assert.equal(t.thread.tag, 'performance');
  assert.deepEqual(t.replies.map((r) => r.body), ['try DLSS balanced']);
  assert.equal((await call('/api/threads', null)).body.threads[0].replies, 1);
});

test('automod strikes climb the ladder and a mute stops posting', async () => {
  const { call } = setup();
  await signIn(call, player);
  const first = await call('/api/threads', player, { title: 'dasar kontol', body: '' });
  assert.equal(first.status, 422);
  assert.equal(first.body.step.action, 'warn');
  const second = await call('/api/threads', player, { title: 'memek lah', body: '' });
  assert.equal(second.body.step.action, 'mute');
  assert.equal((await call('/api/threads', player, { title: 'a clean title', body: '' })).body.error, 'muted');
});

test('three reports hide a post from players, not from the owner', async () => {
  const { call } = setup();
  await signIn(call, owner, player, ...other);
  const { id } = (await call('/api/threads', player, { title: 'some thread', body: 'x' })).body;
  for (const u of other) await call('/api/report', u, { target: `t${id}`, reason: 'spam' });
  assert.equal((await call(`/api/threads/${id}`, player)).status, 404);
  assert.equal((await call(`/api/threads/${id}`, owner)).body.thread.hidden, true);
  assert.equal((await call('/api/mod/reports', owner)).body.reports[0].n, 3);
  await call('/api/mod/unhide', owner, { target: `t${id}` });
  assert.equal((await call(`/api/threads/${id}`, player)).status, 200);
});

test('only moderators moderate; the owner can ban, unban and make moderators', async () => {
  const { call } = setup();
  await signIn(call, owner, player, other[0]);
  assert.equal((await call('/api/mod/ban', player, { login: 'p3', minutes: 60 })).status, 403);
  assert.equal((await call('/api/mod/ban', owner, { login: 'player', minutes: 60 })).body.ok, true);
  assert.equal((await call('/api/threads', player, { title: 'let me in', body: '' })).body.error, 'banned');
  await call('/api/mod/unban', owner, { login: 'player' });
  assert.equal((await call('/api/threads', player, { title: 'back again', body: '' })).status, 200);
  await call('/api/mod/role', owner, { login: 'p3', role: 'mod' });
  assert.equal((await call('/api/mod/reports', other[0])).status, 200);
  assert.equal((await call('/api/mod/ban', other[0], { login: 'sh4rron', minutes: 5 })).status, 404);
});

test('the owner edits automod words live', async () => {
  const { call } = setup();
  await signIn(call, owner, player);
  await call('/api/mod/rules', owner, { words: ['bananas'] });
  assert.equal((await call('/api/threads', player, { title: 'I like bananas', body: '' })).body.rule, 'words');
  assert.equal((await call('/api/threads', player, { title: 'kontol is allowed now', body: '' })).status, 200);
});

test('a picture is kept and served, a video is refused', async () => {
  const { call } = setup();
  await signIn(call, player);
  const png = Uint8Array.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3]);
  const mp4 = Uint8Array.from([0, 0, 0, 0x18, 0x66, 0x74, 0x79, 0x70, 0x6d, 0x70, 0x34, 0x32]);
  assert.equal((await call('/api/media', player, mp4)).body.why, 'kind');
  const up = (await call('/api/media', player, png)).body;
  assert.equal(up.kind, 'png');
  const got = await call(`/media/${up.id}`, null);
  assert.deepEqual(new Uint8Array(got.body), png);
  const log = (await call('/api/media', player, Uint8Array.from([0x1f, 0x8b, 0x08, 0, 0]))).body;
  assert.match(log.id, /^log-[a-f0-9]{32}$/);
});

test('presence: in game and now playing show on the profile until they go stale', async () => {
  const { call } = setup();
  await signIn(call, owner, player);
  assert.equal((await call('/api/presence', null, { game: true })).status, 401);
  const set = await call('/api/presence', player, { game: true, song: '  Daft Punk - One More Time\n' });
  assert.deepEqual(set.body, { game: true, song: 'Daft Punk - One More Time' });
  const card = await call('/api/users/PLAYER', null);
  assert.equal(card.body.login, 'player');
  assert.equal(card.body.game, true);
  assert.equal(card.body.song, 'Daft Punk - One More Time');
  assert.equal(card.body.threads, 0);
  const many = await call('/api/presence?ids=1,2,999,x', null);
  assert.deepEqual(many.body, { 1: { game: false, song: null }, 2: { game: true, song: 'Daft Punk - One More Time' } });
  // Back in the launcher, nothing playing.
  assert.deepEqual((await call('/api/presence', player, { game: false, song: '' })).body, { game: false, song: null });
  // A held-back word in a song title is not shown; an overlong one is cut.
  assert.equal((await call('/api/presence', player, { song: 'kontol song' })).body.song, null);
  assert.equal((await call('/api/presence', player, { song: 'x'.repeat(400) })).body.song.length, 140);
  assert.equal((await call('/api/users/nobody', null)).status, 404);
});

test('presence goes stale on its own when the launcher stops reporting', async () => {
  const { call } = setup();
  await signIn(call, player);
  await call('/api/presence', player, { game: true, song: 'a - b' });
  const real = Date.now;
  try {
    Date.now = () => real() + 11 * 60_000;
    assert.deepEqual((await call('/api/users/player', null)).body.game, false);
    assert.deepEqual((await call('/api/users/player', null)).body.song, null);
  } finally {
    Date.now = real;
  }
});

test('a song reported with its position counts on from it, up to its length', async () => {
  const { call } = setup();
  await signIn(call, player);
  const real = Date.now;
  const t0 = real();
  try {
    Date.now = () => t0;
    const set = await call('/api/presence', player, { song: 'a - b', pos: 83_000, len: 225_000 });
    assert.deepEqual(set.body, { game: false, song: 'a - b', song_len: 225_000, song_pos: 83_000 });
    Date.now = () => t0 + 7_000;
    assert.equal((await call('/api/users/player', null)).body.song_pos, 90_000);
    Date.now = () => t0 + 500_000;
    assert.equal((await call('/api/users/player', null)).body.song_pos, 225_000);
    // No length: no timestamp; nonsense numbers are dropped.
    assert.deepEqual((await call('/api/presence', player, { song: 'a - b', pos: -5, len: 'x' })).body, { game: false, song: 'a - b' });
  } finally {
    Date.now = real;
  }
});
