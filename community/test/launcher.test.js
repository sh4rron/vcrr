// The launcher's side of the chat: who a message tags. The page's pure helpers load under Node.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import test from 'node:test';

const { cmTagsAll, cmLinkify, cmMentionsMe } = createRequire(import.meta.url)('../../apps/launcher/ui/community.js');
const says = (role, text) => ({ author: { id: 1, login: 'someone', role }, text });
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');

test('only the developer tags everyone', () => {
  assert.equal(cmTagsAll(says('owner', 'hey @all, 0.5.0 is out')), true);
  assert.equal(cmTagsAll(says('owner', '@Everyone: read this')), true);
  assert.equal(cmTagsAll(says('mod', '@all hi')), false);
  assert.equal(cmTagsAll(says('player', '@everyone hi')), false);
  assert.equal(cmTagsAll(says(undefined, '@all hi')), false);
});

test('names that only start like it, mail addresses and plain words tag nobody', () => {
  for (const text of ['@all-stars', '@allen', 'me@all.com', 'all of you', '@ all', '']) {
    assert.equal(cmTagsAll(says('owner', text)), false, text);
  }
});

test('@all shows as a tag from the developer and as plain text from anyone else', () => {
  assert.equal(cmLinkify('hi @all <b>', esc, 'me', true), 'hi <span class="cm-mention me all">@all</span> &lt;b>');
  assert.equal(cmLinkify('hi @all <b>', esc, 'me', false), 'hi @all &lt;b>');
  assert.match(cmLinkify('@all and @me', esc, 'me', true), /@all<\/span> and <span class="cm-mention me" data-user="me">@me</);
  assert.equal(cmMentionsMe('@all', 'me'), false);
});
