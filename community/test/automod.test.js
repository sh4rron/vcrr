import { test } from 'node:test';
import assert from 'node:assert/strict';
import { badWords, fold, judge, links, previewed, punish } from '../src/automod.js';

test('look-alikes, spaced letters and stretched letters are folded to the listed word', () => {
  assert.equal(fold('k0nt0l'), 'kontol');
  assert.deepEqual(badWords('dasar k0nt0l lu'), ['kontol']);
  assert.deepEqual(badWords('you n.i.g.g.e.r'), ['nigger']);
  assert.deepEqual(badWords('m e m e k'), ['memek']);
  assert.deepEqual(badWords('ngeeeentot'), ['ngentot']);
});

test('words that only contain a listed word are left alone', () => {
  assert.deepEqual(badWords('class assignment, Scunthorpe, analyse, taipan'), []);
  assert.deepEqual(badWords('the game runs at 30 fps on my laptop'), []);
});

test('everyday swearing is left alone', () => {
  for (const text of ['fuck this game lol', 'anjing fps nya naik', 'bangsat crash lagi', 'thats so retarded', 'pussy settings', 'kys lol']) {
    assert.deepEqual(judge(text), { ok: true }, text);
  }
});

test('a clean message passes', () => {
  assert.deepEqual(judge('series x runs at 25 fps for me, 4060 laptop'), { ok: true });
});

test('a bad word is a strike, a shortener only a request to resend', () => {
  assert.equal(judge('kontol').rule, 'words');
  assert.equal(judge('kontol').strike, true);
  const short = judge('look https://bit.ly/abc');
  assert.equal(short.rule, 'shortener');
  assert.equal(short.strike, false);
});

test('clip links pass and get a preview, blocked and bait links do not', () => {
  assert.deepEqual(judge('clip https://medal.tv/games/x/clips/abc'), { ok: true });
  assert.equal(previewed(links('https://www.youtube.com/watch?v=1')[0].host), true);
  assert.equal(previewed(links('https://example.com/a')[0].host), false);
  assert.deepEqual(judge('docs at https://example.com/a'), { ok: true });
  assert.equal(judge('https://fitgirl-repacks.site/x').rule, 'blocked-link');
  assert.equal(judge('FREE NITRO here https://example.com').rule, 'bait');
});

test('flooding and repeats are caught, shouting is refused without a strike', () => {
  const now = 100_000;
  const recent = [1, 2, 3, 4, 5].map((i) => ({ text: `msg ${i}`, at: now - i * 500 }));
  assert.equal(judge('one more', { now, recent }).rule, 'too-fast');
  const same = [{ text: 'hello', at: now - 20_000 }, { text: 'hello', at: now - 10_000 }];
  assert.equal(judge('Hello', { now, recent: same }).rule, 'repeat');
  const caps = judge('WHY DOES THIS GAME CRASH EVERY TIME');
  assert.equal(caps.rule, 'caps');
  assert.equal(caps.strike, false);
});

test('the ladder: a warning, five minutes, an hour, then a day banned', () => {
  const now = 0;
  assert.deepEqual(punish(1, now), { action: 'warn', until: 0 });
  assert.deepEqual(punish(2, now), { action: 'mute', until: 300_000 });
  assert.deepEqual(punish(3, now), { action: 'mute', until: 3_600_000 });
  assert.deepEqual(punish(4, now), { action: 'ban', until: 86_400_000 });
  assert.deepEqual(punish(9, now), { action: 'ban', until: 86_400_000 });
});
