import { useEffect, useState, type RefObject } from "react";
import { WP_BY_ID, type Palette, type RGB, type Wallpaper } from "./data";

const cache = new Map<string, Palette>();
const LS = "whirlpool-palette-v2:";

/** Palettes are cached in localStorage so a theme that was sampled once applies in 0 ms on every later visit. */
function readStored(id: string): Palette | undefined {
  try {
    const raw = localStorage.getItem(LS + id);
    if (!raw) return undefined;
    const p = JSON.parse(raw) as Palette;
    return p?.tint?.length === 3 && p.accent?.length === 3 && p.glow?.length === 3 ? p : undefined;
  } catch {
    return undefined;
  }
}
function remember(id: string, p: Palette) {
  cache.set(id, p);
  try {
    localStorage.setItem(LS + id, JSON.stringify(p));
  } catch {
    /* storage may be blocked */
  }
}
function recall(id: string): Palette | undefined {
  const hit = cache.get(id) ?? readStored(id);
  if (hit && !cache.has(id)) cache.set(id, hit);
  return hit;
}
const NEUTRAL: Palette = { tint: [20, 22, 30], accent: [130, 170, 255], glow: [130, 170, 255] };

const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));

function rgbToHsl([r, g, b]: RGB): [number, number, number] {
  r /= 255; g /= 255; b /= 255;
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2;
  if (mx === mn) return [0, 0, l];
  const d = mx - mn;
  const s = l > 0.5 ? d / (2 - mx - mn) : d / (mx + mn);
  const h = mx === r ? (g - b) / d + (g < b ? 6 : 0) : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s, l];
}
function hslToRgb(h: number, s: number, l: number): RGB {
  h = ((h % 360) + 360) % 360;
  const c = (1 - Math.abs(2 * l - 1)) * s, x = c * (1 - Math.abs(((h / 60) % 2) - 1)), m = l - c / 2;
  const [r, g, b] = h < 60 ? [c, x, 0] : h < 120 ? [x, c, 0] : h < 180 ? [0, c, x] : h < 240 ? [0, x, c] : h < 300 ? [x, 0, c] : [c, 0, x];
  return [Math.round((r + m) * 255), Math.round((g + m) * 255), Math.round((b + m) * 255)];
}
const lum = ([r, g, b]: RGB) => {
  const f = (v: number) => ((v /= 255) <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4));
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
};

/** Reads a picture on an offscreen canvas and returns a surface tint, a vibrant accent and a glow colour. */
export function samplePalette(wp: Wallpaper): Promise<Palette> {
  const hit = recall(wp.id);
  if (hit) return Promise.resolve(hit);
  if (!wp.img) {
    cache.set(wp.id, wp.palette);
    return Promise.resolve(wp.palette);
  }
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const W = 64, H = 40;
        const c = document.createElement("canvas");
        c.width = W; c.height = H;
        const ctx = c.getContext("2d", { willReadFrequently: true })!;
        ctx.drawImage(img, 0, 0, W, H);
        const px = ctx.getImageData(0, 0, W, H).data;
        let R = 0, G = 0, B = 0;
        const bins = new Array(24).fill(0);
        const binSum = new Array(24).fill(0);
        for (let i = 0; i < px.length; i += 4) {
          R += px[i]; G += px[i + 1]; B += px[i + 2];
          const [h, s, l] = rgbToHsl([px[i], px[i + 1], px[i + 2]]);
          const w = s * s * (l > 0.18 && l < 0.88 ? 1 : 0.15) * (0.4 + l);
          const bi = Math.floor(h / 15) % 24;
          bins[bi] += w;
          binSum[bi] += w * h;
        }
        const n = px.length / 4;
        const [th, ts] = rgbToHsl([R / n, G / n, B / n]);
        const sampled = hslToRgb(th, clamp(ts, 0.28, 0.55), clamp(0.12, 0.08, 0.16));
        const total = bins.reduce((a, b) => a + b, 0);
        let best = bins.indexOf(Math.max(...bins));
        if (total < 8) {
          remember(wp.id, wp.palette);
          return resolve(wp.palette);
        }
        const hue1 = binSum[best] / (bins[best] || 1);
        let second = -1, sv = 0;
        for (let i = 0; i < 24; i++) {
          const d = Math.min(Math.abs(i - best), 24 - Math.abs(i - best));
          if (d >= 3 && bins[i] > sv) { sv = bins[i]; second = i; }
        }
        const hue2 = second >= 0 && sv > bins[best] * 0.2 ? binSum[second] / bins[second] : hue1 + 28;
        // The curated accent and glow are authoritative (a soft blossom pink must not turn into the picture's
        // most saturated coral); the picture contributes the surface tint, blended with the curated one.
        const accent = wp.palette ? wp.palette.accent : hslToRgb(hue1, 0.78, 0.64);
        const glow = wp.palette ? wp.palette.glow : hslToRgb(hue2, 0.85, 0.6);
        const tint = wp.palette ? (sampled.map((v, i) => Math.round(v * 0.5 + wp.palette.tint[i] * 0.5)) as RGB) : sampled;
        const p = { tint, accent, glow };
        remember(wp.id, p);
        resolve(p);
      } catch {
        resolve(wp.palette);
      }
    };
    img.onerror = () => resolve(wp.palette);
    img.src = wp.img!;
  });
}

export const paletteOf = (id: string): Palette => recall(id) ?? WP_BY_ID[id]?.palette ?? NEUTRAL;

const ALPHA = { subtle: 0.5, balanced: 0.62, vivid: 0.78 } as const;

export function applyPalette(el: HTMLElement, p: Palette, glass: keyof typeof ALPHA) {
  const j = (c: RGB) => c.join(", ");
  el.style.setProperty("--wp-tint-rgb", j(p.tint));
  el.style.setProperty("--wp-accent-rgb", j(p.accent));
  el.style.setProperty("--wp-glow-rgb", j(p.glow));
  el.style.setProperty("--wp-on-accent", lum(p.accent) > 0.3 ? "#07080c" : "#ffffff");
  el.style.setProperty("--wp-glass-a", String(ALPHA[glass]));
}

/**
 * Chameleon glass engine. Extracts the palette of the active wallpaper and publishes
 * --wp-tint-rgb, --wp-accent-rgb, --wp-glow-rgb, --wp-surface-glass on the target element (and :root when primary).
 */
export function useWallpaperPalette(
  wpId: string,
  ref: RefObject<HTMLElement | null>,
  opts: { primary?: boolean; chameleon?: boolean; glass?: keyof typeof ALPHA } = {},
): Palette {
  const { primary = false, chameleon = true, glass = "balanced" } = opts;
  const [pal, setPal] = useState<Palette>(() => paletteOf(wpId));
  useEffect(() => {
    let live = true;
    const wp = WP_BY_ID[wpId];
    if (!wp) return;
    setPal(recall(wpId) ?? wp.palette);
    samplePalette(wp).then((p) => live && setPal(p));
    return () => {
      live = false;
    };
  }, [wpId]);
  const eff = chameleon ? pal : NEUTRAL;
  useEffect(() => {
    if (ref.current) applyPalette(ref.current, eff, glass);
    if (primary) applyPalette(document.documentElement, eff, glass);
  }, [eff, glass, ref, primary]);
  return eff;
}

/** Number of wallpaper palettes stored in localStorage (for the Performance page). */
export function storedPaletteCount(): number {
  try {
    return Object.keys(localStorage).filter((k) => k.startsWith(LS)).length;
  } catch {
    return 0;
  }
}
export function clearPaletteCache() {
  cache.clear();
  try {
    Object.keys(localStorage).filter((k) => k.startsWith(LS)).forEach((k) => localStorage.removeItem(k));
  } catch {
    /* ignore */
  }
}
