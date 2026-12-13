export type CspDirectives = Readonly<Record<string, readonly string[]>>;

export const contentSecurityPolicy = (directives: CspDirectives): string =>
  Object.entries(directives)
    .map(([name, sources]) => [name, ...sources].join(" "))
    .join("; ");

export const siteCspDirectives = (inlineScriptHashes: readonly string[]): CspDirectives => ({
  "default-src": ["'none'"],
  "script-src": ["'self'", "'wasm-unsafe-eval'", ...inlineScriptHashes.map((hash) => `'${hash}'`)],
  "style-src": ["'self'"],
  // Vite inlines font files under 4 KiB as data: URIs (jetbrains-mono cyrillic-ext is 2,028 B).
  "font-src": ["'self'", "data:"],
  "img-src": ["'self'"],
  "connect-src": ["'self'"],
  "manifest-src": ["'self'"],
  "base-uri": ["'none'"],
  "form-action": ["'none'"],
  "frame-ancestors": ["'none'"],
  "object-src": ["'none'"],
  "upgrade-insecure-requests": [],
});
