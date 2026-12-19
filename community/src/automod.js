// Automod for VCRR's community: what a message or thread may say, run on the server so a
// changed launcher cannot skip it. Pure functions over plain data; the caller keeps the state.

/** Look-alike characters folded before matching, so `4nj1ng` and `f.u.c.k` are caught. */
const FOLD = { '0': 'o', '1': 'i', '!': 'i', '|': 'i', '3': 'e', '4': 'a', '@': 'a', '5': 's', '$': 's', '7': 't', '8': 'b', '9': 'g', '+': 't' };

/** Words held back by default (slurs and the harshest only); the owner edits the list live. */
export const DEFAULT_WORDS = [
  // Slurs; everyday swearing is left alone.
  'nigger', 'nigga', 'faggot',
  // The harshest Indonesian ones.
  'kontol', 'memek', 'ngentot',
];

/** Hosts a link may be to and still get a preview card in the launcher. */
export const PREVIEW_HOSTS = [
  'youtube.com', 'youtu.be', 'streamable.com', 'twitch.tv', 'clips.twitch.tv', 'medal.tv', 'kick.com',
  'x.com', 'twitter.com', 'reddit.com', 'imgur.com', 'github.com', 'portwatch-vi.xyz', 'buildwatch.online', 'fluxer.gg',
];

/** Link shorteners hide where they go: refused, the player is asked for the real link. */
export const SHORTENERS = ['bit.ly', 'tinyurl.com', 't.co', 'goo.gl', 'is.gd', 'cutt.ly', 'rb.gy', 'shorturl.at', 'ow.ly', 'tiny.cc', 's.id'];

/** Hosts refused outright by default (piracy, fake downloads, phishing); the owner edits it. */
export const DEFAULT_BLOCKED_HOSTS = ['fitgirl-repacks.site', 'dodi-repacks.site', 'steamunlocked.net', 'igg-games.com', 'discord-nitro.gift', 'steamcommunlty.com'];

/** Words that, beside a link, mark the free-gift and fake-download bait. */
const BAIT = ['free nitro', 'nitro gift', 'steam gift', 'airdrop', 'claim your', 'vcrr download', 'full game download'];

/** The ladder of what a repeat offender gets, in seconds of mute (0: a warning, -1: a day's ban). */
export const LADDER = [0, 5 * 60, 60 * 60, -1];

/** Text folded for matching: lower case, look-alikes swapped, runs of a letter cut to one. */
export function fold(text) {
  let out = '';
  for (const ch of text.toLowerCase().normalize('NFKD')) {
    if (/\p{M}/u.test(ch)) continue;
    const c = FOLD[ch] ?? ch;
    if (out.endsWith(c) && /[a-z]/.test(c)) continue;
    out += c;
  }
  return out;
}

/** The words of a folded text, letters only. */
function words(folded) {
  return folded.split(/[^a-z]+/).filter(Boolean);
}

/** One list word folded the same way. */
function foldWord(w) {
  return fold(w).replace(/[^a-z]/g, '');
}

/**
 * The listed words a text holds: whole words, and words spelled out with something between their
 * letters (`f.u.c.k`, `a n j i n g`).
 */
export function badWords(text, list = DEFAULT_WORDS) {
  const folded = fold(text);
  const listed = new Map(list.map((w) => [foldWord(w), w]));
  const found = new Set();
  for (const w of words(folded)) {
    if (listed.has(w)) found.add(listed.get(w));
  }
  // Single letters split by dots, spaces or dashes, joined back.
  const spelled = folded.match(/(?:\b[a-z][\s.\-_*]+){2,}[a-z]\b/g) ?? [];
  for (const run of spelled) {
    const joined = foldWord(run.replace(/[^a-z]/g, ''));
    if (listed.has(joined)) found.add(listed.get(joined));
  }
  return [...found];
}

/** Each http(s) link of a text, as its host and the whole link. */
export function links(text) {
  const out = [];
  for (const m of text.matchAll(/https?:\/\/[^\s<>"')]+/gi)) {
    try {
      const url = new URL(m[0]);
      out.push({ url: url.href, host: url.hostname.toLowerCase().replace(/^www\./, '') });
    } catch {
      // not a link after all
    }
  }
  return out;
}

/** Whether `host` is `listed` or under it. */
export function hostIn(host, listed) {
  return listed.some((h) => host === h || host.endsWith('.' + h));
}

/** Whether a link gets a preview card. */
export function previewed(host) {
  return hostIn(host, PREVIEW_HOSTS);
}

/** Share of the letters that are capitals, for a text with enough letters to judge. */
function shouting(text) {
  const letters = [...text].filter((c) => /\p{L}/u.test(c));
  if (letters.length < 12) return false;
  const upper = letters.filter((c) => c !== c.toLowerCase()).length;
  return upper / letters.length > 0.8;
}

/**
 * What automod says of one message: `{ ok: true }`, or `{ ok: false, rule, detail, strike }` where
 * `strike` says whether it counts toward the ladder (a shortener does not: it is a request to
 * resend). `recent` is the sender's own last messages, newest last, as `{ text, at }` (ms).
 */
export function judge(text, { now = Date.now(), recent = [], words: list = DEFAULT_WORDS, blocked = DEFAULT_BLOCKED_HOSTS, limits = {} } = {}) {
  const maxLength = limits.maxLength ?? 2000;
  const perWindow = limits.perWindow ?? 5;
  const windowMs = limits.windowMs ?? 8000;
  const trimmed = text.trim();
  if (!trimmed) return { ok: false, rule: 'empty', strike: false };
  if (trimmed.length > maxLength) return { ok: false, rule: 'too-long', detail: maxLength, strike: false };
  const bad = badWords(trimmed, list);
  if (bad.length) return { ok: false, rule: 'words', detail: bad, strike: true };
  const found = links(trimmed);
  const short = found.find((l) => hostIn(l.host, SHORTENERS));
  if (short) return { ok: false, rule: 'shortener', detail: short.host, strike: false };
  const block = found.find((l) => hostIn(l.host, blocked));
  if (block) return { ok: false, rule: 'blocked-link', detail: block.host, strike: true };
  const lower = trimmed.toLowerCase();
  if (found.length && BAIT.some((b) => lower.includes(b))) return { ok: false, rule: 'bait', strike: true };
  const inWindow = recent.filter((m) => now - m.at < windowMs);
  if (inWindow.length >= perWindow) return { ok: false, rule: 'too-fast', strike: true };
  const same = recent.filter((m) => now - m.at < 60_000 && m.text.trim().toLowerCase() === lower);
  if (same.length >= 2) return { ok: false, rule: 'repeat', strike: true };
  if (shouting(trimmed)) return { ok: false, rule: 'caps', strike: false };
  return { ok: true };
}

/**
 * What a strike gives: the step of the ladder for the strikes in the last day (`strikes`, this one
 * counted), as `{ action, until }` with `until` in ms (0 for a warning).
 */
export function punish(strikes, now = Date.now()) {
  const step = LADDER[Math.min(Math.max(strikes, 1), LADDER.length) - 1];
  if (step === 0) return { action: 'warn', until: 0 };
  if (step < 0) return { action: 'ban', until: now + 24 * 3600 * 1000 };
  return { action: 'mute', until: now + step * 1000 };
}
