import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Hub } from '../src/hub.js';
import { Room } from '../src/room.js';
import { env } from './fake/env.js';

/** A socket the room writes to, keeping what it sent and its attachment. */
function socket(me) {
  let att = me;
  return { sent: [], send(t) { this.sent.push(JSON.parse(t)); }, close() { this.closed = true; }, serializeAttachment(a) { att = a; }, deserializeAttachment: () => att, last() { return this.sent.at(-1); } };
}

async function setup() {
  const e = env({ HUB: Hub, ROOM: Room }, { OWNER_LOGIN: 'sh4rron' });
  const hub = e.HUB.get('hub');
  const players = [{ id: 1, login: 'sh4rron', avatar: '' }, { id: 2, login: 'player', avatar: '' }];
  for (const p of players) await hub.fetch(new Request('https://hub/internal/seen', { method: 'POST', body: JSON.stringify(p) }));
  const room = e.ROOM.get('general').obj;
  const owner = socket({ ...players[0], role: 'owner', mute_until: 0, ban_until: 0, recent: [] });
  const player = socket({ ...players[1], role: 'player', mute_until: 0, ban_until: 0, recent: [] });
  const reader = socket(null);
  room.ctx.getWebSockets().push(owner, player, reader);
  return { room, hub, owner, player, reader };
}

const say = (room, ws, text, extra = {}) => room.webSocketMessage(ws, JSON.stringify({ t: 'say', text, ...extra }));

test('a clean message reaches everyone, with a preview for a clip link', async () => {
  const { room, player, reader } = await setup();
  await say(room, player, 'my run https://youtu.be/abc');
  const m = reader.last();
  assert.equal(m.t, 'msg');
  assert.equal(m.author.login, 'player');
  assert.deepEqual(m.previews, ['https://youtu.be/abc']);
});

test('readers without an account cannot write', async () => {
  const { room, reader } = await setup();
  await say(room, reader, 'hi');
  assert.deepEqual(reader.last(), { t: 'error', error: 'sign-in' });
});

test('a bad word is refused before anyone sees it, and the second one mutes', async () => {
  const { room, player, reader } = await setup();
  await say(room, player, 'kontol');
  assert.equal(player.last().t, 'refused');
  assert.equal(player.last().step.action, 'warn');
  assert.equal(reader.sent.length, 0);
  await say(room, player, 'ngentot');
  assert.equal(player.last().step.action, 'mute');
  assert.ok(player.sent.some((m) => m.t === 'you' && m.mute_until > Date.now()));
  await say(room, player, 'hello again');
  assert.equal(player.last().error, 'muted');
});

test('a moderator deletes for everyone, a player only their own', async () => {
  const { room, owner, player, reader } = await setup();
  await say(room, owner, 'pinned rules');
  const id = reader.last().id;
  await room.webSocketMessage(player, JSON.stringify({ t: 'delete', id }));
  assert.equal(reader.last().t, 'msg');
  await room.webSocketMessage(owner, JSON.stringify({ t: 'delete', id }));
  assert.deepEqual(reader.last(), { t: 'deleted', id });
});

test('a GIF from the picker needs no text', async () => {
  const { room, player, reader } = await setup();
  const gif = 'gif:https://media2.giphy.com/media/abc/200.gif';
  await say(room, player, '', { media: [gif, 'gif:https://tracker.example/pixel.gif', 'javascript:alert(1)', 'log-' + 'a'.repeat(32)] });
  assert.deepEqual(reader.last().media, [gif, 'log-' + 'a'.repeat(32)]);
});
