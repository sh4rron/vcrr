// A stand-in for `cloudflare:workers` in tests: Durable Objects over node:sqlite.
export class DurableObject {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
  }
}
