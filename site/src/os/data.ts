import gothamRain from "../assets/wp/gotham-rain.jpg";
import neonNight from "../assets/wp/neon-night.jpg";
import noirCrimson from "../assets/wp/noir-crimson.jpg";
import noirOled from "../assets/wp/noir-oled.jpg";
import symbiote from "../assets/wp/symbiote-black.jpg";
import verse from "../assets/wp/verse-halftone.jpg";

export type RGB = [number, number, number];
export type Palette = { tint: RGB; accent: RGB; glow: RGB };
export type WpCat = "live" | "noir" | "verse" | "abstract";
export type LiveKind = "rain" | "halftone" | "aurora" | "glass";

export interface Wallpaper {
  id: string;
  name: string;
  cat: WpCat;
  blurb: string;
  img?: string;
  /** CSS background for wallpapers that are pure gradients. */
  css?: string;
  live?: LiveKind;
  /** Optional looping video. Live wallpapers fall back to the canvas shader. */
  video?: string;
  /** Used until the canvas sampler has read the picture, and for gradient-only wallpapers. */
  palette: Palette;
}

export const WALLPAPERS: Wallpaper[] = [
  {
    id: "live-gotham",
    name: "Gotham Rain & Lightning",
    cat: "live",
    live: "rain",
    img: gothamRain,
    blurb: "Storm over a dark skyline. Rain streaks, distant lightning.",
    palette: { tint: [14, 26, 34], accent: [96, 190, 214], glow: [88, 170, 205] },
  },
  {
    id: "live-verse",
    name: "Spider-Verse Halftone Embers",
    cat: "live",
    live: "halftone",
    img: verse,
    blurb: "Neon halftone field with rising embers.",
    palette: { tint: [34, 14, 46], accent: [255, 92, 190], glow: [96, 214, 255] },
  },
  {
    id: "live-aurora",
    name: "Deep Space Aurora",
    cat: "live",
    live: "aurora",
    css: "radial-gradient(120% 90% at 50% 120%, #0b1b2e 0%, #050812 60%)",
    blurb: "Slow northern-light ribbons over a star field.",
    palette: { tint: [8, 28, 34], accent: [92, 236, 190], glow: [110, 150, 255] },
  },
  {
    id: "live-glass",
    name: "Cyberpunk Glass Rain",
    cat: "live",
    live: "glass",
    img: neonNight,
    blurb: "Neon avenue behind a rain-beaded window.",
    palette: { tint: [30, 14, 44], accent: [255, 96, 200], glow: [90, 140, 255] },
  },
  {
    id: "noir-crimson",
    name: "Crimson Noir Rooftop",
    cat: "noir",
    img: noirCrimson,
    blurb: "Flare-lit rooftop, gargoyles, red mist.",
    palette: { tint: [40, 10, 14], accent: [255, 82, 92], glow: [255, 60, 70] },
  },
  {
    id: "gotham-rain",
    name: "Gotham Skyline, Rain",
    cat: "noir",
    img: gothamRain,
    blurb: "Gothic skyline, wet streets, amber windows.",
    palette: { tint: [14, 26, 34], accent: [96, 190, 214], glow: [88, 170, 205] },
  },
  {
    id: "noir-oled",
    name: "Dark Tower OLED",
    cat: "noir",
    img: noirOled,
    blurb: "Almost pure black. One tower, one rim of moonlight.",
    palette: { tint: [10, 14, 24], accent: [130, 170, 255], glow: [110, 150, 255] },
  },
  {
    id: "verse-halftone",
    name: "Spider-Verse Halftone City",
    cat: "verse",
    img: verse,
    blurb: "Comic-print skyline, offset colour, big shapes.",
    palette: { tint: [34, 14, 46], accent: [255, 92, 190], glow: [96, 214, 255] },
  },
  {
    id: "symbiote",
    name: "Symbiote Black",
    cat: "verse",
    img: symbiote,
    blurb: "Wet black tendrils with white web lines.",
    palette: { tint: [12, 14, 22], accent: [190, 210, 255], glow: [150, 180, 255] },
  },
  {
    id: "neon-night",
    name: "Neon Night Avenue",
    cat: "verse",
    img: neonNight,
    blurb: "Magenta and electric blue on wet asphalt.",
    palette: { tint: [30, 14, 44], accent: [255, 96, 200], glow: [90, 140, 255] },
  },
  {
    id: "obsidian-bloom",
    name: "Obsidian Bloom",
    cat: "abstract",
    css: "radial-gradient(60% 70% at 78% 18%, rgba(120,90,255,.55), transparent 62%), radial-gradient(55% 60% at 12% 88%, rgba(40,180,255,.38), transparent 60%), linear-gradient(160deg,#0a0b12,#05060a)",
    blurb: "Pure OLED black with two slow colour blooms.",
    palette: { tint: [20, 16, 40], accent: [150, 130, 255], glow: [120, 100, 255] },
  },
  {
    id: "ember-mesh",
    name: "Ember Mesh",
    cat: "abstract",
    css: "radial-gradient(55% 60% at 20% 20%, rgba(255,130,60,.5), transparent 62%), radial-gradient(60% 60% at 85% 80%, rgba(255,60,120,.4), transparent 62%), linear-gradient(160deg,#120a0c,#07050a)",
    blurb: "Warm mesh gradient on charcoal.",
    palette: { tint: [38, 18, 14], accent: [255, 150, 90], glow: [255, 100, 90] },
  },
];

export const WP_BY_ID = Object.fromEntries(WALLPAPERS.map((w) => [w.id, w])) as Record<string, Wallpaper>;

export const WP_FILTERS: { id: "all" | WpCat; label: string }[] = [
  { id: "all", label: "All" },
  { id: "live", label: "Live Wallpapers" },
  { id: "noir", label: "Gotham Noir" },
  { id: "verse", label: "Spider-Verse" },
  { id: "abstract", label: "Abstract & OLED" },
];

export type EffectId = "edge" | "aurora" | "pulse" | "prism" | "off";
export const EFFECTS: { id: EffectId; name: string; blurb: string; tag?: string }[] = [
  { id: "edge", name: "Glow Edge", blurb: "A silky bloom runs the rim of the screen in your wallpaper's glow colour.", tag: "Default" },
  { id: "aurora", name: "Aurora", blurb: "Soft northern-light ribbons drift across the top of the screen." },
  { id: "pulse", name: "Pulse Halo", blurb: "The edges breathe once every four seconds. Nothing else moves." },
  { id: "prism", name: "Prism Silk", blurb: "A slow spectral sheen travels the rim, desaturated so it stays calm." },
  { id: "off", name: "Off", blurb: "No ambient effect while charging." },
];

export interface Network {
  ssid: string;
  signal: 1 | 2 | 3 | 4;
  secure: boolean;
  band: "2.4 GHz" | "5 GHz" | "6 GHz";
  std: string;
}
export const NETWORKS: Network[] = [
  { ssid: "Home_5G_Ultra", signal: 4, secure: true, band: "5 GHz", std: "Wi-Fi 6" },
  { ssid: "Studio_Mesh_6E", signal: 4, secure: true, band: "6 GHz", std: "Wi-Fi 6E" },
  { ssid: "Cafe Lumen Guest", signal: 3, secure: false, band: "5 GHz", std: "Wi-Fi 5" },
  { ssid: "NEPAL-FIBER-2G", signal: 2, secure: true, band: "2.4 GHz", std: "Wi-Fi 4" },
  { ssid: "Neighbour_Net", signal: 1, secure: true, band: "2.4 GHz", std: "Wi-Fi 4" },
];

export type BtKind = "headphones" | "mouse" | "keyboard" | "controller" | "phone" | "earbuds";
export interface BtDevice {
  id: string;
  name: string;
  kind: BtKind;
  battery: number;
}
export const BT_DEVICES: BtDevice[] = [
  { id: "xm5", name: "Sony WH-1000XM5", kind: "headphones", battery: 85 },
  { id: "mx", name: "MX Master 3S", kind: "mouse", battery: 92 },
  { id: "q1", name: "Keychron Q1 Max", kind: "keyboard", battery: 64 },
  { id: "ds", name: "DualSense Edge", kind: "controller", battery: 41 },
  { id: "px", name: "Pixel 9 Pro", kind: "phone", battery: 77 },
];
export const DISCOVERABLE: BtDevice = { id: "buds", name: "Galaxy Buds3 Pro", kind: "earbuds", battery: 58 };

export type AppId = "browser" | "terminal" | "notes" | "settings";
export const APP_META: Record<AppId, { name: string; hue: number }> = {
  browser: { name: "Browser", hue: 214 },
  terminal: { name: "Terminal", hue: 150 },
  notes: { name: "Notes", hue: 42 },
  settings: { name: "Settings", hue: 262 },
};
