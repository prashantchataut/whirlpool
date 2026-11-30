import ghibli from "../assets/wp/ghibli-meadow.jpg";
import kyoto from "../assets/wp/kyoto-torii-mist.jpg";
import sakura from "../assets/wp/sakura-serenity.jpg";
import shinkai from "../assets/wp/shinkai-twilight.jpg";

export type RGB = [number, number, number];
export type Palette = { tint: RGB; accent: RGB; glow: RGB };
export type WpCat = "live" | "anime" | "minimal";
export type LiveKind = "petals" | "stars" | "meadow";

export interface Wallpaper {
  id: string;
  name: string;
  short: string;
  cat: WpCat;
  blurb: string;
  img?: string;
  /** CSS background for wallpapers that are pure gradients. */
  css?: string;
  live?: LiveKind;
  /** Optional looping video. Live wallpapers fall back to the canvas layer. */
  video?: string;
  /** Used until the sampler has read the picture, and for gradient-only wallpapers. */
  palette: Palette;
}

export const WALLPAPERS: Wallpaper[] = [
  {
    id: "sakura-serenity",
    name: "Sakura Serenity",
    short: "Sakura",
    cat: "live",
    live: "petals",
    img: sakura,
    blurb: "A cherry tree at dusk. Petals drift down, slowly.",
    palette: { tint: [43, 35, 56], accent: [246, 198, 212], glow: [250, 220, 228] },
  },
  {
    id: "shinkai-twilight",
    name: "Shinkai Twilight",
    short: "Shinkai",
    cat: "live",
    live: "stars",
    img: shinkai,
    blurb: "A painted dusk sky. Faint stars, and now and then a comet.",
    palette: { tint: [24, 29, 49], accent: [124, 131, 253], glow: [243, 166, 181] },
  },
  {
    id: "ghibli-meadow",
    name: "Ghibli Summer Meadow",
    short: "Meadow",
    cat: "live",
    live: "meadow",
    img: ghibli,
    blurb: "A sunlit hillside. A breeze moves the light, seeds float up.",
    palette: { tint: [22, 38, 35], accent: [89, 169, 133], glow: [136, 201, 242] },
  },
  {
    id: "kyoto-torii-mist",
    name: "Kyoto Torii Mist",
    short: "Kyoto",
    cat: "anime",
    img: kyoto,
    blurb: "One vermilion gate in the morning mist.",
    palette: { tint: [28, 25, 26], accent: [224, 90, 71], glow: [232, 223, 213] },
  },
  {
    id: "frosted-zen",
    name: "Frosted Zen",
    short: "Zen",
    cat: "minimal",
    css: "radial-gradient(70% 60% at 50% 0%, rgba(232,223,213,.16), transparent 70%), linear-gradient(170deg,#23252b 0%,#15161a 100%)",
    blurb: "Dark titanium and warm alabaster. Nothing else.",
    palette: { tint: [26, 27, 32], accent: [226, 219, 208], glow: [170, 176, 188] },
  },
];

export const DEFAULT_WALLPAPER = "sakura-serenity";

export const WP_BY_ID = Object.fromEntries(WALLPAPERS.map((w) => [w.id, w])) as Record<string, Wallpaper>;

export const WP_FILTERS: { id: "all" | WpCat; label: string }[] = [
  { id: "all", label: "All" },
  { id: "live", label: "Live" },
  { id: "anime", label: "Scenic" },
  { id: "minimal", label: "Minimal" },
];

export type EffectId = "edge" | "aurora" | "pulse" | "prism" | "off";
export const EFFECTS: { id: EffectId; name: string; blurb: string; tag?: string }[] = [
  { id: "edge", name: "Glow Edge", blurb: "A silky bloom runs the rim of the screen in your wallpaper's glow colour.", tag: "Default" },
  { id: "aurora", name: "Aurora", blurb: "Soft northern-light ribbons drift across the top of the screen." },
  { id: "pulse", name: "Pulse Halo", blurb: "The edges breathe once every four seconds. Nothing else moves." },
  { id: "prism", name: "Prism Silk", blurb: "A slow spectral sheen travels the rim, desaturated so it stays calm." },
  { id: "off", name: "Off", blurb: "No ambient effect while charging." },
];

/** Battery level reported by the simulated shell. */
export const BATTERY = 88;

export interface Network {
  ssid: string;
  signal: 1 | 2 | 3 | 4;
  secure: boolean;
  band: "2.4 GHz" | "5 GHz" | "6 GHz";
  std: string;
}
export const NETWORKS: Network[] = [
  { ssid: "Home_5G_Ultra", signal: 4, secure: true, band: "5 GHz", std: "Wi-Fi 6" },
  { ssid: "Sakura_Studio_5G", signal: 4, secure: true, band: "5 GHz", std: "Wi-Fi 6" },
  { ssid: "Studio_Mesh_6E", signal: 3, secure: true, band: "6 GHz", std: "Wi-Fi 6E" },
  { ssid: "Cafe Lumen Guest", signal: 3, secure: false, band: "5 GHz", std: "Wi-Fi 5" },
  { ssid: "NEPAL-FIBER-2G", signal: 2, secure: true, band: "2.4 GHz", std: "Wi-Fi 4" },
];

export type BtKind = "headphones" | "mouse" | "keyboard" | "controller" | "phone" | "earbuds";
export interface BtDevice {
  id: string;
  name: string;
  kind: BtKind;
  battery: number;
}
export const BT_DEVICES: BtDevice[] = [
  { id: "airpods", name: "AirPods Pro", kind: "earbuds", battery: 92 },
  { id: "xm5", name: "Sony WH-1000XM5", kind: "headphones", battery: 85 },
  { id: "k2", name: "Keychron K2", kind: "keyboard", battery: 64 },
  { id: "mx", name: "MX Master 3S", kind: "mouse", battery: 78 },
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
