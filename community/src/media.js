// What a player may upload, told by the file's own first bytes (never its name), and how the
// stored files are kept under the free tier's 5 GB: old ones expire, the oldest go first when
// it fills, and each player has a weekly share.

/** Under the 2 MB a Durable Object's SQLite row may hold, with room for the row's other columns. */
export const MAX_BYTES = 1_900_000;
const DAY = 86_400_000;

/** Kinds kept, with how long. Videos are no kind: links to clips are the way to share them. */
export const KINDS = {
  png: { type: 'image/png', days: 30 },
  jpeg: { type: 'image/jpeg', days: 30 },
  gif: { type: 'image/gif', days: 30 },
  webp: { type: 'image/webp', days: 30 },
  log: { type: 'application/gzip', days: 14 },
};

function starts(bytes, sig, at = 0) {
  return sig.every((b, i) => bytes[at + i] === b);
}

/** The kind of a file by its bytes, or null for anything else (videos, programs, archives). */
export function sniff(bytes) {
  if (starts(bytes, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])) return 'png';
  if (starts(bytes, [0xff, 0xd8, 0xff])) return 'jpeg';
  if (starts(bytes, [0x47, 0x49, 0x46, 0x38])) return 'gif';
  if (starts(bytes, [0x52, 0x49, 0x46, 0x46]) && starts(bytes, [0x57, 0x45, 0x42, 0x50], 8)) return 'webp';
  // A log, gzipped by the launcher (deflate, method 8).
  if (starts(bytes, [0x1f, 0x8b, 0x08])) return 'log';
  return null;
}

/** Whether an upload is taken: `{ ok, kind }` or `{ ok: false, why }`. */
export function accept(bytes, { usedThisWeek = 0, weekly = 50 * 1024 * 1024 } = {}) {
  if (!bytes.length) return { ok: false, why: 'empty' };
  if (bytes.length > MAX_BYTES) return { ok: false, why: 'too-big' };
  const kind = sniff(bytes);
  if (!kind) return { ok: false, why: 'kind' };
  if (usedThisWeek + bytes.length > weekly) return { ok: false, why: 'weekly-share' };
  return { ok: true, kind };
}

/**
 * The stored files to delete now (`files`: `{ id, kind, size, at }`): every one past its kind's
 * days, then, while what is left is over `high` of `quota`, the oldest until it is under `low`.
 */
export function sweep(files, { now = Date.now(), quota = 5 * 1024 ** 3, high = 0.8, low = 0.6 } = {}) {
  const gone = new Set();
  for (const f of files) {
    const days = KINDS[f.kind]?.days ?? 0;
    if (now - f.at > days * DAY) gone.add(f.id);
  }
  let left = files.filter((f) => !gone.has(f.id));
  let used = left.reduce((n, f) => n + f.size, 0);
  if (used > quota * high) {
    for (const f of [...left].sort((a, b) => a.at - b.at)) {
      if (used <= quota * low) break;
      gone.add(f.id);
      used -= f.size;
    }
  }
  return [...gone];
}
