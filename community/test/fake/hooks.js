// Sends `cloudflare:workers` to the stand-in when tests run under Node.
export async function resolve(specifier, context, next) {
  if (specifier === 'cloudflare:workers') return { url: new URL('./workers.js', import.meta.url).href, shortCircuit: true };
  return next(specifier, context);
}
