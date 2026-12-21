# VCRR community server

Chat rooms, threads, files and automod for the launcher's Community tab, on Cloudflare Workers'
free tier (Workers + SQLite-backed Durable Objects). Players sign in with GitHub's device flow;
the GitHub token is used once to read the account and is never kept.

- `src/index.js`: routes, GitHub sign-in, session tokens (`src/session.js`).
- `src/chat.js`: the rooms in a phone's browser at `/chat`: read without an account, write
  after the same GitHub device sign-in. One page, no libraries, message text set only as text.
- `src/room.js`: one live room per Durable Object, WebSockets that hibernate when quiet.
- `src/hub.js`: players, threads, replies, reactions, reports, files, moderation.
- `src/automod.js`: words (English and Indonesian, look-alikes folded), links, flood, repeats.
- `src/media.js`: pictures, GIFs and gzipped logs only (by their bytes), 30/14-day expiry,
  oldest-first sweep past 80% of 5 GB, 50 MB per player a week. No videos: links to clips.

Tests: `npm test` (Node 22, no install: `node:sqlite` stands in for Durable Object storage).

Deploy (once): a free Cloudflare account, a GitHub OAuth app with device flow on, then
`npx wrangler login`, `npx wrangler secret put SESSION_SECRET`,
`npx wrangler secret put GITHUB_CLIENT_ID`, `npx wrangler deploy`.
