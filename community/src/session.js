// Session tokens: the server's own, made once GitHub said who a player is. The GitHub token is
// used once to read the account and never kept. A token is `base64url(json).base64url(hmac)`.

const enc = new TextEncoder();

function b64url(bytes) {
  let s = '';
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function unb64url(text) {
  const s = atob(text.replace(/-/g, '+').replace(/_/g, '/'));
  return Uint8Array.from(s, (c) => c.charCodeAt(0));
}

async function key(secret) {
  return crypto.subtle.importKey('raw', enc.encode(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign', 'verify']);
}

/** A token for `user` (`{ id, login, avatar }`), good for `days`. */
export async function sign(user, secret, { now = Date.now(), days = 30 } = {}) {
  const body = b64url(enc.encode(JSON.stringify({ ...user, exp: now + days * 86_400_000 })));
  const mac = new Uint8Array(await crypto.subtle.sign('HMAC', await key(secret), enc.encode(body)));
  return `${body}.${b64url(mac)}`;
}

/** The user of a token, or null when it is not ours, changed or out of date. */
export async function verify(token, secret, { now = Date.now() } = {}) {
  if (typeof token !== 'string') return null;
  const [body, mac, extra] = token.split('.');
  if (!body || !mac || extra !== undefined) return null;
  let good;
  try {
    good = await crypto.subtle.verify('HMAC', await key(secret), unb64url(mac), enc.encode(body));
  } catch {
    return null;
  }
  if (!good) return null;
  try {
    const user = JSON.parse(new TextDecoder().decode(unb64url(body)));
    if (typeof user.exp !== 'number' || user.exp < now) return null;
    return { id: user.id, login: user.login, avatar: user.avatar };
  } catch {
    return null;
  }
}
