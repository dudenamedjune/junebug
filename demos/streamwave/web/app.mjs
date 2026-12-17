/**
 * Streamwave web adapter.
 *
 * The junebug guest owns every bit of application state. This module mounts
 * the guest wasm with a capability bag (KV world + snapshot wrapper), keeps
 * the newest decoded State, renders the UI, and forwards user intent with
 * `session.sendAction(action, fields)`.
 *
 * Rendering rules that keep the UI feeling native:
 * - Focusable text fields (search, profile rename) are persistent DOM nodes,
 *   never recreated by a snapshot render, so typing and carets survive.
 * - Regions re-render only when their inputs change.
 * - The player DOM + <video> element are persistent; ticks are driven by the
 *   video clock when it is truly playing and by a fallback clock otherwise
 *   (blocked autoplay, slow network, or an unreachable sample stream).
 */
import { mount, capabilityBag, decodeState } from "/vendor/host.mjs";

/* ------------------------------------------------------------------------- */
/* Constants                                                                  */
/* ------------------------------------------------------------------------- */

const SAMPLE_VIDEO_URL =
  "https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/ForBiggerBlazes.mp4";
const SIM_CLIP_SECONDS = 60;

const ICONS = {
  play: '<path d="M8 5v14l11-7z" fill="currentColor" stroke="none"/>',
  pause:
    '<rect x="6" y="5" width="4" height="14" rx="1.2" fill="currentColor" stroke="none"/><rect x="14" y="5" width="4" height="14" rx="1.2" fill="currentColor" stroke="none"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  check: '<path d="M4.5 12.6l5 5 10-11.2"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5"/><circle cx="12" cy="7.6" r="1" fill="currentColor" stroke="none"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>',
  home: '<path d="M4 11.5L12 4l8 7.5"/><path d="M6 10v9h12v-9"/>',
  bookmark: '<path d="M6.5 4h11a1 1 0 0 1 1 1v15l-6.5-4-6.5 4V5a1 1 0 0 1 1-1z"/>',
  user: '<circle cx="12" cy="8.5" r="3.5"/><path d="M5 20c1.2-3.6 3.8-5.2 7-5.2s5.8 1.6 7 5.2"/>',
  film: '<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><path d="M8 5v14M16 5v14M3.5 9.5H8M16 9.5h4.5M3.5 14.5H8M16 14.5h4.5"/>',
  trash: '<path d="M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12"/>',
  chevron: '<path d="M9 6l6 6-6 6"/>',
  spark: '<path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"/>',
};

function icon(name, extraClass) {
  return (
    '<svg class="icon' + (extraClass ? " " + extraClass : "") +
    '" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">' +
    (ICONS[name] || "") + "</svg>"
  );
}

const LOGO_MARK =
  '<svg class="brand-mark" viewBox="0 0 40 40" aria-hidden="true" focusable="false">' +
  '<defs><linearGradient id="sw-logo-grad" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff556c"/><stop offset="1" stop-color="#ffc857"/></linearGradient></defs>' +
  '<rect x="1" y="1" width="38" height="38" rx="11" fill="rgba(255,45,75,.16)" stroke="rgba(255,255,255,.16)"/>' +
  '<path d="M7 23.5c4.3-6.4 8.7-6.4 13 0s8.7 6.4 13-2.5" fill="none" stroke="url(#sw-logo-grad)" stroke-width="3.6" stroke-linecap="round"/>' +
  '<path d="M7 15.5c4.3-6.4 8.7-6.4 13 0s8.7 6.4 13-2.5" fill="none" stroke="#fff" stroke-opacity=".82" stroke-width="2.2" stroke-linecap="round"/>' +
  "</svg>";

/* ------------------------------------------------------------------------- */
/* Small utilities                                                            */
/* ------------------------------------------------------------------------- */

function esc(value) {
  return String(value == null ? "" : value).replace(/[&<>"']/g, function (ch) {
    if (ch === "&") return "&amp;";
    if (ch === "<") return "&lt;";
    if (ch === ">") return "&gt;";
    if (ch === '"') return "&quot;";
    return "&#39;";
  });
}

function xmlEsc(value) {
  return String(value == null ? "" : value).replace(/[&<>"']/g, function (ch) {
    if (ch === "&") return "&amp;";
    if (ch === "<") return "&lt;";
    if (ch === ">") return "&gt;";
    if (ch === '"') return "&quot;";
    return "&apos;";
  });
}

function messageOf(err) {
  if (err && typeof err === "object" && err.message) return String(err.message);
  return String(err == null ? "Unknown error" : err);
}

function n1(value) {
  return Math.round(value * 10) / 10;
}

function clamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

function hashString(text) {
  let h = 2166136261 >>> 0;
  const s = String(text == null ? "" : text);
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

function mulberry32(seed) {
  let a = seed >>> 0;
  return function () {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function rnd(rand, min, max) {
  return min + rand() * (max - min);
}

function mixHash(text) {
  let h = hashString(text);
  h ^= h >>> 16;
  h = Math.imul(h, 0x7feb352d) >>> 0;
  h ^= h >>> 15;
  h = Math.imul(h, 0x846ca68b) >>> 0;
  h ^= h >>> 16;
  return h >>> 0;
}

// Every state snapshot arrives as freshly parsed JSON, so catalog arrays are
// new objects each time. This version counter only moves when the catalog's
// content actually changes, which keeps region signatures stable.
let catalogVersion = 0;
let lastCatalogFingerprint = "";
let catalogVersionReady = false;

function catalogFingerprint(catalog) {
  try {
    return JSON.stringify(catalog);
  } catch (_) {
    return "len:" + (catalog ? catalog.length : 0);
  }
}

function syncCatalogVersion(catalog) {
  if (!catalogVersionReady) {
    catalogVersionReady = true;
    lastCatalogFingerprint = catalogFingerprint(catalog);
    catalogVersion = 1;
    return;
  }
  const next = catalogFingerprint(catalog);
  if (next !== lastCatalogFingerprint) {
    lastCatalogFingerprint = next;
    catalogVersion += 1;
  }
}

/* ------------------------------------------------------------------------- */
/* Generated key art: deterministic inline SVG posters and backdrops          */
/* ------------------------------------------------------------------------- */

const FONT_SANS = "'Helvetica Neue', Helvetica, Arial, sans-serif";
const FONT_SERIF = "Georgia, 'Times New Roman', serif";
const FONT_MONO = "'SF Mono', Menlo, Consolas, 'Courier New', monospace";

const PALETTES = [
  { bg: "#040714", mid: "#101a4a", accent: "#3fe0ff", glow: "#ff3d7f", ink: "#eef7ff", font: FONT_SANS, keys: ["sci-fi", "space", "future"] },
  { bg: "#050b12", mid: "#123a4a", accent: "#60f0d0", glow: "#8a6bff", ink: "#ecfffb", font: FONT_MONO, keys: ["sci-fi", "cyber", "tech"] },
  { bg: "#0d0909", mid: "#301a16", accent: "#ff7a3d", glow: "#ffd166", ink: "#fff4e8", font: FONT_SANS, keys: ["thriller", "crime", "heist"] },
  { bg: "#07090d", mid: "#1c2733", accent: "#ff4058", glow: "#ffb84d", ink: "#f6f0e8", font: FONT_SANS, keys: ["thriller", "noir", "mystery"] },
  { bg: "#07130f", mid: "#12382f", accent: "#f3c969", glow: "#8a6bff", ink: "#fbf4e4", font: FONT_SERIF, keys: ["fantasy", "magic", "epic"] },
  { bg: "#0a0f1f", mid: "#23335a", accent: "#ffb347", glow: "#ff6b8b", ink: "#fff6ea", font: FONT_SANS, keys: ["adventure", "family", "fantasy"] },
  { bg: "#170712", mid: "#551a3c", accent: "#ff8fa3", glow: "#ffd6a5", ink: "#fff1f4", font: FONT_SERIF, keys: ["romance", "love"] },
  { bg: "#120c1c", mid: "#3c1e4f", accent: "#f59a6b", glow: "#ffd6a5", ink: "#fbf2ea", font: FONT_SERIF, keys: ["drama", "romance", "slice of life"] },
  { bg: "#04201f", mid: "#0e5357", accent: "#ffd23f", glow: "#ff6b6b", ink: "#fffbe9", font: FONT_SANS, keys: ["comedy", "fun"] },
  { bg: "#0a2a2e", mid: "#14525c", accent: "#ffcf5c", glow: "#ff8a6b", ink: "#fff9e8", font: FONT_SANS, keys: ["comedy", "slice of life", "family"] },
  { bg: "#04130f", mid: "#0f3a31", accent: "#7ee0c3", glow: "#ffe08a", ink: "#effff8", font: FONT_SANS, keys: ["documentary", "nature"] },
  { bg: "#03101c", mid: "#0d3350", accent: "#46d3e6", glow: "#a98bff", ink: "#eef8ff", font: FONT_SANS, keys: ["documentary", "ocean"] },
  { bg: "#0a0f1c", mid: "#232f4d", accent: "#ff8a3d", glow: "#ffd166", ink: "#fff7ec", font: FONT_SANS, keys: ["action", "adventure"] },
  { bg: "#100b10", mid: "#34202b", accent: "#ff4d3d", glow: "#ffc857", ink: "#fff2e6", font: FONT_SANS, keys: ["action", "crime"] },
  { bg: "#140a18", mid: "#44204a", accent: "#ff9a76", glow: "#ffe0a8", ink: "#fdf2ee", font: FONT_SERIF, keys: ["drama"] },
  { bg: "#06111f", mid: "#12324a", accent: "#5ad1e6", glow: "#c7a6ff", ink: "#eef8ff", font: FONT_MONO, keys: ["mystery"] },
  { bg: "#110a2e", mid: "#431d82", accent: "#ffd23f", glow: "#4de1ff", ink: "#fff9e6", font: FONT_SANS, keys: ["animation", "kids"] },
  { bg: "#1a0a3a", mid: "#5b2a9e", accent: "#ff7ab8", glow: "#ffd23f", ink: "#fff5fb", font: FONT_SANS, keys: ["animation", "family", "fantasy"] },
];

function paletteFor(genres, seed) {
  const wanted = (genres || []).map(function (g) { return String(g).toLowerCase(); });
  const pool = [];
  for (let i = 0; i < PALETTES.length; i++) {
    const keys = PALETTES[i].keys;
    for (let k = 0; k < wanted.length; k++) {
      if (keys.indexOf(wanted[k]) !== -1) {
        pool.push(i);
        break;
      }
    }
  }
  const choices = pool.length ? pool : PALETTES.map(function (_, i) { return i; });
  return PALETTES[choices[(seed >>> 0) % choices.length]];
}

function artDefs(pal) {
  return (
    "<defs>" +
    '<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="' + pal.bg + '"/><stop offset="0.55" stop-color="' + pal.mid + '"/><stop offset="1" stop-color="' + pal.bg + '"/></linearGradient>' +
    '<radialGradient id="glow" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="' + pal.glow + '" stop-opacity="0.9"/><stop offset="0.42" stop-color="' + pal.accent + '" stop-opacity="0.38"/><stop offset="1" stop-color="' + pal.accent + '" stop-opacity="0"/></radialGradient>' +
    '<linearGradient id="beam" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="' + pal.accent + '" stop-opacity="0.8"/><stop offset="0.6" stop-color="' + pal.glow + '" stop-opacity="0.25"/><stop offset="1" stop-color="' + pal.accent + '" stop-opacity="0"/></linearGradient>' +
    '<linearGradient id="floor" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="' + pal.accent + '" stop-opacity="0.34"/><stop offset="0.4" stop-color="' + pal.mid + '" stop-opacity="0.55"/><stop offset="1" stop-color="' + pal.bg + '" stop-opacity="0.96"/></linearGradient>' +
    '<linearGradient id="vignette" x1="0" y1="0" x2="0" y2="1"><stop offset="0.4" stop-color="' + pal.bg + '" stop-opacity="0"/><stop offset="0.74" stop-color="' + pal.bg + '" stop-opacity="0.72"/><stop offset="1" stop-color="' + pal.bg + '" stop-opacity="0.97"/></linearGradient>' +
    '<linearGradient id="topDim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000000" stop-opacity="0.32"/><stop offset="0.3" stop-color="#000000" stop-opacity="0"/></linearGradient>' +
    '<linearGradient id="sideDim" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="' + pal.bg + '" stop-opacity="0.55"/><stop offset="0.45" stop-color="' + pal.bg + '" stop-opacity="0"/></linearGradient>' +
    "</defs>"
  );
}

function starsLayer(w, h, rand, count, color, yMax) {
  let out = "";
  for (let i = 0; i < count; i++) {
    const x = rnd(rand, 0, w);
    const y = rnd(rand, 0, h * (yMax || 0.7));
    const r = rnd(rand, 0.6, 1.9);
    const o = rnd(rand, 0.18, 0.6);
    out += '<circle cx="' + n1(x) + '" cy="' + n1(y) + '" r="' + n1(r) + '" fill="' + color + '" opacity="' + n1(o) + '"/>';
  }
  return out;
}

function ridgePath(w, h, baseY, amp, rand, points) {
  const pts = [[0, h * baseY]];
  const seg = w / (points - 1);
  for (let i = 1; i < points - 1; i++) {
    const up = i % 2 === 1;
    const y = h * baseY - (up ? rnd(rand, amp * 0.65, amp) : rnd(rand, -amp * 0.15, amp * 0.4));
    pts.push([seg * i + rnd(rand, -seg * 0.12, seg * 0.12), y]);
  }
  pts.push([w, h * (baseY - rnd(rand, -amp * 0.1, amp * 0.45))]);
  return "M" + pts.map(function (p) { return n1(p[0]) + " " + n1(p[1]); }).join(" L ") +
    " L " + w + " " + h + " L 0 " + h + " Z";
}

function artScene(w, h, pal, rand, variant, isWide) {
  const m = Math.min(w, h);
  const focalX = isWide ? w * rnd(rand, 0.52, 0.74) : w * rnd(rand, 0.34, 0.66);
  const starCount = isWide ? 46 : 22;
  let s = starsLayer(w, h, rand, starCount, pal.ink, 0.66);

  if (variant === 0) {
    /* Eclipse over a glowing horizon */
    const cx = focalX;
    const cy = h * rnd(rand, 0.3, 0.42);
    const R = m * rnd(rand, 0.2, 0.27);
    const shift = R * rnd(rand, 0.28, 0.42);
    const dir = rand() > 0.5 ? 1 : -1;
    s += '<circle cx="' + n1(cx) + '" cy="' + n1(cy) + '" r="' + n1(R * 2.6) + '" fill="url(#glow)"/>';
    s += '<circle cx="' + n1(cx) + '" cy="' + n1(cy) + '" r="' + n1(R) + '" fill="' + pal.accent + '" opacity="0.95"/>';
    s += '<circle cx="' + n1(cx + shift * dir) + '" cy="' + n1(cy - R * 0.1) + '" r="' + n1(R * 0.94) + '" fill="' + pal.bg + '" opacity="0.9"/>';
    s += '<ellipse cx="' + n1(cx) + '" cy="' + n1(cy + R * 0.55) + '" rx="' + n1(R * 2.3) + '" ry="' + n1(R * 0.42) + '" fill="none" stroke="' + pal.glow + '" stroke-width="' + n1(m * 0.007) + '" opacity="0.7" transform="rotate(' + n1(-16 * dir) + " " + n1(cx) + " " + n1(cy + R * 0.55) + ')"/>';
    s += '<rect x="0" y="' + n1(h * 0.62) + '" width="' + w + '" height="' + n1(h * 0.4) + '" fill="url(#floor)"/>';
    return s;
  }

  if (variant === 1) {
    /* Layered mountain ridges under a low sun */
    const sunX = focalX;
    const sunY = h * rnd(rand, 0.3, 0.4);
    const sunR = m * rnd(rand, 0.15, 0.21);
    s += '<circle cx="' + n1(sunX) + '" cy="' + n1(sunY) + '" r="' + n1(sunR * 2.5) + '" fill="url(#glow)" opacity="0.9"/>';
    s += '<circle cx="' + n1(sunX) + '" cy="' + n1(sunY) + '" r="' + n1(sunR) + '" fill="' + pal.glow + '" opacity="0.92"/>';
    const back = ridgePath(w, h, isWide ? 0.8 : 0.72, 0.23, rand, isWide ? 8 : 6);
    const front = ridgePath(w, h, isWide ? 0.9 : 0.85, 0.16, rand, isWide ? 7 : 5);
    s += '<path d="' + back + '" fill="' + pal.mid + '" opacity="0.92"/>';
    s += '<path d="' + back + '" fill="none" stroke="' + pal.accent + '" stroke-opacity="0.4" stroke-width="2"/>';
    s += '<path d="' + front + '" fill="' + pal.bg + '" opacity="0.97"/>';
    return s;
  }

  if (variant === 2) {
    /* Concentric signal rings */
    const cx = focalX;
    const cy = h * rnd(rand, 0.34, 0.44);
    const base = m * 0.105;
    s += '<circle cx="' + n1(cx) + '" cy="' + n1(cy) + '" r="' + n1(m * 0.5) + '" fill="url(#glow)" opacity="0.85"/>';
    for (let i = 1; i <= 6; i++) {
      const r = base * i * rnd(rand, 0.95, 1.08);
      const col = i % 2 ? pal.accent : pal.glow;
      const sw = Math.max(1.4, m * 0.013 - i * 0.6);
      const dash = i % 3 === 0 ? ' stroke-dasharray="' + n1(r * 0.62) + " " + n1(r * 0.26) + '"' : "";
      s += '<circle cx="' + n1(cx) + '" cy="' + n1(cy) + '" r="' + n1(r) + '" fill="none" stroke="' + col + '" stroke-width="' + n1(sw) + '" opacity="' + n1(0.92 - i * 0.11) + '"' + dash + "/>";
    }
    s += '<circle cx="' + n1(cx) + '" cy="' + n1(cy) + '" r="' + n1(base * 0.52) + '" fill="' + pal.ink + '" opacity="0.92"/>';
    s += '<ellipse cx="' + n1(cx) + '" cy="' + n1(cy) + '" rx="' + n1(base * 5.2) + '" ry="' + n1(base * 1.8) + '" fill="none" stroke="' + pal.ink + '" stroke-opacity="0.35" stroke-width="2" transform="rotate(-24 ' + n1(cx) + " " + n1(cy) + ')"/>';
    return s;
  }

  if (variant === 3) {
    /* Projector beams fanning down from above */
    const ox = isWide ? w * rnd(rand, 0.56, 0.66) : w * rnd(rand, 0.42, 0.58);
    const oy = h * rnd(rand, 0.24, 0.34);
    s += '<circle cx="' + n1(ox) + '" cy="' + n1(oy) + '" r="' + n1(m * 0.46) + '" fill="url(#glow)"/>';
    s += '<circle cx="' + n1(ox) + '" cy="' + n1(oy) + '" r="' + n1(m * 0.085) + '" fill="' + pal.ink + '" opacity="0.9"/>';
    const bx = ox;
    const by = -h * 0.12;
    const yEnd = h * 1.05;
    for (let i = 0; i < 5; i++) {
      const theta = ((-36 + i * 15 + rnd(rand, -3, 3)) * Math.PI) / 180;
      const xEnd = bx + (yEnd - by) * Math.tan(theta);
      const half = m * rnd(rand, 0.012, 0.032);
      s += '<polygon points="' + n1(bx - half) + " " + n1(by) + " " + n1(bx + half) + " " + n1(by) + " " + n1(xEnd + half * 3) + " " + n1(yEnd) + " " + n1(xEnd - half * 3) + " " + n1(yEnd) + '" fill="url(#beam)" opacity="' + n1(rnd(rand, 0.35, 0.7)) + '"/>';
    }
    s += '<circle cx="' + n1(ox) + '" cy="' + n1(oy) + '" r="' + n1(m * 0.17) + '" fill="none" stroke="' + pal.glow + '" stroke-opacity="0.55" stroke-width="2.5" stroke-dasharray="6 14"/>';
    return s;
  }

  if (variant === 4) {
    /* Streamwave: layered tide lines under a bright moon */
    const sunX = focalX;
    const sunY = h * rnd(rand, 0.28, 0.37);
    const sunR = m * rnd(rand, 0.13, 0.19);
    s += '<circle cx="' + n1(sunX) + '" cy="' + n1(sunY) + '" r="' + n1(sunR * 2.5) + '" fill="url(#glow)" opacity="0.88"/>';
    s += '<circle cx="' + n1(sunX) + '" cy="' + n1(sunY) + '" r="' + n1(sunR) + '" fill="' + pal.glow + '" opacity="0.94"/>';
    const startBase = isWide ? 0.5 : 0.42;
    const step = isWide ? 0.082 : 0.1;
    for (let i = 0; i < 5; i++) {
      const baseY = h * (startBase + i * step);
      const amp = h * rnd(rand, 0.028, 0.055) * (i % 2 ? -1 : 1);
      const dir = rand() > 0.5 ? 1 : -1;
      const d =
        "M0 " + n1(baseY) +
        " C " + n1(w * 0.2) + " " + n1(baseY - amp * dir) + ", " + n1(w * 0.3) + " " + n1(baseY - amp * dir) + ", " + n1(w * 0.5) + " " + n1(baseY) +
        " S " + n1(w * 0.82) + " " + n1(baseY + amp * dir) + ", " + w + " " + n1(baseY - amp * dir * 0.6) +
        " L " + w + " " + h + " L 0 " + h + " Z";
      const fill = i === 0 ? pal.accent : i % 2 ? pal.mid : pal.bg;
      const op = i === 0 ? 0.85 : i === 1 ? 0.86 : 0.96;
      s += '<path d="' + d + '" fill="' + fill + '" opacity="' + op + '"/>';
      if (i === 0) {
        s += '<path d="' + d + '" fill="none" stroke="' + pal.ink + '" stroke-opacity="0.38" stroke-width="2"/>';
      }
    }
    return s;
  }

  /* Variant 5: glowing archway and reflection lines */
  const cx = focalX;
  const cy = h * rnd(rand, 0.36, 0.46);
  const aw = m * rnd(rand, 0.16, 0.21);
  const ah = m * rnd(rand, 0.44, 0.52);
  const topY = cy - ah * 0.36;
  const botY = cy + ah * 0.62;
  s += '<circle cx="' + n1(cx) + '" cy="' + n1(cy + ah * 0.15) + '" r="' + n1(m * 0.55) + '" fill="url(#glow)" opacity="0.9"/>';
  s += '<path d="M ' + n1(cx - aw) + " " + n1(botY) + " L " + n1(cx - aw) + " " + n1(topY + aw) + " A " + n1(aw) + " " + n1(aw) + " 0 0 1 " + n1(cx + aw) + " " + n1(topY + aw) + " L " + n1(cx + aw) + " " + n1(botY) + ' Z" fill="' + pal.accent + '" opacity="0.94"/>';
  s += '<path d="M ' + n1(cx - aw * 0.62) + " " + n1(botY) + " L " + n1(cx - aw * 0.62) + " " + n1(topY + aw) + " A " + n1(aw * 0.62) + " " + n1(aw * 0.62) + " 0 0 1 " + n1(cx + aw * 0.62) + " " + n1(topY + aw) + " L " + n1(cx + aw * 0.62) + " " + n1(botY) + ' Z" fill="' + pal.ink + '" opacity="0.88"/>';
  s += '<ellipse cx="' + n1(cx) + '" cy="' + n1(botY) + '" rx="' + n1(aw * 2.3) + '" ry="' + n1(m * 0.04) + '" fill="' + pal.glow + '" opacity="0.42"/>';
  for (let i = 1; i <= 4; i++) {
    const rw = aw * (2.8 - i * 0.35);
    s += '<rect x="' + n1(cx - rw / 2) + '" y="' + n1(botY + i * m * 0.03) + '" width="' + n1(rw) + '" height="' + n1(m * 0.008) + '" rx="2" fill="' + pal.accent + '" opacity="' + n1(0.34 - i * 0.06) + '"/>';
  }
  return s;
}

function wrapTitle(title, maxChars) {
  const words = String(title || "Untitled").toUpperCase().split(/\s+/).filter(Boolean);
  const lines = [];
  let cur = "";
  for (let i = 0; i < words.length; i++) {
    const w = words[i];
    if (!cur) cur = w;
    else if ((cur + " " + w).length <= maxChars) cur += " " + w;
    else {
      lines.push(cur);
      cur = w;
    }
  }
  if (cur) lines.push(cur);
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (line.length <= maxChars + 2) {
      out.push(line);
      continue;
    }
    let chunk = "";
    for (const ch of line) {
      if ((chunk + ch).length > maxChars) {
        out.push(chunk);
        chunk = ch;
      } else {
        chunk += ch;
      }
    }
    if (chunk) out.push(chunk);
  }
  return out.slice(0, 3);
}

function posterSvg(title) {
  const key = String(title.id) + "|" + String(title.title);
  const seed = hashString("poster|" + key);
  const rand = mulberry32(seed);
  const pal = paletteFor(title.genres, seed);
  const variant = mixHash("poster" + key + "663") % 6;
  const isSerif = pal.font === FONT_SERIF;
  const isMono = pal.font === FONT_MONO;
  const art = artScene(400, 600, pal, rand, variant, false);
  const lines = wrapTitle(title.title, 11);
  const longest = Math.max.apply(null, lines.map(function (l) { return l.length; }).concat([1]));
  const fs = clamp(Math.floor(336 / (longest * 0.6)), 28, 54);
  const lh = fs * 1.0;
  const baseY = 556;
  const titleTop = baseY - (lines.length - 1) * lh - fs * 0.78;
  const barY = clamp(titleTop - 16, 52, 500);
  const genreText = (title.genres || []).slice(0, 2).join(" · ").toUpperCase() || "STREAMWAVE";
  let titleSvg = "";
  for (let i = 0; i < lines.length; i++) {
    const y = baseY - (lines.length - 1 - i) * lh;
    const spacing = isMono ? -fs * 0.04 : -fs * 0.02;
    titleSvg +=
      '<text x="28" y="' + n1(y) + '" font-family="' + pal.font + '" font-size="' + fs + '" font-weight="' + (isSerif ? "700" : "900") +
      '" fill="' + pal.ink + '" letter-spacing="' + n1(spacing) + '">' + xmlEsc(lines[i]) + "</text>";
  }
  return (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 600" width="400" height="600">' +
    artDefs(pal) +
    '<rect width="400" height="600" fill="url(#bg)"/>' +
    art +
    '<rect width="400" height="600" fill="url(#topDim)"/>' +
    '<rect width="400" height="600" fill="url(#vignette)"/>' +
    '<text x="28" y="' + n1(barY - 12) + '" font-family="Helvetica, Arial, sans-serif" font-size="9.5" font-weight="700" letter-spacing="1.8" fill="' + pal.ink + '" opacity="0.72">' + xmlEsc(genreText) + "</text>" +
    '<rect x="28" y="' + n1(barY) + '" width="40" height="4" rx="2" fill="' + pal.accent + '"/>' +
    titleSvg +
    '<text x="28" y="582" font-family="Helvetica, Arial, sans-serif" font-size="9" font-weight="700" letter-spacing="2.4" fill="' + pal.ink + '" opacity="0.62">A STREAMWAVE ORIGINAL</text>' +
    "</svg>"
  );
}

function backdropSvg(title) {
  const key = String(title.id) + "|" + String(title.title);
  const seed = hashString("backdrop|" + key);
  const rand = mulberry32(seed);
  const pal = paletteFor(title.genres, seed);
  const variant = mixHash("backdrop" + key + "1447") % 6;
  const art = artScene(1600, 900, pal, rand, variant, true);
  return (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 900" width="1600" height="900" preserveAspectRatio="xMidYMid slice">' +
    artDefs(pal) +
    '<rect width="1600" height="900" fill="url(#bg)"/>' +
    art +
    '<rect width="1600" height="900" fill="url(#sideDim)"/>' +
    '<rect width="1600" height="900" fill="url(#topDim)"/>' +
    '<rect y="520" width="1600" height="380" fill="url(#vignette)"/>' +
    "</svg>"
  );
}

const artCache = new Map();
function artURI(title, kind) {
  const key = String(title.id || title.title || "art") + "|" + kind + "|" + (title.genres || []).join(",");
  let uri = artCache.get(key);
  if (!uri) {
    let svg = "";
    try {
      svg = kind === "poster" ? posterSvg(title) : backdropSvg(title);
    } catch (_) {
      svg =
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 600"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#131327"/><stop offset="1" stop-color="#3d1020"/></linearGradient></defs><rect width="400" height="600" fill="url(#g)"/><circle cx="290" cy="190" r="110" fill="#ff2d4b" opacity="0.55"/></svg>';
    }
    uri = "data:image/svg+xml;charset=utf-8," +
      encodeURIComponent(svg).replace(/'/g, "%27").replace(/\(/g, "%28").replace(/\)/g, "%29");
    artCache.set(key, uri);
  }
  return uri;
}

/* ------------------------------------------------------------------------- */
/* State helpers                                                              */
/* ------------------------------------------------------------------------- */

function defaultState() {
  return {
    route: "home",
    catalog: [],
    query: "",
    selected: "noneSelected",
    myList: [],
    playback: "idle",
    progress: {},
    profile: "Guest",
    profileLoaded: false,
    saveProfile: false,
    myListLoaded: false,
    saveMyList: false,
    loading: true,
    error: "",
  };
}

function normalizeState(raw) {
  const s = raw && typeof raw === "object" ? raw : {};
  const base = defaultState();
  let route = base.route;
  if (s.route === "search" || s.route === "myList" || s.route === "home") route = s.route;
  const progress = s.progress && typeof s.progress === "object" && !Array.isArray(s.progress) ? s.progress : {};
  return {
    route: route,
    catalog: Array.isArray(s.catalog) ? s.catalog : [],
    query: typeof s.query === "string" ? s.query : "",
    selected: s.selected == null ? "noneSelected" : s.selected,
    myList: Array.isArray(s.myList) ? s.myList.map(String) : [],
    playback: s.playback == null ? "idle" : s.playback,
    progress: progress,
    profile: typeof s.profile === "string" ? s.profile : "",
    profileLoaded: Boolean(s.profileLoaded),
    saveProfile: Boolean(s.saveProfile),
    myListLoaded: Boolean(s.myListLoaded),
    saveMyList: Boolean(s.saveMyList),
    loading: Boolean(s.loading),
    error: typeof s.error === "string" ? s.error : "",
  };
}

function selectedIdOf(state) {
  const s = state && state.selected;
  if (!s) return null;
  if (typeof s === "string") return null;
  if (typeof s === "object") {
    if (s.selected && typeof s.selected === "object" && s.selected.id != null) return String(s.selected.id);
    if (s.case && s.case.selected && s.case.selected.id != null) return String(s.case.selected.id);
    if ((s.role === "selected" || s.kind === "selected") && s.id != null) return String(s.id);
  }
  return null;
}

function playbackOf(state) {
  const p = state && state.playback;
  if (p && typeof p === "object") {
    if (p.playing && typeof p.playing === "object" && p.playing.id != null) {
      return { status: "playing", id: String(p.playing.id) };
    }
    if (p.paused && typeof p.paused === "object" && p.paused.id != null) {
      return { status: "paused", id: String(p.paused.id) };
    }
    if (p.case && p.case.playing && p.case.playing.id != null) {
      return { status: "playing", id: String(p.case.playing.id) };
    }
    if (p.case && p.case.paused && p.case.paused.id != null) {
      return { status: "paused", id: String(p.case.paused.id) };
    }
    if ((p.role === "playing" || p.kind === "playing") && p.id != null) {
      return { status: "playing", id: String(p.id) };
    }
    if ((p.role === "paused" || p.kind === "paused") && p.id != null) {
      return { status: "paused", id: String(p.id) };
    }
  }
  return { status: "idle", id: null };
}

function playbackActive(state) {
  return playbackOf(state).status !== "idle";
}

function indexTitles(catalog) {
  const map = new Map();
  for (let i = 0; i < catalog.length; i++) {
    const t = catalog[i];
    if (t && t.id != null) map.set(String(t.id), t);
  }
  return map;
}

function findTitle(catalog, id) {
  if (!Array.isArray(catalog)) return null;
  const wanted = String(id);
  for (let i = 0; i < catalog.length; i++) {
    if (catalog[i] && String(catalog[i].id) === wanted) return catalog[i];
  }
  return null;
}

function progressSeconds(state, id) {
  const raw = state && state.progress ? state.progress[String(id)] : 0;
  const num = Number(raw);
  return Number.isFinite(num) && num > 0 ? num : 0;
}

function progressSig(state) {
  const catalog = state.catalog || [];
  return catalog
    .map(function (t) {
      const v = progressSeconds(state, t.id);
      return v > 0 ? Math.round(v) : 0;
    })
    .join(",");
}

function parseDurationSeconds(duration) {
  if (typeof duration === "number" && Number.isFinite(duration)) return Math.max(0, Math.round(duration * 60));
  const s = String(duration == null ? "" : duration).toLowerCase();
  const hm = s.match(/(\d+)\s*h/);
  const mm = s.match(/(\d+)\s*m/);
  if (hm || mm) {
    return (hm ? parseInt(hm[1], 10) * 3600 : 0) + (mm ? parseInt(mm[1], 10) * 60 : 0);
  }
  const ep = s.match(/(\d+)\s*(episode|ep|season|part)/);
  if (ep) return parseInt(ep[1], 10) * 45 * 60;
  return 0;
}

function formatDuration(duration) {
  if (duration == null) return "";
  if (typeof duration === "number" && Number.isFinite(duration)) {
    const total = Math.max(0, Math.round(duration));
    const h = Math.floor(total / 60);
    const m = total % 60;
    return h > 0 ? h + "h " + String(m).padStart(2, "0") + "m" : m + "m";
  }
  return String(duration);
}

function formatTime(seconds) {
  const total = Math.max(0, Math.floor(Number(seconds) || 0));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return h + ":" + String(m).padStart(2, "0") + ":" + String(s).padStart(2, "0");
  return m + ":" + String(s).padStart(2, "0");
}

function progressPct(title, seconds) {
  if (!(seconds > 0)) return 0;
  const total = parseDurationSeconds(title && title.duration);
  if (total > 0) return clamp(Math.round((seconds / total) * 100), 3, 100);
  return clamp(Math.round((seconds / 3600) * 100), 3, 100);
}

function matchPct(title) {
  return 90 + (hashString(String(title.id) + "|match") % 10);
}

function sanitizeTitle(raw) {
  const t = raw && typeof raw === "object" ? raw : {};
  let year = 0;
  if (typeof t.year === "number" && Number.isInteger(t.year)) year = t.year;
  else {
    const parsed = parseInt(String(t.year == null ? "" : t.year), 10);
    if (Number.isFinite(parsed)) year = parsed;
  }
  let genres = [];
  if (Array.isArray(t.genres)) genres = t.genres.map(String);
  else if (t.genres != null) genres = [String(t.genres)];
  return {
    id: String(t.id == null ? "" : t.id),
    title: String(t.title == null ? "Untitled" : t.title),
    year: year,
    rating: String(t.rating == null ? "" : t.rating),
    duration: String(t.duration == null ? "" : t.duration),
    genres: genres,
    description: String(t.description == null ? "" : t.description),
    shelf: String(t.shelf == null ? "" : t.shelf).trim() || "More to Explore",
    hero: Boolean(t.hero),
  };
}

/* ------------------------------------------------------------------------- */
/* Application shell                                                          */
/* ------------------------------------------------------------------------- */

const app = document.getElementById("app");

function shellHtml() {
  return (
    '<header class="topnav" data-topnav>' +
    '<div class="nav-inner">' +
    '<a class="brand" href="#home" data-action="openHome" aria-label="Streamwave — go to Home">' + LOGO_MARK + '<span class="brand-word">STREAMWAVE</span></a>' +
    '<nav class="nav-links" aria-label="Primary">' +
    '<button type="button" class="nav-link" data-action="openHome" data-testid="nav-home">Home</button>' +
    '<button type="button" class="nav-link" data-action="openSearch" data-testid="nav-search">Search</button>' +
    '<button type="button" class="nav-link" data-action="openMyList" data-testid="nav-mylist"><span>My List</span><span class="nav-pill" data-nav-count hidden>0</span></button>' +
    "</nav>" +
    '<button type="button" class="profile-chip" data-action="openMyList" aria-label="Profile — manage in My List">' +
    '<span class="profile-avatar" data-profile-avatar aria-hidden="true">G</span>' +
    '<span class="profile-chip-text"><span class="profile-chip-label">Profile</span><span class="profile-chip-name" data-testid="profile-name">Guest</span></span>' +
    "</button>" +
    "</div>" +
    "</header>" +
    '<div id="error-banner" class="error-banner" role="alert" hidden>' + icon("info") + '<span data-banner-text></span></div>' +
    '<main id="main-content" class="main" tabindex="-1">' +
    '<div id="view-home" class="view view-home"></div>' +
    '<section id="view-search" class="view view-search" aria-labelledby="search-title" hidden>' +
    '<div class="page-gutter search-head">' +
    '<p class="eyebrow">Find your next watch</p>' +
    '<h1 class="page-title" id="search-title">Search</h1>' +
    '<div class="search-box" role="search">' +
    icon("search", "search-icon") +
    '<input id="search-input" data-testid="search-input" type="search" placeholder="Search titles or genres…" aria-label="Search titles and genres" autocomplete="off" autocapitalize="off" spellcheck="false" enterkeyhint="search">' +
    '<button type="button" class="search-clear" data-search-clear aria-label="Clear search" title="Clear search" hidden>' + icon("close") + "</button>" +
    "</div>" +
    "</div>" +
    '<div id="search-results" class="search-results"></div>' +
    "</section>" +
    '<section id="view-mylist" class="view view-mylist" aria-labelledby="mylist-title" hidden>' +
    '<div class="page-gutter mylist-head">' +
    '<div class="mylist-heading">' +
    '<p class="eyebrow">Your library</p>' +
    '<h1 class="page-title" id="mylist-title">My List <span class="count-pill" data-mylist-count hidden>0</span></h1>' +
    '<p class="page-sub">Titles you save appear here and stay saved on this server.</p>' +
    "</div>" +
    '<form id="profile-form" class="profile-form" autocomplete="off" novalidate>' +
    '<label class="profile-label" for="profile-input">' + icon("user") + " Profile name</label>" +
    '<div class="profile-row">' +
    '<input id="profile-input" data-testid="profile-input" name="profile" type="text" maxlength="24" placeholder="Your name" aria-label="Profile name" autocomplete="off" spellcheck="false">' +
    '<button type="submit" class="btn btn-primary btn-small" data-testid="profile-save" data-profile-save>Save</button>' +
    "</div>" +
    '<p class="profile-hint" data-profile-hint role="status">Shown in the top bar.</p>' +
    "</form>" +
    "</div>" +
    '<div id="mylist-results" class="mylist-results"></div>' +
    "</section>" +
    "</main>" +
    '<footer class="site-footer">' +
    '<div class="footer-inner page-gutter">' +
    '<span class="footer-brand"><span class="footer-dot" aria-hidden="true"></span>STREAMWAVE</span>' +
    '<span class="footer-note">Original demo catalog · UI state lives in a junebug WebAssembly guest · No third-party assets beyond the optional sample video.</span>' +
    "</div>" +
    "</footer>" +
    '<div id="modal-root" class="modal-layer"></div>' +
    '<div id="player-root" class="player-layer" hidden>' +
    '<div class="player" role="dialog" aria-modal="true" aria-label="Video player" data-testid="player-overlay">' +
    '<div class="player-stage" data-player-stage>' +
    '<video class="player-video" data-player-video playsinline preload="auto" tabindex="-1" aria-hidden="true"></video>' +
    '<div class="player-fallback" data-player-fallback hidden>' +
    '<div class="player-fallback-art" data-fallback-art role="img" aria-label="Key art"></div>' +
    '<div class="player-fallback-scrim" aria-hidden="true"></div>' +
    '<div class="player-fallback-note">' +
    '<span class="player-fallback-badge">' + icon("film") + " Preview mode</span>" +
    '<p class="player-fallback-title" data-fallback-title></p>' +
    '<p class="player-fallback-text">The sample video stream isn\u2019t available right now, so Streamwave is showing generated key art. Play, pause, close and progress all still work.</p>' +
    "</div>" +
    "</div>" +
    '<div class="player-shade player-shade--top" aria-hidden="true"></div>' +
    '<div class="player-shade player-shade--bottom" aria-hidden="true"></div>' +
    '<div class="player-topbar">' +
    '<span class="now-playing">' + icon("spark") + " Now playing</span>" +
    '<button type="button" class="player-close" data-testid="player-stop" aria-label="Stop playback and close player">' + icon("close") + "<span>Close</span></button>" +
    "</div>" +
    '<div class="player-spinner" data-player-spinner hidden aria-hidden="true"></div>' +
    '<div class="player-center" data-player-center hidden>' +
    '<button type="button" class="player-bigplay" data-player-big-play aria-label="Resume playback">' + icon("play") + "</button>" +
    '<p class="player-center-note" data-player-note></p>' +
    "</div>" +
    '<div class="player-bottombar">' +
    '<div class="player-heading">' +
    '<p class="player-kicker" data-player-kicker>Streamwave</p>' +
    '<h2 class="player-title" data-player-title></h2>' +
    '<p class="player-sub" data-player-sub></p>' +
    "</div>" +
    '<div class="player-controls">' +
    '<button type="button" class="player-toggle" data-testid="player-pause" aria-label="Pause" title="Pause">' + icon("pause") + "</button>" +
    '<div class="player-timeline" aria-hidden="true">' +
    '<div class="player-track"><span class="player-fill" data-player-fill></span></div>' +
    '<div class="player-times"><span data-player-current>0:00</span><span data-player-total>--:--</span></div>' +
    "</div>" +
    "</div>" +
    "</div>" +
    "</div>" +
    "</div>" +
    "</div>" +
    "</div>"
  );
}

app.innerHTML = shellHtml();

const els = {
  topnav: app.querySelector("[data-topnav]"),
  brand: app.querySelector(".brand"),
  navButtons: {
    home: app.querySelector('[data-testid="nav-home"]'),
    search: app.querySelector('[data-testid="nav-search"]'),
    myList: app.querySelector('[data-testid="nav-mylist"]'),
  },
  navCount: app.querySelector("[data-nav-count]"),
  profileChip: app.querySelector(".profile-chip"),
  profileAvatar: app.querySelector("[data-profile-avatar]"),
  profileName: app.querySelector('[data-testid="profile-name"]'),
  banner: app.querySelector("#error-banner"),
  bannerText: app.querySelector("[data-banner-text]"),
  main: app.querySelector("#main-content"),
  homeView: app.querySelector("#view-home"),
  searchView: app.querySelector("#view-search"),
  searchInput: app.querySelector('[data-testid="search-input"]'),
  searchClear: app.querySelector("[data-search-clear]"),
  searchResults: app.querySelector("#search-results"),
  myListView: app.querySelector("#view-mylist"),
  myListCount: app.querySelector("[data-mylist-count]"),
  myListResults: app.querySelector("#mylist-results"),
  profileForm: app.querySelector("#profile-form"),
  profileInput: app.querySelector("#profile-input"),
  profileHint: app.querySelector("[data-profile-hint]"),
  modalRoot: app.querySelector("#modal-root"),
  footer: app.querySelector(".site-footer"),
  playerRoot: app.querySelector("#player-root"),
  playerDialog: app.querySelector(".player"),
  playerStage: app.querySelector("[data-player-stage]"),
  playerVideo: app.querySelector("[data-player-video]"),
  playerFallback: app.querySelector("[data-player-fallback]"),
  fallbackArt: app.querySelector("[data-fallback-art]"),
  fallbackTitle: app.querySelector("[data-fallback-title]"),
  playerCenter: app.querySelector("[data-player-center]"),
  playerNote: app.querySelector("[data-player-note]"),
  playerBigPlay: app.querySelector("[data-player-big-play]"),
  playerToggle: app.querySelector('[data-testid="player-pause"]'),
  playerStop: app.querySelector('[data-testid="player-stop"]'),
  playerTitle: app.querySelector("[data-player-title]"),
  playerKicker: app.querySelector("[data-player-kicker]"),
  playerSub: app.querySelector("[data-player-sub]"),
  playerFill: app.querySelector("[data-player-fill]"),
  playerCurrent: app.querySelector("[data-player-current]"),
  playerTotal: app.querySelector("[data-player-total]"),
  playerSpinner: app.querySelector("[data-player-spinner]"),
};

/* ------------------------------------------------------------------------- */
/* Mutable adapter bookkeeping                                                */
/* ------------------------------------------------------------------------- */

let session = null;
let latestState = normalizeState(null);
let bootError = "";
let actionError = "";
let uiError = "";
let localCatalogError = "";
let catalogFetching = false;
let catalogRequestId = 0;

let rendering = false;
let renderQueued = false;

let lastRoute = null;
let firstRoute = true;

let homeSig = "";
let searchSig = "";
let myListSig = "";

let modalBuiltId = null;
let modalBuiltVersion = -1;
let modalTrigger = null;
// The guest marks a title as selected whenever it starts playing. When playback
// is started without the detail overlay open (hero Play, card quick Play), the
// overlay stays out of the way until the viewer explicitly opens details.
let suppressDetailId = null;

let profileDirty = false;
let profileNotice = "";

/* ------------------------------------------------------------------------- */
/* HTML builders: cards, shelves, hero                                        */
/* ------------------------------------------------------------------------- */

function cardHtml(title, view, options) {
  const opts = options || {};
  const id = String(title.id);
  const sid = esc(id);
  const st = esc(title.title);
  const inList = view.myList.indexOf(id) !== -1;
  const progress = progressSeconds(view, id);
  const pct = progressPct(title, progress);
  const genres = title.genres || [];
  const metaLeft = [title.year != null && title.year !== "" ? String(title.year) : "", genres[0] || ""].filter(Boolean).join(" · ");

  let badges = "";
  if (opts.trending && opts.rank && opts.rank <= 10) {
    badges += '<span class="badge badge-rank"><span class="badge-rank-label">Trending</span><span class="badge-rank-num">#' + opts.rank + "</span></span>";
  }
  if (title.rating) badges += '<span class="badge badge-rating">' + esc(String(title.rating)) + "</span>";
  const progressBar = pct > 0 ? '<span class="card-progress" aria-hidden="true"><span style="width:' + pct + '%"></span></span>' : "";

  const quick = opts.manage
    ? ""
    : '<div class="card-quick">' +
      '<button type="button" class="quick-btn" data-action="play" data-id="' + sid + '" data-testid="card-play-' + sid + '" aria-label="Play ' + st + '" title="Play">' + icon("play") + "</button>" +
      '<button type="button" class="quick-btn' + (inList ? " is-added" : "") + '" data-action="toggleMyList" data-id="' + sid + '" data-testid="card-mylist-' + sid + '" aria-pressed="' + (inList ? "true" : "false") + '" aria-label="' + (inList ? "Remove " + st + " from My List" : "Add " + st + " to My List") + '" title="' + (inList ? "Remove from My List" : "Add to My List") + '">' + icon(inList ? "check" : "plus") + "</button>" +
      "</div>";

  const manageRow = opts.manage
    ? '<div class="card-manage-row">' +
      '<button type="button" class="btn btn-small btn-ghost" data-action="play" data-id="' + sid + '" data-testid="mylist-play-' + sid + '" aria-label="Play ' + st + '">' + icon("play") + " Play</button>" +
      '<button type="button" class="btn btn-small btn-ghost btn-remove" data-action="toggleMyList" data-id="' + sid + '" data-testid="mylist-remove-' + sid + '" aria-label="Remove ' + st + ' from My List">' + icon("trash") + " Remove</button>" +
      "</div>"
    : "";

  return (
    '<article class="card' + (opts.manage ? " card--manage" : "") + '" data-card-id="' + sid + '">' +
    '<button type="button" class="card-hit" data-action="openDetail" data-id="' + sid + '" data-testid="card-' + sid + '" aria-label="View details for ' + st + '"></button>' +
    '<div class="card-media">' +
    '<div class="card-poster" aria-hidden="true">' +
    '<img src="' + artURI(title, "poster") + '" alt="" decoding="async" draggable="false">' +
    badges + progressBar +
    "</div>" +
    quick +
    "</div>" +
    '<div class="card-caption">' +
    '<span class="card-title">' + st + "</span>" +
    '<span class="card-meta"><span class="card-meta-text">' + esc(metaLeft) + "</span>" +
    (inList ? '<span class="inlist-flag">' + icon("check") + " My List</span>" : "") +
    "</span>" +
    "</div>" +
    manageRow +
    "</article>"
  );
}

function miniCardHtml(title, view) {
  const id = String(title.id);
  const sid = esc(id);
  const st = esc(title.title);
  const meta = [title.year != null ? String(title.year) : "", title.rating || "", formatDuration(title.duration)].filter(Boolean).join(" · ");
  const inList = view.myList.indexOf(id) !== -1;
  return (
    '<article class="mini-card">' +
    '<button type="button" class="mini-hit" data-action="openDetail" data-id="' + sid + '" data-testid="more-' + sid + '" aria-label="More info about ' + st + '">' +
    '<span class="mini-poster" aria-hidden="true"><img src="' + artURI(title, "poster") + '" alt="" decoding="async"></span>' +
    '<span class="mini-text">' +
    '<span class="mini-title">' + st + "</span>" +
    '<span class="mini-meta">' + esc(meta || "Streamwave") + "</span>" +
    (inList ? '<span class="mini-flag">' + icon("check") + " In My List</span>" : "") +
    "</span>" +
    '<span class="mini-arrow" aria-hidden="true">' + icon("chevron") + "</span>" +
    "</button>" +
    "</article>"
  );
}

function groupShelves(catalog) {
  const order = [];
  const map = new Map();
  for (let i = 0; i < catalog.length; i++) {
    const t = catalog[i];
    const name = String(t.shelf || "More to Explore").trim() || "More to Explore";
    if (!map.has(name)) {
      map.set(name, []);
      order.push(name);
    }
    map.get(name).push(t);
  }
  return order.map(function (name) {
    return { name: name, titles: map.get(name) };
  });
}

function isTrendingName(name) {
  return /trending|top\s*10|popular/i.test(String(name || ""));
}

function heroHtml(title, view) {
  const uri = artURI(title, "backdrop");
  const genres = title.genres || [];
  const p = progressSeconds(view, title.id);
  const st = esc(title.title);
  const sid = esc(String(title.id));
  const metaBits = [
    '<span class="match">' + matchPct(title) + "% Match</span>",
    title.year != null && title.year !== "" ? "<span>" + esc(String(title.year)) + "</span>" : "",
    title.rating ? '<span class="pill pill-rating">' + esc(String(title.rating)) + "</span>" : "",
    title.duration ? "<span>" + esc(formatDuration(title.duration)) + "</span>" : "",
  ].filter(Boolean).join("");

  return (
    '<section class="hero" aria-labelledby="hero-title">' +
    '<div class="hero-art" role="img" aria-label="Key art for ' + st + '" style="background-image:url(\'' + uri + '\')"></div>' +
    '<div class="hero-grain" aria-hidden="true"></div>' +
    '<div class="hero-scrim" aria-hidden="true"></div>' +
    '<div class="hero-content page-gutter">' +
    '<p class="hero-kicker"><span class="kicker-mark" aria-hidden="true">' + icon("play") + '</span>Streamwave Original<span class="kicker-sep">·</span>Featured</p>' +
    '<h1 class="hero-title" id="hero-title">' + st + "</h1>" +
    '<div class="hero-meta">' + metaBits + '<span class="pill pill-soft">HD</span></div>' +
    '<div class="hero-genres">' + genres.map(function (g) { return '<span class="genre-chip">' + esc(g) + "</span>"; }).join("") + "</div>" +
    '<p class="hero-desc">' + esc(title.description) + "</p>" +
    '<div class="hero-actions">' +
    '<button type="button" class="btn btn-primary btn-large" data-action="play" data-id="' + sid + '" data-testid="hero-play" aria-label="Play ' + st + '">' + icon("play") + " Play</button>" +
    '<button type="button" class="btn btn-ghost btn-large" data-action="openDetail" data-id="' + sid + '" data-testid="hero-more" aria-label="More info about ' + st + '">' + icon("info") + " More Info</button>" +
    "</div>" +
    (p > 0 ? '<p class="hero-resume">' + icon("play") + "Resume from " + formatTime(p) + "</p>" : "") +
    "</div>" +
    "</section>"
  );
}

function skeletonCardsHtml(count) {
  let out = "";
  for (let i = 0; i < count; i++) {
    out += '<div class="sk-card"><div class="sk sk-poster"></div><div class="sk sk-caption"></div><div class="sk sk-caption sk-caption-2"></div></div>';
  }
  return out;
}

function skeletonGridHtml(count) {
  let cards = "";
  for (let i = 0; i < count; i++) {
    cards += '<div class="sk-card"><div class="sk sk-poster"></div><div class="sk sk-caption"></div><div class="sk sk-caption sk-caption-2"></div></div>';
  }
  return (
    '<div class="skeleton-grid" role="status" aria-live="polite">' +
    '<span class="sr-only">Loading titles…</span>' +
    '<div class="sk sk-heading"></div>' +
    '<div class="sk-grid">' + cards + "</div>" +
    "</div>"
  );
}

function homeSkeletonHtml() {
  return (
    '<div class="loading-home" role="status" aria-live="polite">' +
    '<span class="sr-only">Loading the Streamwave catalog…</span>' +
    '<div class="hero hero--skeleton" aria-hidden="true">' +
    '<div class="hero-content page-gutter">' +
    '<div class="sk sk-kicker"></div>' +
    '<div class="sk sk-title"></div>' +
    '<div class="sk sk-title sk-title-2"></div>' +
    '<div class="sk sk-meta"></div>' +
    '<div class="sk sk-line"></div>' +
    '<div class="sk sk-line sk-line-2"></div>' +
    '<div class="sk-row"><div class="sk sk-btn"></div><div class="sk sk-btn sk-btn-2"></div></div>' +
    "</div>" +
    "</div>" +
    '<div class="shelves shelves--skeleton" aria-hidden="true">' +
    [0, 1].map(function () {
      return (
        '<section class="shelf">' +
        '<div class="shelf-head page-gutter"><div class="sk sk-shelf-title"></div></div>' +
        '<div class="shelf-track">' + skeletonCardsHtml(7) + "</div>" +
        "</section>"
      );
    }).join("") +
    "</div>" +
    "</div>"
  );
}

function catalogEmptyHtml(view) {
  const hasError = Boolean(view.error || bootError || localCatalogError || actionError || uiError);
  return (
    '<div class="page-gutter">' +
    '<div class="empty-state empty-state--page">' +
    '<div class="empty-icon">' + icon(hasError ? "info" : "film") + "</div>" +
    '<h1 class="empty-title">' + (hasError ? "We couldn\u2019t load the catalog" : "Nothing to watch yet") + "</h1>" +
    '<p class="empty-copy">' +
    (hasError
      ? "Streamwave couldn\u2019t reach the catalog service. Check that the demo server is running, then try again."
      : "The catalog is empty right now. Try loading it again.") +
    "</p>" +
    '<button type="button" class="btn btn-primary" data-action="retryCatalog">' + icon("spark") + " Try again</button>" +
    "</div>" +
    "</div>"
  );
}

function resultsHeadHtml(titleHtml, countText) {
  return (
    '<div class="results-head">' +
    '<h2 class="results-title">' + titleHtml + "</h2>" +
    '<span class="results-count" role="status" aria-live="polite">' + esc(countText) + "</span>" +
    "</div>"
  );
}

function catalogIsBusy(view) {
  return (view.loading && !localCatalogError && !bootError) || catalogFetching;
}

function homeInnerHtml(view) {
  const catalog = view.catalog;
  if (!catalog.length) {
    if (catalogIsBusy(view)) return homeSkeletonHtml();
    return catalogEmptyHtml(view);
  }
  const hero = catalog.find(function (t) { return t.hero === true; }) || catalog[0];
  const shelves = groupShelves(catalog);
  const continueTitles = catalog.filter(function (t) { return progressSeconds(view, t.id) > 0; });

  let seq = 0;
  const sections = [];
  function addShelf(name, titles, opts) {
    const headingId = "shelf-title-" + seq++;
    const cards = titles.map(function (t, idx) {
      return cardHtml(t, view, { trending: Boolean(opts.trending), rank: idx + 1 });
    }).join("");
    sections.push(
      '<section class="shelf" data-shelf="' + esc(name) + '" aria-labelledby="' + headingId + '">' +
      '<div class="shelf-head page-gutter">' +
      '<h2 class="shelf-title" id="' + headingId + '">' + esc(name) + "</h2>" +
      (opts.trending ? '<span class="shelf-tag">' + icon("spark") + " Top 10</span>" : "") +
      "</div>" +
      '<div class="shelf-track" tabindex="0" role="group" aria-label="' + esc(name) + ' titles — scroll horizontally">' + cards + "</div>" +
      "</section>"
    );
  }

  if (continueTitles.length) addShelf("Continue Watching", continueTitles, {});
  for (let i = 0; i < shelves.length; i++) {
    addShelf(shelves[i].name, shelves[i].titles, { trending: isTrendingName(shelves[i].name) });
  }
  return heroHtml(hero, view) + '<div class="shelves">' + sections.join("") + "</div>";
}

function homeSigFor(view) {
  const active = playbackActive(view);
  return [
    catalogVersion,
    view.myList.join(","),
    active ? "active" : progressSig(view),
    view.loading ? 1 : 0,
    catalogFetching ? 1 : 0,
    view.error || "",
    localCatalogError ? 1 : 0,
  ].join("|");
}

/* ------------------------------------------------------------------------- */
/* HTML builders: search and My List                                          */
/* ------------------------------------------------------------------------- */

function topGenres(catalog, limit) {
  const counts = new Map();
  for (let i = 0; i < catalog.length; i++) {
    const genres = catalog[i].genres || [];
    for (let g = 0; g < genres.length; g++) {
      const name = String(genres[g] || "").trim();
      if (!name) continue;
      counts.set(name, (counts.get(name) || 0) + 1);
    }
  }
  const list = Array.from(counts.keys()).map(function (name, index) {
    return { name: name, count: counts.get(name), index: index };
  });
  list.sort(function (a, b) { return b.count - a.count || a.index - b.index; });
  return list.slice(0, limit || 6).map(function (x) { return x.name; });
}

function genreChipsHtml(genres) {
  return genres.map(function (g) {
    return '<button type="button" class="chip-btn" data-action="setQuery" data-query="' + esc(g) + '">' + esc(g) + "</button>";
  }).join("");
}

function titleMatches(title, needle) {
  const name = String(title.title || "").toLowerCase();
  if (name.indexOf(needle) !== -1) return true;
  const genres = title.genres || [];
  for (let i = 0; i < genres.length; i++) {
    if (String(genres[i] || "").toLowerCase().indexOf(needle) !== -1) return true;
  }
  return false;
}

function searchInnerHtml(view) {
  const catalog = view.catalog;
  const rawQuery = view.query || "";
  const q = rawQuery.trim();
  if (!catalog.length) {
    if (catalogIsBusy(view)) return '<div class="page-gutter">' + skeletonGridHtml(8) + "</div>";
    return catalogEmptyHtml(view);
  }
  if (!q) {
    const genres = topGenres(catalog, 7);
    return (
      '<div class="page-gutter search-body">' +
      '<div class="genre-suggest">' +
      '<span class="genre-suggest-label">Browse by genre</span>' +
      '<div class="chip-row">' + genreChipsHtml(genres) + "</div>" +
      "</div>" +
      resultsHeadHtml("Top Searches", catalog.length + " titles to explore") +
      '<div class="card-grid">' + catalog.map(function (t) { return cardHtml(t, view); }).join("") + "</div>" +
      "</div>"
    );
  }
  const needle = q.toLowerCase();
  const matches = catalog.filter(function (t) { return titleMatches(t, needle); });
  if (!matches.length) {
    const genres = topGenres(catalog, 6);
    return (
      '<div class="page-gutter search-body">' +
      '<div class="empty-state empty-state--panel">' +
      '<div class="empty-icon">' + icon("search") + "</div>" +
      '<h2 class="empty-title">No matches for \u201c' + esc(q) + '\u201d</h2>' +
      '<p class="empty-copy">Try another title or genre. Search looks at both title names and genres.</p>' +
      '<div class="genre-suggest genre-suggest--center">' +
      '<span class="genre-suggest-label">Try a genre</span>' +
      '<div class="chip-row">' + genreChipsHtml(genres) + "</div>" +
      "</div>" +
      "</div>" +
      "</div>"
    );
  }
  return (
    '<div class="page-gutter search-body">' +
    resultsHeadHtml("Results for \u201c" + esc(q) + "\u201d", matches.length + (matches.length === 1 ? " title" : " titles")) +
    '<div class="card-grid">' + matches.map(function (t) { return cardHtml(t, view); }).join("") + "</div>" +
    "</div>"
  );
}

function searchSigFor(view) {
  const active = playbackActive(view);
  return [
    catalogVersion,
    view.query || "",
    view.myList.join(","),
    active ? "active" : progressSig(view),
    view.loading ? 1 : 0,
    catalogFetching ? 1 : 0,
    localCatalogError ? 1 : 0,
  ].join("|");
}

function myListTitles(view) {
  const byId = indexTitles(view.catalog);
  const seen = new Set();
  const titles = [];
  for (let i = 0; i < view.myList.length; i++) {
    const id = String(view.myList[i]);
    if (seen.has(id)) continue;
    seen.add(id);
    const t = byId.get(id);
    if (t) titles.push(t);
  }
  return titles;
}

function myListInnerHtml(view) {
  const catalog = view.catalog;
  const titles = myListTitles(view);
  const waitingForList = !view.myListLoaded && view.myList.length === 0;
  const waitingForCatalog = catalog.length === 0 && catalogIsBusy(view);
  if (waitingForList || waitingForCatalog) {
    return '<div class="page-gutter mylist-body">' + skeletonGridHtml(4) + "</div>";
  }
  if (!titles.length) {
    if (!catalog.length) return catalogEmptyHtml(view);
    return (
      '<div class="page-gutter mylist-body">' +
      '<div class="empty-state empty-state--panel">' +
      '<div class="empty-icon">' + icon("bookmark") + "</div>" +
      '<h2 class="empty-title">Your list is empty</h2>' +
      '<p class="empty-copy">Save titles you want to watch later. They\u2019ll show up here and stay saved across visits.</p>' +
      '<button type="button" class="btn btn-primary" data-action="openHome" data-testid="mylist-browse">' + icon("home") + " Browse Home</button>" +
      "</div>" +
      "</div>"
    );
  }
  return (
    '<div class="page-gutter mylist-body">' +
    resultsHeadHtml("Saved titles", titles.length + (titles.length === 1 ? " title" : " titles")) +
    '<div class="card-grid card-grid--manage">' + titles.map(function (t) { return cardHtml(t, view, { manage: true }); }).join("") + "</div>" +
    "</div>"
  );
}

function myListSigFor(view) {
  const active = playbackActive(view);
  return [
    catalogVersion,
    view.myList.join(","),
    active ? "active" : progressSig(view),
    view.loading ? 1 : 0,
    view.myListLoaded ? 1 : 0,
    catalogFetching ? 1 : 0,
    localCatalogError ? 1 : 0,
  ].join("|");
}

/* ------------------------------------------------------------------------- */
/* HTML builders: detail modal                                                */
/* ------------------------------------------------------------------------- */

function moreLikeTitles(title, catalog) {
  const wanted = new Set((title.genres || []).map(function (g) { return String(g).toLowerCase(); }));
  const related = [];
  const rest = [];
  for (let i = 0; i < catalog.length; i++) {
    const t = catalog[i];
    if (!t || String(t.id) === String(title.id)) continue;
    const shared = (t.genres || []).filter(function (g) { return wanted.has(String(g).toLowerCase()); }).length;
    const sameShelf = String(t.shelf) === String(title.shelf) ? 1 : 0;
    if (sameShelf || shared > 0) related.push({ t: t, i: i, sameShelf: sameShelf, shared: shared });
    else rest.push(t);
  }
  related.sort(function (a, b) {
    return b.sameShelf - a.sameShelf || b.shared - a.shared || a.i - b.i;
  });
  const out = related.slice(0, 6).map(function (x) { return x.t; });
  if (out.length < 6) {
    for (let i = 0; i < rest.length && out.length < 6; i++) out.push(rest[i]);
  }
  return out;
}

function modalToggleInner(inList) {
  return icon(inList ? "check" : "plus") + " " + (inList ? "In My List" : "Add to My List");
}

function modalHtml(title, view) {
  const id = String(title.id);
  const sid = esc(id);
  const st = esc(title.title);
  const genres = title.genres || [];
  const inList = view.myList.indexOf(id) !== -1;
  const p = progressSeconds(view, id);
  const pct = progressPct(title, p);
  const more = moreLikeTitles(title, view.catalog);

  return (
    '<div class="modal-backdrop" data-modal-backdrop>' +
    '<div class="modal" role="dialog" aria-modal="true" aria-labelledby="detail-title" aria-describedby="detail-desc" data-testid="detail-modal">' +
    '<button type="button" class="modal-close" data-action="closeDetail" data-testid="detail-close" aria-label="Close details" title="Close">' + icon("close") + "</button>" +
    '<div class="modal-hero" role="img" aria-label="Backdrop artwork for ' + st + '" style="background-image:url(\'' + artURI(title, "backdrop") + '\')">' +
    '<div class="modal-hero-scrim" aria-hidden="true"></div>' +
    '<div class="modal-hero-copy">' +
    '<p class="eyebrow eyebrow--light"><span class="kicker-mark" aria-hidden="true">' + icon("play") + "</span>Streamwave Original</p>" +
    '<h2 class="modal-title" id="detail-title">' + st + "</h2>" +
    '<div class="modal-actions">' +
    '<button type="button" class="btn btn-primary" data-action="play" data-id="' + sid + '" data-testid="detail-play" aria-label="Play ' + st + '">' + icon("play") + " Play</button>" +
    '<button type="button" class="btn btn-ghost' + (inList ? " is-active" : "") + '" data-action="toggleMyList" data-id="' + sid + '" data-testid="my-list-toggle" aria-pressed="' + (inList ? "true" : "false") + '">' + modalToggleInner(inList) + "</button>" +
    "</div>" +
    "</div>" +
    "</div>" +
    '<div class="modal-body">' +
    '<div class="modal-overview">' +
    '<div class="modal-poster" aria-hidden="true"><img src="' + artURI(title, "poster") + '" alt="" decoding="async"></div>' +
    '<div class="modal-info">' +
    '<div class="meta-row">' +
    '<span class="match">' + matchPct(title) + "% Match</span>" +
    (title.year != null && title.year !== "" ? "<span>" + esc(String(title.year)) + "</span>" : "") +
    (title.rating ? '<span class="pill pill-rating">' + esc(String(title.rating)) + "</span>" : "") +
    (title.duration ? "<span>" + esc(formatDuration(title.duration)) + "</span>" : "") +
    "</div>" +
    '<div class="genre-row">' + genres.map(function (g) { return '<span class="genre-chip">' + esc(g) + "</span>"; }).join("") + "</div>" +
    '<p class="modal-desc" id="detail-desc">' + esc(title.description) + "</p>" +
    '<div class="modal-progress" data-modal-progress' + (p > 0 ? "" : " hidden") + ">" +
    '<div class="modal-progress-track"><span data-modal-progress-fill style="width:' + pct + '%"></span></div>' +
    '<span class="modal-progress-text" data-modal-progress-text>' + (p > 0 ? "Watched " + formatTime(p) + " · " + pct + "%" : "") + "</span>" +
    "</div>" +
    "</div>" +
    "</div>" +
    (more.length
      ? '<section class="more-like" aria-labelledby="more-like-title">' +
        '<h3 class="more-like-title" id="more-like-title">More Like This</h3>' +
        '<div class="more-grid">' + more.map(function (t) { return miniCardHtml(t, view); }).join("") + "</div>" +
        "</section>"
      : "") +
    "</div>" +
    "</div>" +
    "</div>"
  );
}

function syncModalDynamic(view, id) {
  const btn = els.modalRoot.querySelector('[data-testid="my-list-toggle"]');
  if (btn) {
    const inList = view.myList.indexOf(String(id)) !== -1;
    const want = inList ? "true" : "false";
    if (btn.getAttribute("aria-pressed") !== want) {
      btn.setAttribute("aria-pressed", want);
      btn.classList.toggle("is-active", inList);
      btn.innerHTML = modalToggleInner(inList);
    }
  }
  const wrap = els.modalRoot.querySelector("[data-modal-progress]");
  if (wrap) {
    const title = findTitle(view.catalog, id) || { duration: "" };
    const p = progressSeconds(view, id);
    const pct = progressPct(title, p);
    const fill = wrap.querySelector("[data-modal-progress-fill]");
    const text = wrap.querySelector("[data-modal-progress-text]");
    if (fill) fill.style.width = pct + "%";
    if (text) text.textContent = p > 0 ? "Watched " + formatTime(p) + " · " + pct + "%" : "";
    wrap.hidden = !(p > 0);
  }
  // Mini cards carry their own My List flag; keep it in step with the guest.
  const minis = els.modalRoot.querySelectorAll(".mini-hit");
  for (let i = 0; i < minis.length; i++) {
    const miniId = minis[i].getAttribute("data-id") || "";
    const textWrap = minis[i].querySelector(".mini-text");
    if (!textWrap) continue;
    const has = view.myList.indexOf(miniId) !== -1;
    const flag = textWrap.querySelector(".mini-flag");
    if (has && !flag) {
      const span = document.createElement("span");
      span.className = "mini-flag";
      span.innerHTML = icon("check") + " In My List";
      textWrap.appendChild(span);
    } else if (!has && flag) {
      flag.remove();
    }
  }
}

/* ------------------------------------------------------------------------- */
/* Region renderers                                                           */
/* ------------------------------------------------------------------------- */

function updateBanner(view) {
  const msg = (view && view.error) || localCatalogError || bootError || actionError || uiError || "";
  if (msg) {
    if (els.bannerText.textContent !== msg) els.bannerText.textContent = msg;
    els.banner.hidden = false;
  } else {
    els.banner.hidden = true;
    if (els.bannerText.textContent !== "") els.bannerText.textContent = "";
  }
}

function renderChrome(view) {
  const name = (view.profile || "").trim() || "Guest";
  if (els.profileName.textContent !== name) els.profileName.textContent = name;
  const initial = name.charAt(0).toUpperCase() || "G";
  if (els.profileAvatar.textContent !== initial) els.profileAvatar.textContent = initial;
  const chipLabel = "Profile " + name + " — manage in My List";
  if (els.profileChip.getAttribute("aria-label") !== chipLabel) els.profileChip.setAttribute("aria-label", chipLabel);

  const route = view.route === "search" || view.route === "myList" ? view.route : "home";
  const buttons = { home: els.navButtons.home, search: els.navButtons.search, myList: els.navButtons.myList };
  Object.keys(buttons).forEach(function (key) {
    const btn = buttons[key];
    if (!btn) return;
    const active = key === route;
    btn.classList.toggle("is-active", active);
    if (active) btn.setAttribute("aria-current", "page");
    else btn.removeAttribute("aria-current");
  });

  const count = view.myList.length;
  const countText = String(count);
  if (els.navCount.textContent !== countText) els.navCount.textContent = countText;
  els.navCount.hidden = count === 0;

  updateBanner(view);
}

function renderHome(view, force) {
  const sig = homeSigFor(view);
  if (!force && sig === homeSig) return;
  const scrolls = {};
  const oldShelves = els.homeView.querySelectorAll("[data-shelf]");
  for (let i = 0; i < oldShelves.length; i++) {
    const key = oldShelves[i].getAttribute("data-shelf");
    const track = oldShelves[i].querySelector(".shelf-track");
    if (track) scrolls[key] = track.scrollLeft;
  }
  els.homeView.innerHTML = homeInnerHtml(view);
  const newShelves = els.homeView.querySelectorAll("[data-shelf]");
  for (let i = 0; i < newShelves.length; i++) {
    const key = newShelves[i].getAttribute("data-shelf");
    const track = newShelves[i].querySelector(".shelf-track");
    if (track && scrolls[key]) track.scrollLeft = scrolls[key];
  }
  homeSig = sig;
}

function updateSearchClear() {
  els.searchClear.hidden = els.searchInput.value.length === 0;
}

function renderSearch(view, force) {
  const wanted = view.query || "";
  if (els.searchInput.value !== wanted) {
    els.searchInput.value = wanted;
    if (document.activeElement === els.searchInput) {
      const end = wanted.length;
      try { els.searchInput.setSelectionRange(end, end); } catch (_) {}
    }
  }
  updateSearchClear();
  const sig = searchSigFor(view);
  if (!force && sig === searchSig) return;
  els.searchResults.innerHTML = searchInnerHtml(view);
  searchSig = sig;
}

function renderMyList(view, force) {
  const wantedName = view.profile || "";
  if (!profileDirty && els.profileInput.value !== wantedName) {
    els.profileInput.value = wantedName;
  }
  const hint = view.saveProfile ? "Saving…" : profileNotice || "Shown in the top bar.";
  if (els.profileHint.textContent !== hint) els.profileHint.textContent = hint;

  const titles = myListTitles(view);
  const countText = String(titles.length);
  if (els.myListCount.textContent !== countText) els.myListCount.textContent = countText;
  els.myListCount.hidden = titles.length === 0;

  const sig = myListSigFor(view);
  if (!force && sig === myListSig) return;
  els.myListResults.innerHTML = myListInnerHtml(view);
  myListSig = sig;
}

function renderRoute(view, force) {
  const route = view.route === "search" || view.route === "myList" ? view.route : "home";
  const routeChanged = lastRoute !== route;
  els.homeView.hidden = route !== "home";
  els.searchView.hidden = route !== "search";
  els.myListView.hidden = route !== "myList";

  if (routeChanged) {
    if (route === "search") {
      els.searchInput.value = view.query || "";
      updateSearchClear();
    }
    if (route === "myList") {
      profileDirty = false;
      profileNotice = "";
      els.profileInput.value = view.profile || "";
    }
    if (!firstRoute) {
      try { window.scrollTo(0, 0); } catch (_) {}
    }
    lastRoute = route;
    firstRoute = false;
  }

  if (route === "home") {
    renderHome(view, force);
  } else if (route === "search") {
    renderSearch(view, force);
    if (routeChanged && selectedIdOf(view) === null && playbackOf(view).status === "idle") focusSearch();
  } else {
    renderMyList(view, force);
  }
}

function closeModalDom() {
  els.modalRoot.innerHTML = "";
  modalBuiltId = null;
  modalBuiltVersion = -1;
  releaseInertForFocus();
  const trigger = modalTrigger;
  modalTrigger = null;
  if (trigger && trigger.isConnected) {
    try { trigger.focus({ preventScroll: true }); } catch (_) {}
  } else if (latestState && latestState.route === "search") {
    focusSearch();
  }
}

function renderModal(view, force) {
  const id = selectedIdOf(view);
  const title = id ? findTitle(view.catalog, id) : null;
  if (suppressDetailId !== null && suppressDetailId !== id) suppressDetailId = null;
  if (!id || !title || (suppressDetailId !== null && suppressDetailId === id)) {
    if (modalBuiltId !== null) closeModalDom();
    return;
  }
  const catalogChanged = modalBuiltVersion !== catalogVersion;
  if (force || modalBuiltId !== id || catalogChanged) {
    const hadModal = modalBuiltId !== null && els.modalRoot.firstElementChild !== null;
    if (!hadModal) {
      const ae = document.activeElement;
      modalTrigger = ae && ae !== document.body && !els.modalRoot.contains(ae) ? ae : null;
    }
    els.modalRoot.innerHTML = modalHtml(title, view);
    modalBuiltId = id;
    modalBuiltVersion = catalogVersion;
    const closeBtn = els.modalRoot.querySelector('[data-testid="detail-close"]');
    const focusOutside = !els.modalRoot.contains(document.activeElement);
    if (closeBtn && (!hadModal || focusOutside)) {
      try { closeBtn.focus({ preventScroll: true }); } catch (_) { closeBtn.focus(); }
    }
  } else {
    syncModalDynamic(view, id);
  }
}

let scrollLocked = false;

function setInert(node, inert) {
  if (!node) return;
  if (inert) {
    if (!node.inert) node.inert = true;
    node.setAttribute("inert", "");
  } else if (node.inert || node.hasAttribute("inert")) {
    node.inert = false;
    node.removeAttribute("inert");
  }
}

function releaseInertForFocus() {
  setInert(els.topnav, false);
  setInert(els.main, false);
  setInert(els.footer, false);
  setInert(els.modalRoot, false);
}

function updateScrollLock() {
  const modalOpen = Boolean(els.modalRoot.firstElementChild);
  const playerOpen = !els.playerRoot.hidden;
  const lock = modalOpen || playerOpen;
  if (lock !== scrollLocked) {
    scrollLocked = lock;
    document.documentElement.classList.toggle("is-locked", lock);
    document.body.classList.toggle("is-locked", lock);
  }
  // Keep keyboard focus inside the topmost layer while an overlay is open.
  setInert(els.topnav, lock);
  setInert(els.main, lock);
  setInert(els.footer, lock);
  setInert(els.modalRoot, playerOpen);
}

function renderAll(view, force) {
  syncCatalogVersion(view.catalog);
  renderChrome(view);
  renderRoute(view, force);
  renderPlayer(view);
  renderModal(view, force);
  updateScrollLock();
}

function renderSafely(force) {
  if (rendering) {
    renderQueued = true;
    return;
  }
  rendering = true;
  try {
    renderAll(latestState, Boolean(force));
  } catch (err) {
    uiError = "Interface error: " + messageOf(err);
    try { updateBanner(latestState); } catch (_) {}
  } finally {
    rendering = false;
  }
  if (renderQueued) {
    renderQueued = false;
    renderSafely(false);
  }
}

/* ------------------------------------------------------------------------- */
/* Actions                                                                    */
/* ------------------------------------------------------------------------- */

function act(name, fields) {
  if (!session) return false;
  try {
    if (fields === undefined) session.sendAction(name);
    else session.sendAction(name, fields);
    if (actionError) {
      actionError = "";
      updateBanner(latestState);
    }
    return true;
  } catch (err) {
    actionError = "That action didn\u2019t go through (" + messageOf(err) + ").";
    try { updateBanner(latestState); } catch (_) {}
    return false;
  }
}

function scrollPageTop() {
  try { window.scrollTo(0, 0); } catch (_) {}
}

function focusSearch() {
  if (els.searchView.hidden) return;
  try { els.searchInput.focus({ preventScroll: true }); } catch (_) { try { els.searchInput.focus(); } catch (__) {} }
}

function setSearchQuery(query) {
  els.searchInput.value = query;
  updateSearchClear();
  act("search", { query: query });
  focusSearch();
}

/* ------------------------------------------------------------------------- */
/* Player                                                                     */
/* ------------------------------------------------------------------------- */

let playerTitleId = null;
let playerStatus = "idle";
let videoFailed = false;
let videoBlocked = false;
let pendingSeek = 0;
let simSeconds = 0;
let simClipBase = 0;
let clockMark = 0;
let lastSentTick = -1;
let lastTickStamp = 0;
let playerReturnFocus = null;
let loadDeadline = 0;
let videoEverPlayed = false;

function nowMs() {
  return typeof performance !== "undefined" && typeof performance.now === "function" ? performance.now() : Date.now();
}

function placeholderTitle(id) {
  const name = String(id || "Feature").replace(/[-_]+/g, " ").replace(/\b\w/g, function (c) { return c.toUpperCase(); });
  return { id: String(id), title: name, year: "", rating: "", duration: "", genres: [], description: "", shelf: "", hero: false };
}

function currentPlayerTitle() {
  if (!playerTitleId) return null;
  return findTitle(latestState.catalog, playerTitleId) || placeholderTitle(playerTitleId);
}

function videoIsRunning() {
  const v = els.playerVideo;
  return !videoFailed && !videoBlocked && !!v && v.readyState >= 2 && !v.paused && !v.ended;
}

function playerPosition() {
  if (playerTitleId && videoIsRunning()) {
    const ct = Number(els.playerVideo.currentTime);
    return Number.isFinite(ct) && ct > 0 ? ct : 0;
  }
  return simSeconds;
}

function updatePlayerTimeline() {
  if (!playerTitleId) return;
  const title = currentPlayerTitle();
  let current = playerPosition();
  let total = 0;
  if (!videoFailed) {
    const dur = Number(els.playerVideo.duration);
    total = Number.isFinite(dur) && dur > 0 ? dur : 0;
  } else {
    current = Math.max(0, simSeconds - simClipBase);
    total = SIM_CLIP_SECONDS;
  }
  const pct = total > 0 ? clamp((current / total) * 100, 0, 100) : 0;
  els.playerFill.style.width = pct.toFixed(2) + "%";
  els.playerCurrent.textContent = formatTime(current);
  els.playerTotal.textContent = total > 0 ? formatTime(total) : "--:--";
}

function syncPlayerChrome() {
  if (!playerTitleId) return;
  const v = els.playerVideo;
  const playing = playerStatus === "playing";
  const stalledPaused = playing && !videoFailed && !videoBlocked && v.readyState >= 2 && v.paused && !v.ended;
  const showCenter = playerStatus === "paused" || (playing && !videoFailed && (videoBlocked || stalledPaused));
  els.playerCenter.hidden = !showCenter;
  if (showCenter) {
    const label = playerStatus === "paused" ? "Resume playback" : "Start playback";
    if (els.playerBigPlay.getAttribute("aria-label") !== label) els.playerBigPlay.setAttribute("aria-label", label);
    const note = playerStatus === "paused"
      ? "Paused"
      : videoBlocked
        ? "Autoplay was blocked — press play to start"
        : "Press play to continue";
    if (els.playerNote.textContent !== note) els.playerNote.textContent = note;
  }
  const mode = playing ? "pause" : "play";
  if (els.playerToggle.getAttribute("data-mode") !== mode) {
    els.playerToggle.setAttribute("data-mode", mode);
    els.playerToggle.setAttribute("aria-label", playing ? "Pause" : "Play");
    els.playerToggle.setAttribute("title", playing ? "Pause" : "Resume");
    els.playerToggle.innerHTML = icon(playing ? "pause" : "play");
  }
}

function stepPlayerClock() {
  const t = nowMs();
  const dt = clamp((t - clockMark) / 1000, 0, 2.5);
  clockMark = t;
  if (!playerTitleId || playerStatus !== "playing") return;
  // A stream that never starts (offline, blocked network, slow CDN) falls back
  // to the generated preview stage so playback controls stay responsive.
  if (!videoFailed && !videoBlocked && !videoEverPlayed && els.playerVideo.readyState < 2 && t > loadDeadline) {
    enterFallback();
  }
  if (videoIsRunning()) {
    const ct = Number(els.playerVideo.currentTime);
    if (Number.isFinite(ct)) simSeconds = ct;
    return;
  }
  if (videoBlocked) return;
  simSeconds += dt;
  if (videoFailed) {
    const total = parseDurationSeconds((currentPlayerTitle() || {}).duration);
    if (total > 0 && simSeconds >= total) {
      simSeconds = total;
      act("pause");
      return;
    }
    if (simSeconds - simClipBase >= SIM_CLIP_SECONDS) {
      act("pause");
    }
  }
}

function flushTick() {
  if (!playerTitleId || playerStatus !== "playing" || videoBlocked) return;
  const seconds = Math.max(0, Math.round(playerPosition()));
  if (seconds === lastSentTick) return;
  lastSentTick = seconds;
  act("tick", { id: playerTitleId, seconds: seconds });
}

function playerLoop() {
  stepPlayerClock();
  if (!playerTitleId) return;
  if (playerStatus === "playing") {
    const t = nowMs();
    if (t - lastTickStamp >= 900) {
      lastTickStamp = t;
      const seconds = Math.max(0, Math.round(playerPosition()));
      if (!videoBlocked && seconds !== lastSentTick) {
        lastSentTick = seconds;
        act("tick", { id: playerTitleId, seconds: seconds });
      }
    }
  }
  if (playerStatus !== "idle") updatePlayerTimeline();
}

function setupPlayerTitle(title, view) {
  playerTitleId = String(title.id);
  playerStatus = "idle";
  videoFailed = false;
  videoBlocked = false;
  pendingSeek = progressSeconds(view, playerTitleId);
  simSeconds = pendingSeek;
  simClipBase = pendingSeek;
  clockMark = nowMs();
  lastSentTick = -1;
  lastTickStamp = nowMs();
  loadDeadline = clockMark + 2000;
  videoEverPlayed = false;

  els.playerRoot.hidden = false;
  els.playerStage.classList.remove("is-fallback");
  els.playerFallback.hidden = true;
  els.playerVideo.hidden = false;
  els.playerSpinner.hidden = true;

  const genres = title.genres || [];
  els.playerKicker.textContent = "Streamwave · " + (genres[0] || "Featured");
  els.playerTitle.textContent = title.title || "Untitled";
  els.playerSub.textContent = [title.year != null && title.year !== "" ? String(title.year) : "", title.rating || "", title.duration ? formatDuration(title.duration) : ""].filter(Boolean).join(" · ");
  els.playerDialog.setAttribute("aria-label", "Video player: " + (title.title || "Untitled"));
  els.fallbackTitle.textContent = title.title || "Untitled";
  els.fallbackArt.style.backgroundImage = "url('" + artURI(title, "backdrop") + "')";
  els.fallbackArt.setAttribute("aria-label", "Key art for " + (title.title || "Untitled"));
  els.playerFill.style.width = "0%";
  els.playerCurrent.textContent = formatTime(pendingSeek);
  els.playerTotal.textContent = "--:--";

  const v = els.playerVideo;
  try { v.pause(); } catch (_) {}
  v.removeAttribute("src");
  v.poster = artURI(title, "backdrop");
  v.src = SAMPLE_VIDEO_URL;
  try { v.load(); } catch (_) {}
  syncPlayerChrome();
}

function enterFallback() {
  if (videoFailed || !playerTitleId) return;
  const ct = Number(els.playerVideo.currentTime);
  if (Number.isFinite(ct) && ct > simSeconds) simSeconds = ct;
  videoFailed = true;
  videoBlocked = false;
  try { els.playerVideo.pause(); } catch (_) {}
  els.playerStage.classList.add("is-fallback");
  els.playerFallback.hidden = false;
  els.playerVideo.hidden = true;
  els.playerSpinner.hidden = true;
  clockMark = nowMs();
  syncPlayerChrome();
  updatePlayerTimeline();
}

function startVideoPlayback() {
  const v = els.playerVideo;
  if (!v || !playerTitleId) return;
  if (videoFailed) {
    videoBlocked = false;
    syncPlayerChrome();
    return;
  }
  if (videoBlocked) {
    syncPlayerChrome();
    return;
  }
  const dur = Number(v.duration);
  if (v.ended || (Number.isFinite(dur) && dur > 0 && Number(v.currentTime) >= dur - 0.05)) {
    try { v.currentTime = 0; } catch (_) {}
    simSeconds = 0;
    simClipBase = 0;
  }
  let promise = null;
  try {
    promise = v.play();
  } catch (_) {
    enterFallback();
    return;
  }
  if (promise && typeof promise.then === "function") {
    promise.then(function () {
      if (!playerTitleId) return;
      videoBlocked = false;
      els.playerSpinner.hidden = true;
      syncPlayerChrome();
    }, function (err) {
      if (!playerTitleId) return;
      const name = err && err.name ? String(err.name) : "";
      if (name === "AbortError") return;
      if (name === "NotAllowedError") {
        videoBlocked = true;
        els.playerSpinner.hidden = true;
        syncPlayerChrome();
        return;
      }
      enterFallback();
    });
  }
  syncPlayerChrome();
}

function holdVideoPaused() {
  videoBlocked = false;
  try { els.playerVideo.pause(); } catch (_) {}
  els.playerSpinner.hidden = true;
  syncPlayerChrome();
}

function resumePlayback() {
  if (videoFailed) {
    const total = parseDurationSeconds((currentPlayerTitle() || {}).duration);
    if (total > 0 && simSeconds >= total) {
      simSeconds = 0;
      simClipBase = 0;
    } else if (simSeconds - simClipBase >= SIM_CLIP_SECONDS - 0.05) {
      simClipBase = simSeconds;
    }
  }
  videoBlocked = false;
  clockMark = nowMs();
  lastTickStamp = nowMs();
  act("resume");
}

function pausePlayback() {
  if (!playerTitleId || playerStatus !== "playing") return;
  flushTick();
  act("pause");
}

function stopPlayback() {
  if (!playerTitleId) return;
  if (playerStatus === "playing") flushTick();
  act("stop");
}

function focusPlayerControl() {
  const ae = document.activeElement;
  if (!ae || ae === document.body || !ae.isConnected || (els.playerCenter.contains(ae) && els.playerCenter.hidden)) {
    try { els.playerToggle.focus({ preventScroll: true }); } catch (_) {}
  }
}

function onCenterPlay() {
  if (!playerTitleId) return;
  if (playerStatus === "paused") {
    resumePlayback();
    focusPlayerControl();
    return;
  }
  if (playerStatus === "playing" && !videoFailed) {
    videoBlocked = false;
    startVideoPlayback();
  }
}

function teardownPlayer() {
  playerTitleId = null;
  playerStatus = "idle";
  videoFailed = false;
  videoBlocked = false;
  pendingSeek = 0;
  simSeconds = 0;
  simClipBase = 0;
  lastSentTick = -1;

  const v = els.playerVideo;
  try { v.pause(); } catch (_) {}
  v.removeAttribute("src");
  try { v.load(); } catch (_) {}
  els.playerRoot.hidden = true;
  els.playerStage.classList.remove("is-fallback");
  els.playerFallback.hidden = true;
  els.playerVideo.hidden = false;
  els.playerSpinner.hidden = true;
  releaseInertForFocus();

  let target = playerReturnFocus;
  playerReturnFocus = null;
  if (!target || !target.isConnected) {
    target = null;
    const view = latestState;
    if (els.modalRoot.firstElementChild) target = els.modalRoot.querySelector('[data-testid="detail-close"]');
    else if (view && view.route === "home") target = els.homeView.querySelector('[data-testid="hero-play"]');
    else if (view && view.route === "search") target = els.searchInput;
  }
  if (target && target.isConnected) {
    try { target.focus({ preventScroll: true }); } catch (_) {}
  }
}

function renderPlayer(view) {
  const pb = playbackOf(view);
  if (pb.status === "idle" || !pb.id) {
    if (playerTitleId !== null || !els.playerRoot.hidden) teardownPlayer();
    return;
  }
  const title = findTitle(view.catalog, pb.id) || placeholderTitle(pb.id);
  if (playerTitleId !== pb.id) {
    const wasIdle = playerTitleId === null;
    if (wasIdle) {
      const ae = document.activeElement;
      playerReturnFocus = ae && ae !== document.body && !els.playerRoot.contains(ae) ? ae : null;
      suppressDetailId = modalBuiltId === null ? pb.id : null;
    } else if (suppressDetailId !== null && suppressDetailId !== pb.id) {
      suppressDetailId = null;
    }
    setupPlayerTitle(title, view);
    if (wasIdle) {
      try { els.playerToggle.focus({ preventScroll: true }); } catch (_) {}
    }
  }
  els.playerRoot.hidden = false;
  if (playerStatus !== pb.status) {
    if (pb.status === "playing") {
      playerStatus = "playing";
      clockMark = nowMs();
      lastTickStamp = nowMs();
      startVideoPlayback();
    } else {
      playerStatus = "paused";
      holdVideoPaused();
    }
  }
  syncPlayerChrome();
  updatePlayerTimeline();
}

/* ------------------------------------------------------------------------- */
/* Catalog loading and guest boot                                             */
/* ------------------------------------------------------------------------- */

async function loadCatalog() {
  if (!session || catalogFetching) return;
  catalogFetching = true;
  localCatalogError = "";
  const requestId = ++catalogRequestId;
  renderSafely(false);
  try {
    const res = await fetch("/api/catalog", { headers: { Accept: "application/json" }, cache: "no-store" });
    if (!res.ok) throw new Error("Catalog request failed (HTTP " + res.status + ")");
    let data = null;
    try {
      data = await res.json();
    } catch (_) {
      throw new Error("Catalog response was not valid JSON");
    }
    if (!data || !Array.isArray(data.titles)) throw new Error("Catalog response is missing a titles list");
    const titles = data.titles
      .filter(function (t) { return t && typeof t === "object" && t.id != null && String(t.id) !== ""; })
      .map(sanitizeTitle);
    if (requestId !== catalogRequestId) return;
    catalogFetching = false;
    const ok = act("catalogLoaded", { titles: titles });
    if (!ok) {
      localCatalogError = "The catalog couldn\u2019t be loaded into the app. " + (actionError || "");
      renderSafely(true);
    }
  } catch (err) {
    if (requestId !== catalogRequestId) return;
    catalogFetching = false;
    const detail = messageOf(err);
    const ok = act("catalogFailed", { detail: detail });
    if (!ok) {
      localCatalogError = "The catalog couldn\u2019t be loaded: " + detail;
      renderSafely(true);
    }
  }
}

function retryCatalog() {
  localCatalogError = "";
  if (!session || session.status !== 0) {
    session = null;
    boot();
    return;
  }
  loadCatalog();
}

let booting = false;
async function boot() {
  if (booting) return;
  booting = true;
  bootError = "";
  renderSafely(true);
  try {
    const res = await fetch("/app/streamwave.wasm", { cache: "no-store" });
    if (!res.ok) throw new Error("Guest module request failed (HTTP " + res.status + ")");
    const buf = await res.arrayBuffer();
    const wasmBytes = new Uint8Array(buf);
    session = mount(wasmBytes, null, { bag });
    if (session.status !== 0) {
      const stderr = session.stderr ? String(session.stderr).trim() : "";
      bootError = "The Streamwave guest halted during startup" + (stderr ? ": " + stderr.slice(0, 180) : ".");
    }
  } catch (err) {
    session = null;
    bootError = "Streamwave couldn\u2019t start: " + messageOf(err);
  }
  booting = false;
  renderSafely(true);
  if (session && session.status === 0) loadCatalog();
}

/* ------------------------------------------------------------------------- */
/* Capability bag, snapshot wrapper, mount                                    */
/* ------------------------------------------------------------------------- */

const world = {
  async load(key) {
    const r = await fetch("/api/kv/" + encodeURIComponent(key));
    if (!r.ok) throw new Error("missing");
    return await r.text();
  },
  async save(key, value) {
    const r = await fetch("/api/kv/" + encodeURIComponent(key), {
      method: "PUT",
      headers: { "Content-Type": "text/plain" },
      body: String(value),
    });
    if (!r.ok) throw new Error("save failed");
    return "";
  },
};

const bag = capabilityBag(world);

const baseSnapshot = bag.store.snapshot;
bag.store.snapshot = function (payload) {
  try {
    if (baseSnapshot) baseSnapshot.call(bag.store, payload);
  } catch (_) {}
  let decoded = null;
  try {
    decoded = decodeState(payload);
  } catch (err) {
    uiError = "Couldn\u2019t read app state: " + messageOf(err);
    try { updateBanner(latestState); } catch (_) {}
    return;
  }
  latestState = normalizeState(decoded);
  renderSafely(false);
};

if (bag.effects && typeof bag.effects.snapshot === "function") {
  const baseEffectsSnapshot = bag.effects.snapshot;
  bag.effects.snapshot = function (payload) {
    try {
      baseEffectsSnapshot.call(bag.effects, payload);
    } catch (_) {}
  };
}

/* ------------------------------------------------------------------------- */
/* Events                                                                     */
/* ------------------------------------------------------------------------- */

app.addEventListener("click", function (e) {
  const target = e.target && e.target.closest ? e.target.closest("[data-action]") : null;
  if (!target) return;
  if (target.disabled || target.getAttribute("aria-disabled") === "true") return;
  if (target.tagName === "A") e.preventDefault();
  const action = target.getAttribute("data-action");
  const id = target.getAttribute("data-id") || "";
  switch (action) {
    case "openHome":
      act("openHome");
      if (latestState.route === "home") scrollPageTop();
      break;
    case "openSearch":
      act("openSearch");
      if (latestState.route === "search") {
        focusSearch();
        scrollPageTop();
      }
      break;
    case "openMyList":
      act("openMyList");
      if (latestState.route === "myList") scrollPageTop();
      break;
    case "closeDetail":
      suppressDetailId = null;
      act("closeDetail");
      break;
    case "openDetail":
      suppressDetailId = null;
      if (id) act("openDetail", { id: id });
      break;
    case "play":
      if (id) act("play", { id: id });
      break;
    case "toggleMyList":
      if (id) act("toggleMyList", { id: id });
      break;
    case "setQuery":
      setSearchQuery(target.getAttribute("data-query") || "");
      break;
    case "retryCatalog":
      retryCatalog();
      break;
    default:
      break;
  }
});

els.modalRoot.addEventListener("click", function (e) {
  const t = e.target;
  if (t && t.getAttribute && t.getAttribute("data-modal-backdrop") !== null) {
    act("closeDetail");
  }
});

els.searchInput.addEventListener("input", function () {
  updateSearchClear();
  act("search", { query: els.searchInput.value });
});

els.searchClear.addEventListener("click", function () {
  setSearchQuery("");
  focusSearch();
});

els.profileInput.addEventListener("input", function () {
  profileDirty = true;
  profileNotice = "";
  if (els.profileHint.textContent !== "Press Save or Enter to update your profile.") {
    els.profileHint.textContent = "Press Save or Enter to update your profile.";
  }
});

function submitProfileForm() {
  const name = els.profileInput.value.trim();
  if (!name) {
    profileNotice = "";
    els.profileHint.textContent = "Enter a name first.";
    try { els.profileInput.focus(); } catch (_) {}
    return;
  }
  els.profileInput.value = name;
  profileDirty = false;
  profileNotice = "Saved.";
  act("renameProfile", { name: name });
}

els.profileForm.addEventListener("submit", function (e) {
  e.preventDefault();
  submitProfileForm();
});

els.profileInput.addEventListener("keydown", function (e) {
  if (e.key === "Enter" && !e.isComposing) {
    e.preventDefault();
    submitProfileForm();
  }
});

els.playerToggle.addEventListener("click", function () {
  if (!playerTitleId) return;
  if (playerStatus === "playing") pausePlayback();
  else if (playerStatus === "paused") resumePlayback();
});

els.playerStop.addEventListener("click", function () {
  stopPlayback();
});

els.playerBigPlay.addEventListener("click", function () {
  onCenterPlay();
});

els.playerStage.addEventListener("click", function (e) {
  if (!playerTitleId) return;
  // Any click that travelled through a control or a bar belongs to that
  // control, never to the stage's click-to-toggle behaviour.
  const path = typeof e.composedPath === "function" ? e.composedPath() : [];
  for (let i = 0; i < path.length; i++) {
    const node = path[i];
    if (!node || node === els.playerStage) break;
    if (node.nodeType === 1) {
      const tag = node.tagName;
      if (tag === "BUTTON" || tag === "A" || tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;
      if (node.classList && (node.classList.contains("player-topbar") || node.classList.contains("player-bottombar"))) return;
    }
  }
  if (playerStatus === "playing") {
    if (videoBlocked) return;
    pausePlayback();
  } else if (playerStatus === "paused") {
    resumePlayback();
  }
});

els.playerVideo.addEventListener("error", function () {
  if (!playerTitleId || els.playerRoot.hidden) return;
  if (!els.playerVideo.getAttribute("src")) return;
  enterFallback();
});

els.playerVideo.addEventListener("loadedmetadata", function () {
  if (!playerTitleId) return;
  const v = els.playerVideo;
  let target = pendingSeek;
  pendingSeek = 0;
  const dur = Number(v.duration);
  if (Number.isFinite(dur) && dur > 0 && target >= dur - 0.5) target = 0;
  if (target > 0.1) {
    try { v.currentTime = target; } catch (_) {}
  }
  simSeconds = target;
  simClipBase = target;
  clockMark = nowMs();
  updatePlayerTimeline();
});

els.playerVideo.addEventListener("playing", function () {
  if (!playerTitleId) return;
  videoBlocked = false;
  videoEverPlayed = true;
  els.playerSpinner.hidden = true;
  if (videoFailed) return;
  const v = els.playerVideo;
  const ct = Number(v.currentTime) || 0;
  const dur = Number(v.duration);
  if (playerStatus === "playing" && simSeconds > ct + 1.5 && Number.isFinite(dur) && dur > 0) {
    const target = simSeconds < dur - 0.5 ? simSeconds : simSeconds % Math.max(1, dur - 1);
    try { v.currentTime = target; } catch (_) {}
  } else if (simSeconds < ct) {
    simSeconds = ct;
  }
  clockMark = nowMs();
  syncPlayerChrome();
});

els.playerVideo.addEventListener("pause", function () {
  if (playerTitleId) syncPlayerChrome();
});

els.playerVideo.addEventListener("ended", function () {
  if (!playerTitleId || playerStatus !== "playing") return;
  flushTick();
  act("pause");
});

els.playerVideo.addEventListener("waiting", function () {
  if (playerTitleId && playerStatus === "playing" && !videoFailed) els.playerSpinner.hidden = false;
});

els.playerVideo.addEventListener("canplay", function () {
  if (!videoFailed) els.playerSpinner.hidden = true;
});

els.playerVideo.addEventListener("timeupdate", function () {
  if (playerTitleId && playerStatus === "playing") updatePlayerTimeline();
});

document.addEventListener("keydown", function (e) {
  if (e.key !== "Escape" && e.key !== "Esc") return;
  const pb = playbackOf(latestState);
  if (pb.status !== "idle") {
    e.preventDefault();
    stopPlayback();
    return;
  }
  if (selectedIdOf(latestState)) {
    e.preventDefault();
    suppressDetailId = null;
    act("closeDetail");
    return;
  }
  if (document.activeElement === els.searchInput && els.searchInput.value) {
    e.preventDefault();
    setSearchQuery("");
  }
});

/* ------------------------------------------------------------------------- */
/* Start                                                                      */
/* ------------------------------------------------------------------------- */

try {
  window.__streamwave = {
    getState: function () { return latestState; },
    getSession: function () { return session; },
    getPlayerDebug: function () {
      return {
        playerTitleId: playerTitleId,
        playerStatus: playerStatus,
        videoFailed: videoFailed,
        videoBlocked: videoBlocked,
        videoEverPlayed: videoEverPlayed,
        simSeconds: simSeconds,
        simClipBase: simClipBase,
        clockMark: clockMark,
        lastSentTick: lastSentTick,
        lastTickStamp: lastTickStamp,
        loadDeadline: loadDeadline,
        now: nowMs(),
        centerHidden: els.playerCenter.hidden,
      };
    },
  };
} catch (_) {}

setInterval(playerLoop, 250);

renderSafely(true);
boot();
