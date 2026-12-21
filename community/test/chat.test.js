import { test } from 'node:test';
import assert from 'node:assert/strict';
import worker from '../src/index.js';
import { CHAT_CSP, CHAT_HTML } from '../src/chat.js';

test('/chat serves the phone page with a strict policy, and nothing else changes', async () => {
  const res = await worker.fetch(new Request('https://x/chat'), {});
  assert.equal(res.status, 200);
  assert.match(res.headers.get('Content-Type'), /^text\/html/);
  assert.equal(res.headers.get('Content-Security-Policy'), CHAT_CSP);
  assert.match(CHAT_CSP, /default-src 'none'/);
  assert.match(CHAT_CSP, /connect-src 'self'/);
  assert.equal(await res.text(), CHAT_HTML);
  const post = await worker.fetch(new Request('https://x/chat', { method: 'POST' }), {});
  assert.equal(post.status, 404);
  const health = await worker.fetch(new Request('https://x/health'), {});
  assert.deepEqual(await health.json(), { ok: true, rooms: ['general', 'help', 'bugs', 'showcase'] });
});

test('the page never puts message text in as markup', () => {
  assert.doesNotMatch(CHAT_HTML, /innerHTML|outerHTML|insertAdjacentHTML|document\.write/);
  assert.match(CHAT_HTML, /textContent/);
  // The page names the same rooms as the server.
  assert.match(CHAT_HTML, /\['general', 'help', 'bugs', 'showcase'\]/);
});
