import { useEffect, useRef, useState } from "react";
import { BATTERY, BT_DEVICES, DISCOVERABLE, EFFECTS, NETWORKS, type BtDevice, type BtKind } from "./data";
import { Ico, SignalBars, Spinner } from "./Icons";
import { LiquidSlider } from "./LiquidSlider";
import { useOS } from "./store";
import { IconBtn, Pill, Switch, cx } from "./ui";

const KIND_ICON: Record<BtKind, string> = { headphones: "headphones", mouse: "mouse", keyboard: "keyboard", controller: "gamepad", phone: "phone", earbuds: "earbuds" };

function Tile({
  icon, title, sub, on, onToggle, onMore, moreLabel, busy,
}: { icon: string; title: string; sub: string; on: boolean; onToggle: () => void; onMore?: () => void; moreLabel?: string; busy?: boolean }) {
  const base = on ? "text-[var(--wp-on-accent)]" : "text-white/90";
  const bg = on
    ? { background: "linear-gradient(180deg, rgba(var(--wp-accent-rgb),1), rgba(var(--wp-accent-rgb),.82))", boxShadow: "inset 0 1px 0 rgba(255,255,255,.45), 0 8px 22px -8px rgba(var(--wp-accent-rgb),.6)" }
    : { background: "rgba(255,255,255,.07)", boxShadow: "inset 0 1px 0 rgba(255,255,255,.08), 0 0 0 1px rgba(255,255,255,.06)" };
  return (
    <div className={cx("flex h-14 overflow-hidden rounded-2xl transition-[background,box-shadow] duration-300", base)} style={bg}>
      <button
        type="button"
        aria-pressed={on}
        onClick={onToggle}
        className={cx("flex min-w-0 flex-1 items-center gap-2.5 pl-3 pr-1 text-left transition-colors", on ? "hover:bg-black/5" : "hover:bg-white/[0.06]")}
      >
        <span className={cx("flex h-8 w-8 shrink-0 items-center justify-center rounded-full", on ? "bg-black/12" : "bg-white/8")}>{busy ? <Spinner size={16} /> : <Ico n={icon} size={17} />}</span>
        <span className="min-w-0">
          <span className="block truncate text-[13px] font-semibold leading-4">{title}</span>
          <span className={cx("block truncate text-[11.5px] leading-4", on ? "opacity-70" : "text-white/50")}>{sub}</span>
        </span>
      </button>
      {onMore && (
        <button
          type="button"
          aria-label={moreLabel}
          onClick={onMore}
          className={cx("flex w-9 shrink-0 items-center justify-center border-l transition-colors", on ? "border-black/15 hover:bg-black/10" : "border-white/10 hover:bg-white/10")}
        >
          <Ico n="chevR" size={16} sw={2.2} />
        </button>
      )}
    </div>
  );
}

function SubHeader({ title, onBack, children }: { title: string; onBack: () => void; children: React.ReactNode }) {
  return (
    <div className="flex h-[52px] shrink-0 items-center gap-1 border-b border-white/[0.08] px-2.5">
      <button onClick={onBack} className="flex h-8 items-center gap-0.5 rounded-lg pl-1 pr-2.5 text-[13px] font-medium text-white/80 transition-colors hover:bg-white/10 hover:text-white">
        <Ico n="chevL" size={17} sw={2.2} /> Back
      </button>
      <h2 className="flex-1 text-center text-[14px] font-semibold">{title}</h2>
      <div className="flex min-w-[96px] items-center justify-end gap-1.5">{children}</div>
    </div>
  );
}

function WifiPage() {
  const { s, a } = useOS();
  const [sel, setSel] = useState<string | null>(null);
  const [pw, setPw] = useState("");
  const [err, setErr] = useState("");
  const w = s.wifi;
  const conn = NETWORKS.find((n) => n.ssid === w.connected);
  const others = NETWORKS.filter((n) => n.ssid !== w.connected).sort((p, q) => Number(w.saved.includes(q.ssid)) - Number(w.saved.includes(p.ssid)) || q.signal - p.signal);

  const go = async (ssid: string, password?: string) => {
    const ok = await a.wifiConnect(ssid, password);
    if (ok) { setSel(null); setPw(""); setErr(""); } else setErr("Passwords need at least 8 characters.");
  };
  const pick = (n: (typeof NETWORKS)[number]) => {
    if (w.connecting) return;
    if (n.secure && !w.saved.includes(n.ssid)) { setSel(sel === n.ssid ? null : n.ssid); setPw(""); setErr(""); } else go(n.ssid);
  };

  return (
    <div className="flex h-full flex-col">
      <SubHeader title="Wi-Fi" onBack={() => a.qsPage("main")}>
        <IconBtn n="refresh" label="Scan for networks" onClick={a.wifiScan} className={w.scanning ? "text-white [&_svg]:animate-spin" : ""} />
        <Switch on={w.on} onChange={a.wifiPower} label="Wi-Fi" />
      </SubHeader>
      <div className="thin-scroll min-h-0 flex-1 overflow-y-auto px-3 py-3">
        {!w.on ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 text-center text-white/50">
            <Ico n="wifiOff" size={30} />
            <p className="text-[13px]">Wi-Fi is off</p>
            <button onClick={() => a.wifiPower(true)} className="mt-1 h-8 rounded-lg bg-white/10 px-3.5 text-[12.5px] font-medium text-white hover:bg-white/15">Turn on</button>
          </div>
        ) : (
          <>
            {conn && (
              <div className="row-in mb-4 rounded-2xl p-3" style={{ background: "rgba(var(--wp-accent-rgb),.16)", boxShadow: "inset 0 0 0 1px rgba(var(--wp-accent-rgb),.38), inset 0 1px 0 rgba(255,255,255,.12)" }}>
                <div className="flex items-center gap-3">
                  <SignalBars level={conn.signal} className="text-[rgb(var(--wp-accent-rgb))]" />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[13.5px] font-semibold">{conn.ssid}</div>
                    <div className="text-[11.5px] text-white/55">Connected, secured</div>
                  </div>
                  <button onClick={a.wifiDisconnect} className="h-8 rounded-lg bg-white/10 px-3 text-[12.5px] font-medium hover:bg-white/15">Disconnect</button>
                </div>
                <div className="mt-2.5 flex gap-1.5 pl-[30px]">
                  <Pill tone="accent">{conn.band}</Pill>
                  <Pill tone="accent">{conn.std}</Pill>
                  <Pill>866 Mbps</Pill>
                </div>
              </div>
            )}
            <div className="mb-1.5 flex items-center justify-between px-1 text-[11px] font-semibold uppercase tracking-[0.08em] text-white/45">
              <span>Available networks</span>
              {w.scanning && <span className="flex items-center gap-1.5 normal-case tracking-normal"><Spinner size={11} /> Scanning</span>}
            </div>
            <ul className={cx("space-y-1 transition-opacity", w.scanning && "opacity-50")}>
              {others.map((n, i) => {
                const open = sel === n.ssid;
                const busy = w.connecting === n.ssid;
                return (
                  <li key={n.ssid} className="row-in overflow-hidden rounded-xl bg-white/[0.05]" style={{ animationDelay: `${i * 35}ms` }}>
                    <button onClick={() => pick(n)} aria-expanded={n.secure ? open : undefined} className="flex h-[52px] w-full items-center gap-3 px-3 text-left transition-colors hover:bg-white/[0.06]">
                      <SignalBars level={n.signal} className="text-white/80" />
                      <span className="min-w-0 flex-1">
                        <span className="block truncate text-[13px] font-medium">{n.ssid}</span>
                        <span className="block text-[11.5px] text-white/45">{busy ? "Connecting…" : w.saved.includes(n.ssid) ? `Saved · ${n.band}` : n.secure ? `Secured · ${n.band}` : `Open · ${n.band}`}</span>
                      </span>
                      {busy ? <Spinner /> : n.secure ? <Ico n="lock" size={14} className="text-white/45" /> : <span className="text-[11px] text-amber-300/80">Open</span>}
                    </button>
                    {open && (
                      <form onSubmit={(e) => { e.preventDefault(); go(n.ssid, pw); }} className="flex items-center gap-2 px-3 pb-3">
                        <input
                          autoFocus
                          type="password"
                          value={pw}
                          onChange={(e) => { setPw(e.target.value); setErr(""); }}
                          placeholder="Network password"
                          aria-label={`Password for ${n.ssid}`}
                          aria-invalid={!!err}
                          className="h-9 min-w-0 flex-1 rounded-lg border border-white/12 bg-black/30 px-3 text-[13px] outline-none placeholder:text-white/35 focus:border-[rgba(var(--wp-accent-rgb),.7)]"
                        />
                        <button type="submit" disabled={!!w.connecting} className="h-9 rounded-lg px-3.5 text-[12.5px] font-semibold text-[var(--wp-on-accent)] disabled:opacity-50" style={{ background: "rgb(var(--wp-accent-rgb))" }}>Connect</button>
                      </form>
                    )}
                    {open && err && <p role="alert" className="px-3 pb-2.5 text-[11.5px] text-rose-300">{err}</p>}
                  </li>
                );
              })}
            </ul>
          </>
        )}
      </div>
      <button onClick={() => a.open("settings", "network")} className="flex h-11 shrink-0 items-center justify-center gap-1.5 border-t border-white/[0.08] text-[12.5px] text-white/65 transition-colors hover:bg-white/[0.05] hover:text-white">
        More Wi-Fi settings in Whirlpool Settings <Ico n="ext" size={13} />
      </button>
    </div>
  );
}

function BtPage() {
  const { s, a } = useOS();
  const b = s.bt;
  const status = (d: BtDevice) => (b.connecting === d.id ? "Connecting…" : b.connected.includes(d.id) ? (d.kind === "headphones" || d.kind === "earbuds" ? "Connected · Audio" : "Connected") : "Paired");
  const sorted = [...b.devices].sort((p, q) => Number(b.connected.includes(q.id)) - Number(b.connected.includes(p.id)));
  return (
    <div className="flex h-full flex-col">
      <SubHeader title="Bluetooth" onBack={() => a.qsPage("main")}>
        <IconBtn n="plus" label="Pair new device" onClick={a.btScan} className={b.scanning ? "text-white" : ""} />
        <Switch on={b.on} onChange={a.btPower} label="Bluetooth" />
      </SubHeader>
      <div className="thin-scroll min-h-0 flex-1 overflow-y-auto px-3 py-3">
        {!b.on ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 text-center text-white/50">
            <Ico n="bluetooth" size={30} />
            <p className="text-[13px]">Bluetooth is off</p>
            <button onClick={() => a.btPower(true)} className="mt-1 h-8 rounded-lg bg-white/10 px-3.5 text-[12.5px] font-medium text-white hover:bg-white/15">Turn on</button>
          </div>
        ) : (
          <>
            <div className="mb-1.5 flex items-center justify-between px-1 text-[11px] font-semibold uppercase tracking-[0.08em] text-white/45">
              <span>My devices</span>
              {b.scanning && <span className="flex items-center gap-1.5 normal-case tracking-normal"><Spinner size={11} /> Looking for devices</span>}
            </div>
            <ul className="space-y-1">
              {sorted.map((d, i) => {
                const on = b.connected.includes(d.id);
                const busy = b.connecting === d.id;
                return (
                  <li key={d.id} className="row-in flex h-[56px] items-center gap-3 rounded-xl px-3" style={{ background: on ? "rgba(var(--wp-accent-rgb),.15)" : "rgba(255,255,255,.05)", boxShadow: on ? "inset 0 0 0 1px rgba(var(--wp-accent-rgb),.32)" : undefined, animationDelay: `${i * 35}ms` }}>
                    <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full" style={on ? { background: "rgb(var(--wp-accent-rgb))", color: "var(--wp-on-accent)" } : { background: "rgba(255,255,255,.08)" }}>
                      <Ico n={KIND_ICON[d.kind]} size={17} />
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[13px] font-medium">{d.name}</span>
                      <span className="flex items-center gap-1.5 text-[11.5px] text-white/50">
                        {status(d)}
                        {on && <span className="tnum rounded-full bg-white/10 px-1.5 text-[10.5px] font-medium text-white/80">{d.battery}%</span>}
                      </span>
                    </span>
                    <button onClick={() => a.btToggle(d.id)} disabled={busy} className={cx("h-8 min-w-[82px] rounded-lg px-3 text-[12.5px] font-medium transition-colors disabled:opacity-60", on ? "bg-white/10 hover:bg-white/15" : "text-[var(--wp-on-accent)]")} style={on ? undefined : { background: "rgb(var(--wp-accent-rgb))" }}>
                      {busy ? <Spinner size={14} /> : on ? "Disconnect" : "Connect"}
                    </button>
                  </li>
                );
              })}
            </ul>
          </>
        )}
      </div>
      <button onClick={() => a.open("settings", "bluetooth")} className="flex h-11 shrink-0 items-center justify-center gap-1.5 border-t border-white/[0.08] text-[12.5px] text-white/65 transition-colors hover:bg-white/[0.05] hover:text-white">
        More Bluetooth settings in Whirlpool Settings <Ico n="ext" size={13} />
      </button>
    </div>
  );
}

function MainPage() {
  const { s, a } = useOS();
  const bt = s.bt.devices.find((d) => s.bt.connected.includes(d.id));
  const wifiSub = !s.wifi.on ? "Off" : s.wifi.connecting ? "Connecting…" : s.wifi.connected ?? "Not connected";
  const btSub = !s.bt.on ? "Off" : bt ? `${bt.name} · ${bt.battery}%` : "Not connected";
  const effectName = EFFECTS.find((e) => e.id === s.effect)!.name;
  const volIcon = s.muted || s.volume === 0 ? "vol0" : s.volume < 50 ? "vol1" : "vol2";
  return (
    <div className="flex h-full flex-col px-4 pb-4 pt-3.5">
      <div className="mb-3 flex h-10 items-center justify-between">
        <div className="flex items-center gap-2 text-[13px]">
          <span className="flex h-8 items-center gap-1.5 rounded-full bg-white/[0.08] pl-2.5 pr-3 font-medium">
            <Ico n={s.charging ? "bolt" : "battery"} size={15} className={s.charging ? "text-[rgb(var(--wp-accent-rgb))]" : ""} />
            <span className="tnum">{BATTERY}%</span>
            <span className="text-white/50">{s.charging ? "Charging" : "On battery"}</span>
          </span>
        </div>
        <div className="flex items-center gap-0.5">
          <IconBtn n="gear" label="Open Whirlpool Settings" onClick={() => a.open("settings")} />
          <IconBtn n="power" label="Lock" />
        </div>
      </div>
      <div className="grid grid-cols-2 gap-2">
        <Tile icon={s.wifi.on ? "wifi" : "wifiOff"} title="Wi-Fi" sub={wifiSub} on={s.wifi.on} busy={!!s.wifi.connecting} onToggle={() => a.wifiPower(!s.wifi.on)} onMore={() => a.qsPage("wifi")} moreLabel="Choose Wi-Fi network" />
        <Tile icon="bluetooth" title="Bluetooth" sub={btSub} on={s.bt.on} busy={!!s.bt.connecting} onToggle={() => a.btPower(!s.bt.on)} onMore={() => a.qsPage("bt")} moreLabel="Choose Bluetooth device" />
        <Tile icon="moon" title="Night light" sub={s.nightLight ? "On · 3400 K" : "Off"} on={s.nightLight} onToggle={() => a.set({ nightLight: !s.nightLight })} />
        <Tile icon="bellOff" title="Do not disturb" sub={s.dnd ? "Alerts muted" : "Off"} on={s.dnd} onToggle={() => a.set({ dnd: !s.dnd })} />
        <Tile icon="plane" title="Airplane" sub={s.airplane ? "Radios off" : "Off"} on={s.airplane} onToggle={() => a.setAirplane(!s.airplane)} />
        <Tile icon="sparkles" title="Charging glow" sub={s.charging && s.effect !== "off" ? effectName : "Off"} on={s.charging && s.effect !== "off"} onToggle={() => (s.effect === "off" ? a.setEffect("edge") : a.set({ charging: !s.charging }))} />
      </div>
      <div className="mt-auto space-y-3 pt-4">
        <LiquidSlider label="Brightness" icon="sun" value={s.brightness} min={5} onChange={(v) => a.set({ brightness: v })} />
        <LiquidSlider label="Volume" icon={volIcon} value={s.muted ? 0 : s.volume} dim={s.muted} onIconClick={() => a.set({ muted: !s.muted })} onChange={(v) => a.set({ volume: v, muted: false })} />
      </div>
    </div>
  );
}

export function QuickSettings({ inline = false }: { inline?: boolean }) {
  const { s, a } = useOS();
  const open = inline || s.qsOpen;
  const [mounted, setMounted] = useState(open);
  const t = useRef<number>(0);
  useEffect(() => {
    clearTimeout(t.current);
    if (open) setMounted(true);
    else t.current = window.setTimeout(() => setMounted(false), 220);
    return () => clearTimeout(t.current);
  }, [open]);
  useEffect(() => {
    if (!open || inline) return;
    const k = (e: KeyboardEvent) => e.key === "Escape" && (s.qsPage === "main" ? a.toggleQs(false) : a.qsPage("main"));
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [open, inline, s.qsPage, a]);
  if (!mounted) return null;
  const idx = s.qsPage === "main" ? 0 : s.qsPage === "wifi" ? 1 : 2;
  void BT_DEVICES; void DISCOVERABLE;
  return (
    <div
      data-qs
      role="dialog"
      aria-label="Quick settings"
      className={cx("glass-qs qs-in z-[80] h-[420px] w-[360px] overflow-hidden rounded-[26px]", !inline && "absolute bottom-[68px] right-3")}
      style={{ opacity: open ? 1 : 0, transform: open ? undefined : "translate3d(0,10px,0) scale(.97)", transition: "opacity .2s ease, transform .22s var(--ease-out-expo)", pointerEvents: open ? "auto" : "none", transformOrigin: "100% 100%" }}
    >
      <div className="relative h-full" style={{ width: "300%", display: "flex", transform: `translate3d(${-idx * 33.3333}%,0,0)`, transition: "transform .5s var(--ease-spring)" }}>
        {[<MainPage key="m" />, <WifiPage key="w" />, <BtPage key="b" />].map((p, i) => (
          <div key={i} className="h-full w-1/3 shrink-0" aria-hidden={i !== idx} {...(i !== idx ? { inert: true } : {})}>
            {p}
          </div>
        ))}
      </div>
    </div>
  );
}
