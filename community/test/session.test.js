import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sign, verify } from '../src/session.js';

const user = { id: 7, login: 'player', avatar: 'https://avatars.githubusercontent.com/u/7' };

test('a token signed by us gives its user back', async () => {
  const t = await sign(user, 'secret', { now: 0 });
  assert.deepEqual(await verify(t, 'secret', { now: 1000 }), user);
});

test('another secret, a changed body, an old token or junk give nobody', async () => {
  const t = await sign(user, 'secret', { now: 0, days: 1 });
  assert.equal(await verify(t, 'other', { now: 0 }), null);
  const [body, mac] = t.split('.');
  const forged = btoa(JSON.stringify({ ...user, login: 'sh4rron', exp: 9e15 })).replace(/=+$/, '');
  assert.equal(await verify(`${forged}.${mac}`, 'secret', { now: 0 }), null);
  assert.equal(await verify(`${body}.${mac}`, 'secret', { now: 2 * 86_400_000 }), null);
  assert.equal(await verify('junk', 'secret'), null);
  assert.equal(await verify(undefined, 'secret'), null);
});
