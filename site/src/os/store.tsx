import { createContext, useCallback, useContext, useEffect, useMemo, useReducer, useRef, type ReactNode } from "react";
import { BATTERY, BT_DEVICES, DEFAULT_WALLPAPER, DISCOVERABLE, NETWORKS, WP_BY_ID, type AppId, type BtDevice, type BtKind, type EffectId } from "./data";

export type QsPage = "main" | "wifi" | "bt";
export type SettingsPage = "personalization" | "island" | "network" | "bluetooth" | "charging" | "performance";

/** What the Dynamic Island can be asked to show. */
export type IslandPayload =
  | { kind: "charging"; effect: EffectId; level: number }
  | { kind: "wifi"; ssid: string }
  | { kind: "bt"; name: string; device: BtKind; connected: boolean; battery: number }
  | { kind: "hud"; hud: "volume" | "brightness" | "focus"; value: number; on?: boolean };
export type IslandItem = IslandPayload & { id: number; hold: number };

export interface IslandPrefs {
  enabled: boolean;
  charging: boolean;
  connectivity: boolean;
  hud: boolean;
  hover: boolean;
}

const HOLD = { charging: 3400, wifi: 2600, bt: 2600, hud: 1500, focus: 1800 } as const;

export interface Win {
  id: string;
  app: AppId;
  x: number;
  y: number;
  w: number;
  h: number;
  z: number;
  minimized: boolean;
  maxed: boolean;
  prev?: { x: number; y: number; w: number; h: number };
  data: Record<string, any>;
}

export interface OSState {
  wallpaper: string;
  effect: EffectId;
  effectNonce: number;
  charging: boolean;
  ecoMode: boolean;
  islandPrefs: IslandPrefs;
  island: IslandItem | null;
  chameleon: boolean;
  glassStrength: "subtle" | "balanced" | "vivid";
  wifi: { on: boolean; connected: string | null; connecting: string | null; saved: string[]; scanning: boolean };
  bt: { on: boolean; connected: string[]; connecting: string | null; devices: BtDevice[]; scanning: boolean };
  airplane: boolean;
  dnd: boolean;
  nightLight: boolean;
  brightness: number;
  volume: number;
  muted: boolean;
  scale: number;
  taskbar: { previews: boolean; peek: boolean; align: "center" | "left"; transparency: number; labels: boolean };
  windows: Win[];
  topZ: number;
  focusId: string | null;
  peekId: string | null;
  qsOpen: boolean;
  qsPage: QsPage;
  settingsPage: SettingsPage;
  uid: number;
}

const WIN_DEFAULT: Record<AppId, { w: number; h: number }> = {
  browser: { w: 760, h: 480 },
  terminal: { w: 620, h: 400 },
  notes: { w: 460, h: 380 },
  settings: { w: 1020, h: 660 },
};

const BROWSER_PAGES = [
  { kind: "docs", title: "Whirlpool · Release notes", url: "whirlpool.dev/releases" },
  { kind: "board", title: "Roadmap · Linear", url: "linear.app/whirlpool/roadmap" },
  { kind: "gallery", title: "Wallpaper vault · Sakura & Shinkai", url: "whirlpool.dev/vault" },
];
const TERM_TITLES = ["pwsh · ~/whirlpool", "cargo · build --release"];

export function initialData(app: AppId, n: number): Record<string, any> {
  if (app === "browser") return { ...BROWSER_PAGES[n % BROWSER_PAGES.length] };
  if (app === "terminal")
    return {
      title: TERM_TITLES[n % TERM_TITLES.length],
      lines: n % 2 === 0 ? ["Whirlpool shell 4.2 · type help", "$ wifi status"] : ["   Compiling whirlpool-core v4.2.0", "    Finished release [optimized] in 38.2s"],
    };
  if (app === "notes") return { title: "Dock ideas", text: "Dock ideas\n\n• Close a background window from its preview without losing focus\n• Quick settings pick up the wallpaper colour\n• Charging effect: Glow Edge by default" };
  return { title: "Settings" };
}

export function seedWindows(): { windows: Win[]; topZ: number; uid: number } {
  const mk = (id: string, app: AppId, x: number, y: number, n: number, z: number, wh?: { w: number; h: number }): Win => ({
    id, app, x, y, z, minimized: false, maxed: false, ...(wh ?? WIN_DEFAULT[app]), data: initialData(app, n),
  });
  const windows = [
    mk("w1", "browser", 44, 44, 0, 1, { w: 620, h: 380 }),
    mk("w2", "browser", 104, 92, 1, 2, { w: 620, h: 380 }),
    mk("w3", "terminal", 48, 440, 0, 3, { w: 520, h: 300 }),
    mk("w4", "terminal", 600, 470, 1, 4, { w: 440, h: 280 }),
    mk("w5", "notes", 780, 64, 0, 5, { w: 400, h: 310 }),
  ];
  return { windows, topZ: 5, uid: 10 };
}

export function calmWindows(): { windows: Win[]; topZ: number; uid: number } {
  const mk = (id: string, app: AppId, x: number, y: number, z: number, n: number, w: number, h: number): Win => ({ id, app, x, y, z, w, h, minimized: false, maxed: false, data: initialData(app, n) });
  return { windows: [mk("w1", "browser", 70, 118, 1, 1, 600, 370), mk("w2", "notes", 700, 170, 2, 0, 380, 300)], topZ: 2, uid: 10 };
}

export function initialState(opts?: { wallpaper?: string; qsOpen?: boolean; windows?: boolean | "calm" }): OSState {
  const seeded = opts?.windows === false ? { windows: [], topZ: 0, uid: 10 } : opts?.windows === "calm" ? calmWindows() : seedWindows();
  return {
    wallpaper: opts?.wallpaper ?? DEFAULT_WALLPAPER,
    effect: "edge",
    effectNonce: 0,
    charging: true,
    ecoMode: false,
    islandPrefs: { enabled: true, charging: true, connectivity: true, hud: true, hover: true },
    island: null,
    chameleon: true,
    glassStrength: "balanced",
    wifi: { on: true, connected: "Home_5G_Ultra", connecting: null, saved: ["Home_5G_Ultra", "Sakura_Studio_5G"], scanning: false },
    bt: { on: true, connected: ["xm5", "mx"], connecting: null, devices: [...BT_DEVICES], scanning: false },
    airplane: false,
    dnd: false,
    nightLight: false,
    brightness: 82,
    volume: 46,
    muted: false,
    scale: 100,
    taskbar: { previews: true, peek: true, align: "center", transparency: 70, labels: false },
    ...seeded,
    focusId: seeded.windows.length ? seeded.windows[seeded.windows.length - 1].id : null,
    peekId: null,
    qsOpen: opts?.qsOpen ?? false,
    qsPage: "main",
    settingsPage: "personalization",
  };
}

type Action =
  | { t: "patch"; p: Partial<OSState> }
  | { t: "wifi"; p: Partial<OSState["wifi"]> }
  | { t: "bt"; p: Partial<OSState["bt"]> }
  | { t: "open"; app: AppId; page?: SettingsPage }
  | { t: "focus"; id: string }
  | { t: "close"; id: string }
  | { t: "min"; id: string }
  | { t: "max"; id: string }
  | { t: "move"; id: string; x: number; y: number }
  | { t: "data"; id: string; p: Record<string, any> }
  | { t: "taskbar"; p: Partial<OSState["taskbar"]> }
  | { t: "btAdd"; d: BtDevice };

function reducer(s: OSState, a: Action): OSState {
  switch (a.t) {
    case "patch":
      return { ...s, ...a.p };
    case "wifi":
      return { ...s, wifi: { ...s.wifi, ...a.p } };
    case "bt":
      return { ...s, bt: { ...s.bt, ...a.p } };
    case "taskbar":
      return { ...s, taskbar: { ...s.taskbar, ...a.p } };
    case "btAdd":
      return s.bt.devices.some((d) => d.id === a.d.id) ? s : { ...s, bt: { ...s.bt, devices: [...s.bt.devices, a.d], scanning: false } };
    case "open": {
      if (a.app === "settings") {
        const ex = s.windows.find((w) => w.app === "settings");
        if (ex) {
          const z = s.topZ + 1;
          return { ...s, windows: s.windows.map((w) => (w.id === ex.id ? { ...w, minimized: false, z } : w)), topZ: z, focusId: ex.id, settingsPage: a.page ?? s.settingsPage, qsOpen: false };
        }
      }
      const z = s.topZ + 1;
      const n = s.windows.filter((w) => w.app === a.app).length + s.uid;
      const id = `w${s.uid + 1}`;
      const size = WIN_DEFAULT[a.app];
      const off = (n % 5) * 28;
      const win: Win = { id, app: a.app, x: 90 + off, y: 60 + off, ...size, z, minimized: false, maxed: false, data: initialData(a.app, n) };
      return { ...s, windows: [...s.windows, win], topZ: z, focusId: id, uid: s.uid + 1, qsOpen: false, settingsPage: a.page ?? s.settingsPage };
    }
    case "focus": {
      const z = s.topZ + 1;
      return { ...s, windows: s.windows.map((w) => (w.id === a.id ? { ...w, minimized: false, z } : w)), topZ: z, focusId: a.id, qsOpen: false };
    }
    case "close": {
      const windows = s.windows.filter((w) => w.id !== a.id);
      let focusId = s.focusId;
      if (focusId === a.id) {
        const vis = windows.filter((w) => !w.minimized).sort((p, q) => q.z - p.z);
        focusId = vis[0]?.id ?? null;
      }
      return { ...s, windows, focusId, peekId: s.peekId === a.id ? null : s.peekId };
    }
    case "min": {
      const windows = s.windows.map((w) => (w.id === a.id ? { ...w, minimized: true } : w));
      const vis = windows.filter((w) => !w.minimized).sort((p, q) => q.z - p.z);
      return { ...s, windows, focusId: s.focusId === a.id ? vis[0]?.id ?? null : s.focusId };
    }
    case "max":
      return {
        ...s,
        windows: s.windows.map((w) =>
          w.id !== a.id ? w : w.maxed ? { ...w, ...(w.prev ?? {}), maxed: false } : { ...w, prev: { x: w.x, y: w.y, w: w.w, h: w.h }, maxed: true },
        ),
      };
    case "move":
      return { ...s, windows: s.windows.map((w) => (w.id === a.id ? { ...w, x: a.x, y: a.y } : w)) };
    case "data":
      return { ...s, windows: s.windows.map((w) => (w.id === a.id ? { ...w, data: { ...w.data, ...a.p } } : w)) };
  }
}

const KEY = "whirlpool-web-workspace-v3";
const PERSIST: (keyof OSState)[] = ["wallpaper", "effect", "charging", "ecoMode", "islandPrefs", "chameleon", "glassStrength", "wifi", "bt", "airplane", "dnd", "nightLight", "brightness", "volume", "muted", "scale", "taskbar"];

function load(base: OSState): OSState {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return base;
    const p = JSON.parse(raw);
    const next = { ...base };
    for (const k of PERSIST) if (p[k] !== undefined) (next as any)[k] = p[k];
    if (!WP_BY_ID[next.wallpaper]) next.wallpaper = DEFAULT_WALLPAPER;
    next.islandPrefs = { ...base.islandPrefs, ...next.islandPrefs };
    next.wifi = { ...next.wifi, connecting: null, scanning: false };
    next.bt = { ...next.bt, connecting: null, scanning: false };
    return next;
  } catch {
    return base;
  }
}

export interface Actions {
  set: (p: Partial<OSState>) => void;
  setWallpaper: (id: string) => void;
  setEffect: (e: EffectId) => void;
  previewEffect: () => void;
  open: (app: AppId, page?: SettingsPage) => void;
  focus: (id: string) => void;
  close: (id: string) => void;
  minimize: (id: string) => void;
  toggleMax: (id: string) => void;
  move: (id: string, x: number, y: number) => void;
  setData: (id: string, p: Record<string, any>) => void;
  taskbar: (p: Partial<OSState["taskbar"]>) => void;
  toggleQs: (force?: boolean) => void;
  qsPage: (p: QsPage) => void;
  peek: (id: string | null) => void;
  wifiPower: (on: boolean) => void;
  wifiScan: () => void;
  wifiConnect: (ssid: string, password?: string) => Promise<boolean>;
  wifiDisconnect: () => void;
  btPower: (on: boolean) => void;
  btToggle: (id: string) => void;
  btScan: () => void;
  setAirplane: (on: boolean) => void;
  resetAll: () => void;
  triggerIslandNotification: (p: IslandPayload) => void;
  dismissIsland: () => void;
}

/** Global entry point: queue a notification on the primary workspace's Dynamic Island. */
let primaryTrigger: ((p: IslandPayload) => void) | null = null;
export function triggerIslandNotification(p: IslandPayload) {
  primaryTrigger?.(p);
}

interface Ctx {
  s: OSState;
  a: Actions;
  embedded: boolean;
}
const OSCtx = createContext<Ctx | null>(null);
export const useOS = () => {
  const c = useContext(OSCtx);
  if (!c) throw new Error("useOS outside provider");
  return c;
};

export function OSProvider({
  children,
  embedded = false,
  wallpaper,
  qsOpen,
  windows,
}: {
  children: ReactNode;
  embedded?: boolean;
  wallpaper?: string;
  qsOpen?: boolean;
  windows?: boolean | "calm";
}) {
  const [s, dispatch] = useReducer(reducer, undefined, () => {
    const base = initialState({ wallpaper, qsOpen, windows });
    return embedded ? base : load(base);
  });
  const sRef = useRef(s);
  sRef.current = s;
  const timers = useRef<number[]>([]);
  useEffect(() => () => timers.current.forEach(clearTimeout), []);
  const later = useCallback((fn: () => void, ms: number) => {
    timers.current.push(window.setTimeout(fn, ms));
  }, []);

  // Dynamic Island queue: one item on screen, the rest wait. A HUD replaces a HUD of the same kind in place.
  const isl = useRef({ cur: null as IslandItem | null, queue: [] as IslandItem[], timer: 0, n: 0 });
  const play = useCallback((it: IslandItem | null) => {
    const q = isl.current;
    clearTimeout(q.timer);
    q.cur = it;
    dispatch({ t: "patch", p: { island: it } });
    if (it) q.timer = window.setTimeout(() => play(q.queue.shift() ?? null), it.hold);
  }, []);
  useEffect(() => () => clearTimeout(isl.current.timer), []);
  const trigger = useCallback(
    (p: IslandPayload) => {
      const pr = sRef.current.islandPrefs;
      if (!pr.enabled) return;
      if (p.kind === "charging" && !pr.charging) return;
      if ((p.kind === "wifi" || p.kind === "bt") && !pr.connectivity) return;
      if (p.kind === "hud" && !pr.hud) return;
      const q = isl.current;
      const it: IslandItem = { ...p, id: ++q.n, hold: p.kind === "hud" ? (p.hud === "focus" ? HOLD.focus : HOLD.hud) : HOLD[p.kind] };
      if (p.kind === "hud") {
        q.queue = q.queue.filter((x) => !(x.kind === "hud" && x.hud === p.hud));
        if (q.cur?.kind === "hud" && q.cur.hud === p.hud) return play({ ...it, id: q.cur.id });
        if (!q.cur || q.cur.kind === "charging") return play(it);
      }
      if (p.kind === "charging") q.queue = q.queue.filter((x) => x.kind !== "charging");
      if (!q.cur) return play(it);
      q.queue.push(it);
      if (q.queue.length > 4) q.queue.shift();
    },
    [play],
  );
  useEffect(() => {
    if (embedded) return;
    primaryTrigger = trigger;
    return () => {
      if (primaryTrigger === trigger) primaryTrigger = null;
    };
  }, [embedded, trigger]);
  const chargeNote = useCallback(() => {
    const e = sRef.current.effect;
    if (e !== "off") trigger({ kind: "charging", effect: e, level: BATTERY });
  }, [trigger]);

  useEffect(() => {
    if (wallpaper) dispatch({ t: "patch", p: { wallpaper } });
  }, [wallpaper]);

  useEffect(() => {
    if (embedded) return;
    const id = window.setTimeout(() => {
      const out: any = {};
      for (const k of PERSIST) out[k] = s[k];
      try {
        localStorage.setItem(KEY, JSON.stringify(out));
      } catch {
        /* storage may be blocked */
      }
    }, 250);
    return () => clearTimeout(id);
  }, [s, embedded]);

  const a = useMemo<Actions>(
    () => ({
      set: (p) => {
        dispatch({ t: "patch", p });
        const cur = sRef.current;
        if ("volume" in p || "muted" in p) {
          const muted = p.muted ?? cur.muted;
          trigger({ kind: "hud", hud: "volume", value: muted ? 0 : (p.volume ?? cur.volume), on: !muted });
        }
        if ("brightness" in p) trigger({ kind: "hud", hud: "brightness", value: p.brightness! });
        if ("dnd" in p) trigger({ kind: "hud", hud: "focus", value: p.dnd ? 100 : 0, on: !!p.dnd });
        if (p.charging === true && !cur.charging) later(chargeNote, 0);
      },
      setWallpaper: (id) => dispatch({ t: "patch", p: { wallpaper: id } }),
      setEffect: (e) => {
        dispatch({ t: "patch", p: { effect: e, effectNonce: sRef.current.effectNonce + 1 } });
        if (e !== "off") trigger({ kind: "charging", effect: e, level: BATTERY });
      },
      previewEffect: () => {
        dispatch({ t: "patch", p: { effectNonce: sRef.current.effectNonce + 1 } });
        chargeNote();
      },
      open: (app, page) => dispatch({ t: "open", app, page }),
      focus: (id) => dispatch({ t: "focus", id }),
      close: (id) => dispatch({ t: "close", id }),
      minimize: (id) => dispatch({ t: "min", id }),
      toggleMax: (id) => dispatch({ t: "max", id }),
      move: (id, x, y) => dispatch({ t: "move", id, x, y }),
      setData: (id, p) => dispatch({ t: "data", id, p }),
      taskbar: (p) => dispatch({ t: "taskbar", p }),
      toggleQs: (force) => dispatch({ t: "patch", p: { qsOpen: force ?? !sRef.current.qsOpen, qsPage: "main" } }),
      qsPage: (p) => dispatch({ t: "patch", p: { qsPage: p } }),
      peek: (id) => dispatch({ t: "patch", p: { peekId: id } }),
      wifiPower: (on) => {
        dispatch({ t: "wifi", p: { on, connected: on ? sRef.current.wifi.connected : null, connecting: null } });
        const known = sRef.current.wifi.connected;
        if (on && known) trigger({ kind: "wifi", ssid: known });
        if (on && !known) {
          const home = sRef.current.wifi.saved[0];
          if (home)
            later(() => {
              if (!sRef.current.wifi.on || sRef.current.wifi.connected) return;
              dispatch({ t: "wifi", p: { connected: home } });
              trigger({ kind: "wifi", ssid: home });
            }, 900);
        }
      },
      wifiScan: () => {
        dispatch({ t: "wifi", p: { scanning: true } });
        later(() => dispatch({ t: "wifi", p: { scanning: false } }), 1300);
      },
      wifiConnect: (ssid, password) =>
        new Promise<boolean>((resolve) => {
          const net = NETWORKS.find((n) => n.ssid === ssid);
          const saved = sRef.current.wifi.saved.includes(ssid);
          if (net?.secure && !saved && (password ?? "").length < 8) return resolve(false);
          dispatch({ t: "wifi", p: { connecting: ssid } });
          later(() => {
            const w = sRef.current.wifi;
            dispatch({ t: "wifi", p: { connecting: null, connected: ssid, saved: w.saved.includes(ssid) ? w.saved : [...w.saved, ssid] } });
            trigger({ kind: "wifi", ssid });
            resolve(true);
          }, 1400);
        }),
      wifiDisconnect: () => dispatch({ t: "wifi", p: { connected: null } }),
      btPower: (on) => dispatch({ t: "bt", p: { on, connected: on ? sRef.current.bt.connected : [], connecting: null } }),
      btToggle: (id) => {
        const b = sRef.current.bt;
        if (!b.on) return;
        const dev = b.devices.find((d) => d.id === id);
        if (b.connected.includes(id)) {
          dispatch({ t: "bt", p: { connected: b.connected.filter((x) => x !== id) } });
          if (dev) trigger({ kind: "bt", name: dev.name, device: dev.kind, connected: false, battery: dev.battery });
          return;
        }
        dispatch({ t: "bt", p: { connecting: id } });
        later(() => {
          const cur = sRef.current.bt;
          dispatch({ t: "bt", p: { connecting: null, connected: [...cur.connected.filter((x) => x !== id), id] } });
          if (dev) trigger({ kind: "bt", name: dev.name, device: dev.kind, connected: true, battery: dev.battery });
        }, 1100);
      },
      btScan: () => {
        dispatch({ t: "bt", p: { scanning: true } });
        later(() => {
          if (!sRef.current.bt.devices.some((d) => d.id === DISCOVERABLE.id)) dispatch({ t: "btAdd", d: DISCOVERABLE });
          else dispatch({ t: "bt", p: { scanning: false } });
        }, 2000);
      },
      setAirplane: (on) => {
        dispatch({ t: "patch", p: { airplane: on } });
        if (on) {
          dispatch({ t: "wifi", p: { on: false, connected: null, connecting: null } });
          dispatch({ t: "bt", p: { on: false, connected: [], connecting: null } });
        }
      },
      triggerIslandNotification: trigger,
      dismissIsland: () => {
        isl.current.queue = [];
        play(null);
      },
      resetAll: () => {
        try {
          localStorage.removeItem(KEY);
        } catch {
          /* ignore */
        }
        const base = initialState({ wallpaper });
        dispatch({ t: "patch", p: { ...base, windows: sRef.current.windows, topZ: sRef.current.topZ, uid: sRef.current.uid, focusId: sRef.current.focusId, qsOpen: false } });
      },
    }),
    [later, wallpaper, trigger, play, chargeNote],
  );

  const value = useMemo(() => ({ s, a, embedded }), [s, a, embedded]);
  return <OSCtx.Provider value={value}>{children}</OSCtx.Provider>;
}
