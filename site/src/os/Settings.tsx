import { useMemo, useRef, useState } from "react";
import { AppGlyph } from "./apps";
import { BATTERY, EFFECTS, NETWORKS, WALLPAPERS, WP_BY_ID, WP_FILTERS, type EffectId, type WpCat } from "./data";
import { EdgeEffect } from "./Effects";
import { Ico, SignalBars, Spinner } from "./Icons";
import { LiquidSlider } from "./LiquidSlider";
import { WallpaperLayer } from "./Live";
import { QuickSettings } from "./QuickSettings";
import { ScaledStage } from "./Stage";
import { VERSION } from "../site/release";
import { clearPaletteCache, storedPaletteCount, useWallpaperPalette } from "./palette";
import { useOS, type SettingsPage } from "./store";
import { Group, Pill, Row, Segmented, Switch, cx } from "./ui";

const NAV: { id: SettingsPage; label: string; icon: string; group: string; kw: string }[] = [
  { id: "personalization", label: "Personalization", icon: "palette", group: "Personalize", kw: "wallpaper live sakura shinkai ghibli kyoto zen tint chameleon glass theme color taskbar dock preview peek close" },
  { id: "island", label: "Dynamic Island", icon: "sparkles", group: "Personalize", kw: "island notification hud volume brightness focus media shelf hover" },
  { id: "network", label: "Network & Wi-Fi", icon: "wifi", group: "Connectivity", kw: "wifi wi-fi network ssid internet router password" },
  { id: "bluetooth", label: "Bluetooth", icon: "bluetooth", group: "Connectivity", kw: "bluetooth headphones airpods keyboard mouse pair device controller" },
  { id: "charging", label: "Charging & Glow Edge", icon: "bolt", group: "System", kw: "battery charging effect glow edge aurora pulse prism power" },
  { id: "performance", label: "Performance & System", icon: "cpu", group: "System", kw: "eco low power battery saver cache pause display brightness night light scale volume about version reset export" },
];

export function MiniMonitor({ className }: { className?: string }) {
  const { s } = useOS();
  const ref = useRef<HTMLDivElement>(null);
  const pal = useWallpaperPalette(s.wallpaper, ref, { chameleon: s.chameleon, glass: s.glassStrength });
  return (
    <ScaledStage className={cx("rounded-xl border border-white/10 bg-black shadow-[0_20px_50px_-20px_rgba(0,0,0,.8)]", className)}>
      <div ref={ref} className="wp-root absolute inset-0">
        <WallpaperLayer id={s.wallpaper} palette={pal} paused={s.ecoMode} />
        <EdgeEffect id={s.effect} charging nonce={0} />
        <div className="glass-dock absolute inset-x-0 bottom-0 flex h-14 items-center justify-center gap-2 pl-[132px]">
          {(["browser", "terminal", "notes", "settings"] as const).map((a) => <AppGlyph key={a} app={a} size={18} />)}
        </div>
        <div className="pointer-events-none absolute bottom-[68px] right-3" inert><QuickSettings inline /></div>
      </div>
    </ScaledStage>
  );
}

function Palette() {
  const { s } = useOS();
  const p = useWallpaperPalette(s.wallpaper, useRef<HTMLDivElement>(null), { chameleon: s.chameleon, glass: s.glassStrength });
  const chips: [string, number[]][] = [["Surface tint", p.tint], ["Accent", p.accent], ["Glow", p.glow]];
  return (
    <div className="flex items-center gap-3">
      {chips.map(([n, c]) => (
        <span key={n} className="flex items-center gap-1.5 text-[11.5px] text-white/60" title={`rgb(${c.join(", ")})`}>
          <span className="h-5 w-5 rounded-full border border-white/25" style={{ background: `rgb(${c.join(",")})` }} />
          {n}
        </span>
      ))}
    </div>
  );
}

function EffectList() {
  const { s, a } = useOS();
  return (
    <Group title="Ambient edge effect">
      {EFFECTS.map((e) => (
        <button key={e.id} role="radio" aria-checked={s.effect === e.id} onClick={() => a.setEffect(e.id as EffectId)} className="flex min-h-[52px] w-full items-center gap-3 px-4 py-2 text-left transition-colors hover:bg-white/[0.04]">
          <span className="min-w-0 flex-1">
            <span className="flex items-center gap-2 text-[13.5px] font-medium">{e.name}{e.tag && <Pill tone="accent">{e.tag}</Pill>}</span>
            <span className="block text-[12px] leading-4 text-white/50">{e.blurb}</span>
          </span>
          <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full border" style={s.effect === e.id ? { background: "rgb(var(--wp-accent-rgb))", borderColor: "transparent", color: "var(--wp-on-accent)" } : { borderColor: "rgba(255,255,255,.25)" }}>
            {s.effect === e.id && <Ico n="check" size={12} sw={3} />}
          </span>
        </button>
      ))}
      <Row title="Preview" desc={s.charging ? "Effect is playing now because the battery is charging." : "Plays for four seconds while on battery."}>
        <button onClick={a.previewEffect} className="h-8 rounded-lg bg-white/10 px-3.5 text-[12.5px] font-medium hover:bg-white/15">Play preview</button>
      </Row>
    </Group>
  );
}

function Personalization() {
  const { s, a } = useOS();
  const [f, setF] = useState<"all" | WpCat>("all");
  const list = WALLPAPERS.filter((w) => f === "all" || w.cat === f);
  return (
    <>
      <MiniMonitor className="mb-3" />
      <div className="mb-6 flex items-center justify-between gap-3 px-1">
        <div className="min-w-0">
          <div className="truncate text-[14px] font-semibold">{WP_BY_ID[s.wallpaper]?.name}</div>
          <div className="truncate text-[12px] text-white/50">{WP_BY_ID[s.wallpaper]?.blurb}</div>
        </div>
        <Palette />
      </div>
      <h3 className="mb-2 px-1 text-[11.5px] font-semibold uppercase tracking-[0.08em] text-white/45">Wallpapers</h3>
      <div className="mb-3 flex flex-wrap gap-1.5" role="tablist" aria-label="Wallpaper category">
        {WP_FILTERS.map((x) => (
          <button key={x.id} role="tab" aria-selected={f === x.id} onClick={() => setF(x.id)} className={cx("h-8 rounded-full px-3.5 text-[12.5px] font-medium transition-colors", f === x.id ? "text-[var(--wp-on-accent)]" : "bg-white/[0.07] text-white/70 hover:bg-white/12")} style={f === x.id ? { background: "rgb(var(--wp-accent-rgb))" } : undefined}>
            {x.label}
          </button>
        ))}
      </div>
      <div className="mb-7 grid grid-cols-3 gap-2.5">
        {list.map((w) => {
          const on = s.wallpaper === w.id;
          return (
            <button key={w.id} aria-pressed={on} onClick={() => a.setWallpaper(w.id)} className="group relative aspect-[16/10] overflow-hidden rounded-xl text-left outline-offset-2 transition-transform duration-200 hover:scale-[1.02] active:scale-[.99]" style={{ boxShadow: on ? "0 0 0 2px rgb(var(--wp-accent-rgb))" : "0 0 0 1px rgba(255,255,255,.1)" }}>
              {w.img ? <img src={w.img} alt="" loading="lazy" className="h-full w-full object-cover" /> : <div className="h-full w-full" style={{ background: w.css }} />}
              <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/85 to-transparent px-2.5 pb-2 pt-6 text-[12px] font-medium leading-4">{w.name}</div>
              {w.live && <span className="absolute left-2 top-2"><Pill tone="live">Live</Pill></span>}
              {on && <span className="absolute right-2 top-2 flex h-5 w-5 items-center justify-center rounded-full" style={{ background: "rgb(var(--wp-accent-rgb))", color: "var(--wp-on-accent)" }}><Ico n="check" size={12} sw={3} /></span>}
            </button>
          );
        })}
      </div>
      <Group title="Chameleon tinting">
        <Row title="Tint surfaces from wallpaper" desc="Quick settings, dock and flyouts take their colour from the picture."><Switch on={s.chameleon} onChange={(v) => a.set({ chameleon: v })} label="Chameleon tinting" /></Row>
        <Row title="Glass intensity" desc="How much of the wallpaper colour reaches the glass."><Segmented label="Glass intensity" value={s.glassStrength} onChange={(v) => a.set({ glassStrength: v })} options={[{ id: "subtle", label: "Subtle" }, { id: "balanced", label: "Balanced" }, { id: "vivid", label: "Vivid" }]} /></Row>
      </Group>
      <MultitaskingPage />
    </>
  );
}

function NetworkPage() {
  const { s, a } = useOS();
  const w = s.wifi;
  const [sel, setSel] = useState<string | null>(null);
  const [pw, setPw] = useState("");
  const [err, setErr] = useState(false);
  const go = async (ssid: string, p?: string) => { const ok = await a.wifiConnect(ssid, p); if (ok) { setSel(null); setPw(""); setErr(false); } else setErr(true); };
  return (
    <>
      <Group title="Wi-Fi">
        <Row title="Wi-Fi" desc="Shared live with the quick settings panel." icon="wifi"><Switch on={w.on} onChange={a.wifiPower} label="Wi-Fi" /></Row>
        <Row title={w.connected ?? "Not connected"} desc={w.connected ? `${NETWORKS.find((n) => n.ssid === w.connected)?.band} · ${NETWORKS.find((n) => n.ssid === w.connected)?.std}` : "Pick a network below"}>
          {w.connected && <button onClick={a.wifiDisconnect} className="h-8 rounded-lg bg-white/10 px-3.5 text-[12.5px] font-medium hover:bg-white/15">Disconnect</button>}
          <button onClick={a.wifiScan} disabled={!w.on} aria-label="Scan" className="flex h-8 w-8 items-center justify-center rounded-lg bg-white/10 hover:bg-white/15 disabled:opacity-40">{w.scanning ? <Spinner /> : <Ico n="refresh" size={15} />}</button>
        </Row>
      </Group>
      {w.on && (
        <Group title="Available networks">
          {NETWORKS.filter((n) => n.ssid !== w.connected).map((n) => (
            <div key={n.ssid}>
              <div className="flex min-h-[52px] items-center gap-3 px-4 py-2">
                <SignalBars level={n.signal} className="text-white/80" />
                <div className="min-w-0 flex-1">
                  <div className="text-[13.5px] font-medium">{n.ssid}</div>
                  <div className="text-[12px] text-white/50">{w.saved.includes(n.ssid) ? "Saved" : n.secure ? "Secured" : "Open"} · {n.band} · {n.std}</div>
                </div>
                {n.secure && <Ico n="lock" size={14} className="text-white/40" />}
                <button disabled={!!w.connecting} onClick={() => (n.secure && !w.saved.includes(n.ssid) ? setSel(sel === n.ssid ? null : n.ssid) : go(n.ssid))} className="flex h-8 min-w-[84px] items-center justify-center rounded-lg bg-white/10 px-3.5 text-[12.5px] font-medium hover:bg-white/15 disabled:opacity-60">
                  {w.connecting === n.ssid ? <Spinner size={14} /> : "Connect"}
                </button>
              </div>
              {sel === n.ssid && (
                <form onSubmit={(e) => { e.preventDefault(); go(n.ssid, pw); }} className="flex items-center gap-2 px-4 pb-3">
                  <input autoFocus type="password" value={pw} onChange={(e) => { setPw(e.target.value); setErr(false); }} placeholder="Network password" aria-label="Network password" className="h-9 flex-1 rounded-lg border border-white/12 bg-black/30 px-3 text-[13px] outline-none focus:border-[rgba(var(--wp-accent-rgb),.7)]" />
                  <button className="h-9 rounded-lg px-4 text-[12.5px] font-semibold text-[var(--wp-on-accent)]" style={{ background: "rgb(var(--wp-accent-rgb))" }}>Join</button>
                  {err && <span role="alert" className="text-[12px] text-rose-300">8+ characters</span>}
                </form>
              )}
            </div>
          ))}
        </Group>
      )}
    </>
  );
}

function BluetoothPage() {
  const { s, a } = useOS();
  const b = s.bt;
  return (
    <>
      <Group title="Bluetooth">
        <Row title="Bluetooth" desc="Shared live with the quick settings panel." icon="bluetooth"><Switch on={b.on} onChange={a.btPower} label="Bluetooth" /></Row>
        <Row title="Add a device" desc="Put the device in pairing mode, then scan."><button onClick={a.btScan} disabled={!b.on} className="flex h-8 min-w-[84px] items-center justify-center gap-1.5 rounded-lg bg-white/10 px-3.5 text-[12.5px] font-medium hover:bg-white/15 disabled:opacity-40">{b.scanning ? <><Spinner size={13} /> Scanning</> : "Scan"}</button></Row>
      </Group>
      {b.on && (
        <Group title="Devices">
          {b.devices.map((d) => {
            const on = b.connected.includes(d.id);
            return (
              <Row key={d.id} title={d.name} desc={b.connecting === d.id ? "Connecting…" : on ? `Connected · ${d.battery}% battery` : "Paired"} icon={({ headphones: "headphones", mouse: "mouse", keyboard: "keyboard", controller: "gamepad", phone: "phone", earbuds: "earbuds" } as const)[d.kind]}>
                <button disabled={b.connecting === d.id} onClick={() => a.btToggle(d.id)} className="flex h-8 min-w-[92px] items-center justify-center rounded-lg px-3.5 text-[12.5px] font-medium disabled:opacity-60" style={on ? { background: "rgba(255,255,255,.1)" } : { background: "rgb(var(--wp-accent-rgb))", color: "var(--wp-on-accent)" }}>
                  {b.connecting === d.id ? <Spinner size={14} /> : on ? "Disconnect" : "Connect"}
                </button>
              </Row>
            );
          })}
        </Group>
      )}
    </>
  );
}

function DisplayPage() {
  const { s, a } = useOS();
  const out = s.bt.on && s.bt.connected.includes("xm5") ? "Sony WH-1000XM5" : s.bt.connected.includes("airpods") ? "AirPods Pro" : "Speakers";
  return (
    <>
      <Group title="Display">
        <Row title="Brightness" desc="Same control as quick settings."><div className="w-[280px]"><LiquidSlider label="Brightness" icon="sun" min={5} value={s.brightness} onChange={(v) => a.set({ brightness: v })} /></div></Row>
        <Row title="Night light" desc="Warmer colours after sunset."><Switch on={s.nightLight} onChange={(v) => a.set({ nightLight: v })} label="Night light" /></Row>
        <Row title="Scale" desc="Size of text, apps and the dock."><Segmented label="Scale" value={String(s.scale)} onChange={(v) => a.set({ scale: Number(v) })} options={[{ id: "100", label: "100%" }, { id: "125", label: "125%" }, { id: "150", label: "150%" }]} /></Row>
      </Group>
      <Group title="Sound">
        <Row title="Output device" desc="Follows the connected Bluetooth audio device."><span className="text-[12.5px] text-white/70">{out}</span></Row>
        <Row title="Volume" desc={s.muted ? "Muted" : undefined}><div className="w-[280px]"><LiquidSlider label="Volume" icon={s.muted || s.volume === 0 ? "vol0" : "vol2"} value={s.muted ? 0 : s.volume} dim={s.muted} onIconClick={() => a.set({ muted: !s.muted })} onChange={(v) => a.set({ volume: v, muted: false })} /></div></Row>
      </Group>
    </>
  );
}

function MultitaskingPage() {
  const { s, a } = useOS();
  const t = s.taskbar;
  return (
    <>
      <Group title="Window previews">
        <Row title="Show previews on hover" desc="Every open window of an app, side by side, with a live thumbnail."><Switch on={t.previews} onChange={(v) => a.taskbar({ previews: v })} label="Show previews on hover" /></Row>
        <Row title="Peek at a window" desc="Hovering a preview dims the rest of the desktop."><Switch on={t.peek} onChange={(v) => a.taskbar({ peek: v })} label="Peek" disabled={!t.previews} /></Row>
        <Row title="Close from a preview" desc="Use × on a card, or middle-click it. Focus stays where it is."><Pill tone="accent">Always on</Pill></Row>
      </Group>
      <Group title="Taskbar">
        <Row title="Alignment"><Segmented label="Alignment" value={t.align} onChange={(v) => a.taskbar({ align: v })} options={[{ id: "center", label: "Center" }, { id: "left", label: "Left" }]} /></Row>
        <Row title="App names" desc="Show a label next to each icon."><Switch on={t.labels} onChange={(v) => a.taskbar({ labels: v })} label="App names" /></Row>
        <Row title="Transparency" desc="Opacity of the dock glass."><div className="w-[280px]"><LiquidSlider label="Transparency" icon="layers" value={t.transparency} onChange={(v) => a.taskbar({ transparency: v })} /></div></Row>
      </Group>
    </>
  );
}

function BatteryPage() {
  const { s, a } = useOS();
  return (
    <>
      <MiniMonitor className="mb-6" />
      <Group title="Power">
        <Row title="Plugged in" desc="Simulates the charger. The ambient effect plays while charging." icon="bolt"><Switch on={s.charging} onChange={(v) => a.set({ charging: v })} label="Plugged in" /></Row>
        <Row title="Battery level" desc="Reported by the shell."><span className="tnum text-[13px] text-white/80">{BATTERY}%</span></Row>
      </Group>
      <EffectList />
    </>
  );
}

function IslandPage() {
  const { s, a } = useOS();
  const p = s.islandPrefs;
  const set = (k: keyof typeof p) => (v: boolean) => a.set({ islandPrefs: { ...p, [k]: v } });
  const test = (label: string, fn: () => void) => (
    <button disabled={!p.enabled} onClick={fn} className="h-8 rounded-lg bg-white/10 px-3.5 text-[12.5px] font-medium hover:bg-white/15 disabled:opacity-40">{label}</button>
  );
  return (
    <>
      <Group title="Dynamic Island">
        <Row title="Show the island" desc="A small pill at the top of the screen. It opens for charging, Wi-Fi, Bluetooth and sliders."><Switch on={p.enabled} onChange={set("enabled")} label="Show the island" /></Row>
        <Row title="Expand on hover" desc="Music and a drop shelf. Click the island to keep it open."><Switch on={p.hover} onChange={set("hover")} label="Expand on hover" disabled={!p.enabled} /></Row>
      </Group>
      <Group title="Show notifications for">
        <Row title="Charging" desc="Plays the active charging effect around the island." icon="bolt"><Switch on={p.charging} onChange={set("charging")} label="Charging" disabled={!p.enabled} /></Row>
        <Row title="Wi-Fi and Bluetooth" desc="Network joins, device connects and disconnects." icon="wifi"><Switch on={p.connectivity} onChange={set("connectivity")} label="Wi-Fi and Bluetooth" disabled={!p.enabled} /></Row>
        <Row title="Volume, brightness and focus" desc="A thin bar instead of a system pop-up." icon="vol2"><Switch on={p.hud} onChange={set("hud")} label="Volume, brightness and focus" disabled={!p.enabled} /></Row>
      </Group>
      <Group title="Try it">
        <Row title="Charging">{test("Play", a.previewEffect)}</Row>
        <Row title="Wi-Fi">{test("Play", () => a.triggerIslandNotification({ kind: "wifi", ssid: s.wifi.connected ?? "Home_5G_Ultra" }))}</Row>
        <Row title="Bluetooth">{test("Play", () => a.triggerIslandNotification({ kind: "bt", name: "AirPods Pro", device: "earbuds", connected: true, battery: 92 }))}</Row>
        <Row title="Volume">{test("Play", () => a.triggerIslandNotification({ kind: "hud", hud: "volume", value: s.muted ? 0 : s.volume, on: !s.muted }))}</Row>
      </Group>
    </>
  );
}

function PerformancePage() {
  const { s, a } = useOS();
  const [n, setN] = useState(storedPaletteCount);
  return (
    <>
      <Group title="Power">
        <Row title="Low power mode" desc="Stops live wallpaper animation and island effects. The still picture stays." icon="battery"><Switch on={s.ecoMode} onChange={(v) => a.set({ ecoMode: v })} label="Low power mode" /></Row>
        <Row title="Pause when hidden" desc="Live wallpapers stop drawing while this tab or window is hidden or off screen."><Pill tone="accent">Always on</Pill></Row>
        <Row title="Wallpaper state" desc={s.ecoMode ? "Paused by low power mode." : "Running when visible."}><span className="text-[12.5px] text-white/65">{s.ecoMode ? "Paused" : "Live"}</span></Row>
      </Group>
      <Group title="Theme cache">
        <Row title="Saved palettes" desc="Colours read from each wallpaper are kept on this device, so switching themes applies them at once."><span className="tnum text-[12.5px] text-white/65">{n} of {WALLPAPERS.length}</span></Row>
        <Row title="Clear cache"><button onClick={() => { clearPaletteCache(); setN(0); }} className="h-8 rounded-lg bg-white/10 px-3.5 text-[12.5px] font-medium hover:bg-white/15">Clear</button></Row>
      </Group>
      <DisplayPage />
      <SystemPage />
    </>
  );
}

function SystemPage() {
  const { s, a } = useOS();
  const [armed, setArmed] = useState(false);
  const spec: [string, string][] = [["Version", VERSION], ["Shell", "Dock, menu bar, island"], ["Runtime", "Native Rust, no web view"], ["Idle memory", "24 MB"], ["Platforms", "Windows 10/11 · x64, ARM64"], ["Graphics", "DirectComposition + Direct2D"]];
  const exp = () => {
    const blob = new Blob([JSON.stringify({ wallpaper: s.wallpaper, effect: s.effect, chameleon: s.chameleon, glassStrength: s.glassStrength, brightness: s.brightness, volume: s.volume, taskbar: s.taskbar }, null, 2)], { type: "application/json" });
    const u = URL.createObjectURL(blob);
    Object.assign(document.createElement("a"), { href: u, download: "whirlpool-settings.json" }).click();
    URL.revokeObjectURL(u);
  };
  return (
    <>
      <div className="mb-6 flex items-center gap-4 rounded-xl border border-white/[0.08] bg-white/[0.04] p-4">
        <span className="flex h-14 w-14 items-center justify-center rounded-2xl text-[var(--wp-on-accent)]" style={{ background: "linear-gradient(160deg, rgb(var(--wp-accent-rgb)), rgba(var(--wp-accent-rgb),.6))", boxShadow: "inset 0 1px 0 rgba(255,255,255,.5)" }}><Ico n="sparkles" size={26} /></span>
        <div><div className="text-[17px] font-semibold">Whirlpool</div><div className="font-mono text-[12px] tabular-nums text-white/55">{VERSION} · web workspace preview</div></div>
      </div>
      <Group title="Hardware and software">{spec.map(([k, v]) => <Row key={k} title={k}><span className="text-[12.5px] text-white/65">{v}</span></Row>)}</Group>
      <Group title="Data">
        <Row title="Export settings" desc="Download your choices as JSON."><button onClick={exp} className="h-8 rounded-lg bg-white/10 px-3.5 text-[12.5px] font-medium hover:bg-white/15">Export</button></Row>
        <Row title="Reset to defaults" desc="Glow Edge, Sakura Serenity, default sliders."><button onClick={() => { if (armed) { a.resetAll(); setArmed(false); } else { setArmed(true); setTimeout(() => setArmed(false), 3000); } }} className={cx("h-8 rounded-lg px-3.5 text-[12.5px] font-medium", armed ? "bg-rose-500 text-white" : "bg-white/10 hover:bg-white/15")}>{armed ? "Click again to confirm" : "Reset"}</button></Row>
      </Group>
      <p className="px-1 text-[12px] leading-5 text-white/40">This workspace is a browser simulation of Whirlpool's shell for evaluating design. The Windows build is a separate native program.</p>
    </>
  );
}

export function SettingsApp() {
  const { s, a } = useOS();
  const [q, setQ] = useState("");
  const items = useMemo(() => NAV.filter((n) => !q.trim() || (n.label + " " + n.kw).toLowerCase().includes(q.trim().toLowerCase())), [q]);
  const groups = [...new Set(items.map((i) => i.group))];
  const cur = NAV.find((n) => n.id === s.settingsPage)!;
  const page = { personalization: <Personalization />, island: <IslandPage />, network: <NetworkPage />, bluetooth: <BluetoothPage />, charging: <BatteryPage />, performance: <PerformancePage /> }[cur.id];
  return (
    <div className="wp-settings flex h-full text-white">
      <aside className="mica flex w-60 shrink-0 flex-col border-r border-white/[0.08] p-3">
        <label className="relative mb-3 block">
          <Ico n="search" size={15} className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-white/45" />
          <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search settings..." aria-label="Search settings" className="h-9 w-full rounded-lg border border-white/10 bg-black/25 pl-8 pr-2 text-[13px] outline-none placeholder:text-white/40 focus:border-[rgba(var(--wp-accent-rgb),.6)]" />
        </label>
        <nav className="thin-scroll min-h-0 flex-1 overflow-y-auto" aria-label="Settings sections">
          {groups.map((g) => (
            <div key={g} className="mb-3">
              <div className="mb-1 px-2.5 text-[10.5px] font-semibold uppercase tracking-[0.1em] text-white/35">{g}</div>
              {items.filter((i) => i.group === g).map((i) => {
                const on = i.id === cur.id;
                return (
                  <button key={i.id} aria-current={on ? "page" : undefined} onClick={() => a.set({ settingsPage: i.id })} className={cx("mb-0.5 flex h-9 w-full items-center gap-2.5 rounded-lg px-2.5 text-left text-[13px] transition-colors", on ? "font-medium text-white" : "text-white/70 hover:bg-white/[0.06] hover:text-white")} style={on ? { background: "rgba(var(--wp-accent-rgb),.2)", boxShadow: "inset 0 0 0 1px rgba(var(--wp-accent-rgb),.3)" } : undefined}>
                    <Ico n={i.icon} size={16} className={on ? "text-[rgb(var(--wp-accent-rgb))]" : ""} />
                    <span className="truncate">{i.label}</span>
                  </button>
                );
              })}
            </div>
          ))}
          {!items.length && <p className="px-2.5 py-6 text-center text-[12.5px] text-white/45">No settings match “{q}”.</p>}
        </nav>
      </aside>
      <main className="thin-scroll min-w-0 flex-1 overflow-y-auto bg-[#0e1016]/60">
        <header className="sticky top-0 z-10 flex h-12 items-center gap-2 border-b border-white/[0.06] bg-[#0e1016]/80 px-8 text-[13px] backdrop-blur-xl">
          <span className="text-white/45">Settings</span>
          <Ico n="chevR" size={13} className="text-white/30" />
          <span className="font-medium">{cur.label}</span>
        </header>
        <div className="mx-auto max-w-3xl px-8 py-6">{page}</div>
      </main>
    </div>
  );
}
