import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type DragEvent, type ReactNode, type RefObject } from "react";
import { EFFECTS, type EffectId } from "./data";
import { Ico } from "./Icons";
import { useOS, type IslandItem } from "./store";
import { cx } from "./ui";

/* ───────────────────────── sizes and spring ───────────────────────── */

type Size = { w: number; h: number; r: number };
const REST: Size = { w: 126, h: 34, r: 17 };
const SIZES = {
  charging: { w: 290, h: 46, r: 9999 },
  wifi: { w: 270, h: 44, r: 9999 },
  bt: { w: 295, h: 46, r: 9999 },
  hud: { w: 252, h: 42, r: 9999 },
  open: { w: 392, h: 190, r: 30 },
} as const;
const STIFFNESS = 380;
const DAMPING = 28;

const reduced = () => typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/**
 * Drives width, height and radius of the island with a damped spring (stiffness 380, damping 28, mass 1).
 * This is the one deliberate exception to "transform and opacity only": the element is at most 392 x 190 px,
 * is `contain: layout style`, and its contents are absolutely positioned, so nothing reflows around it.
 */
function useIslandSpring(ref: RefObject<HTMLElement | null>, target: Size) {
  const st = useRef<{ x: number[]; v: number[]; raf: number; ready: boolean }>({ x: [], v: [0, 0, 0], raf: 0, ready: false });
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const s = st.current;
    // Pills use half their height as the radius, the open card uses its own.
    const goal = [target.w, target.h, target.r > 100 ? target.h / 2 : target.r];
    const apply = () => {
      el.style.width = `${s.x[0].toFixed(2)}px`;
      el.style.height = `${s.x[1].toFixed(2)}px`;
      el.style.borderRadius = `${Math.max(0, s.x[2]).toFixed(2)}px`;
    };
    if (!s.ready || reduced()) {
      s.x = [...goal];
      s.v = [0, 0, 0];
      s.ready = true;
      apply();
      return;
    }
    cancelAnimationFrame(s.raf);
    let last = performance.now();
    const tick = (now: number) => {
      let dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      let settled = true;
      while (dt > 0) {
        const step = Math.min(dt, 1 / 120);
        dt -= step;
        for (let i = 0; i < 3; i++) {
          const f = -STIFFNESS * (s.x[i] - goal[i]) - DAMPING * s.v[i];
          s.v[i] += f * step;
          s.x[i] += s.v[i] * step;
        }
      }
      for (let i = 0; i < 3; i++) if (Math.abs(s.v[i]) > 0.05 || Math.abs(s.x[i] - goal[i]) > 0.05) settled = false;
      if (settled) {
        s.x = [...goal];
        s.v = [0, 0, 0];
        apply();
        return;
      }
      apply();
      s.raf = requestAnimationFrame(tick);
    };
    s.raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(s.raf);
  }, [ref, target.w, target.h, target.r]);
}

/* ───────────────────────── perimeter effects ───────────────────────── */

const glow = (a: number) => `rgba(var(--wp-glow-rgb), ${a})`;
const acc = (a: number) => `rgba(var(--wp-accent-rgb), ${a})`;
const RING_MASK: CSSProperties = {
  padding: 1.5,
  WebkitMask: "linear-gradient(#000 0 0) content-box exclude, linear-gradient(#000 0 0)",
  WebkitMaskComposite: "xor",
  mask: "linear-gradient(#000 0 0) content-box exclude, linear-gradient(#000 0 0)",
  maskComposite: "exclude",
};

function ringGradient(effect: EffectId) {
  if (effect === "prism")
    return "conic-gradient(from 0deg, rgba(150,175,255,.9), rgba(190,150,255,.9), rgba(255,160,205,.9), rgba(255,210,160,.9), rgba(150,235,205,.9), rgba(150,175,255,.9))";
  if (effect === "pulse") return `conic-gradient(${glow(0.85)}, ${acc(0.85)}, ${glow(0.85)})`;
  return `conic-gradient(from 0deg, transparent 0 48%, ${glow(0.15)} 55%, ${glow(0.95)} 80%, ${acc(1)} 92%, transparent 100%)`;
}

/** Glow Edge: a light travels the island's rim. The spinning square is the only moving part (transform). */
function GlowRing({ effect, still }: { effect: EffectId; still: boolean }) {
  const spin: CSSProperties = {
    left: "50%", top: "50%", width: 460, height: 460, background: ringGradient(effect), transform: "translate(-50%, -50%)",
    animation: still ? undefined : effect === "pulse" ? "edge-breathe 4s ease-in-out infinite" : `edge-rot ${effect === "prism" ? 9 : 3.2}s linear infinite`,
  };
  return (
    <>
      <div className="pointer-events-none absolute -inset-[3px]" style={{ filter: "blur(7px)", opacity: 0.85, borderRadius: "inherit" }} aria-hidden>
        <div className="absolute inset-0 overflow-hidden" style={{ ...RING_MASK, padding: 4, borderRadius: "inherit" }}>
          <div className="absolute" style={spin} />
        </div>
      </div>
      <div className="pointer-events-none absolute inset-0 overflow-hidden" style={{ ...RING_MASK, borderRadius: "inherit" }} aria-hidden>
        <div className="absolute inset-0" style={{ background: glow(0.22) }} />
        <div className="absolute" style={spin} />
      </div>
    </>
  );
}

/** Aurora: soft ribbons shimmer inside the island border. */
function AuroraFill({ still }: { still: boolean }) {
  const a = (n: string) => (still ? undefined : `${n} 5.5s ease-in-out infinite alternate`);
  return (
    <>
      <div className="pointer-events-none absolute inset-0 overflow-hidden" style={{ borderRadius: "inherit" }} aria-hidden>
        <div className="absolute -left-10 -top-6 h-[70px] w-[190px]" style={{ background: `radial-gradient(closest-side, ${acc(0.7)}, transparent)`, filter: "blur(14px)", animation: a("aurora-a") }} />
        <div className="absolute left-[34%] -top-8 h-[64px] w-[200px]" style={{ background: `radial-gradient(closest-side, ${glow(0.62)}, transparent)`, filter: "blur(14px)", animation: a("aurora-b") }} />
        <div className="absolute -right-8 top-0 h-[60px] w-[170px]" style={{ background: "radial-gradient(closest-side, rgba(150,120,255,.5), transparent)", filter: "blur(14px)", animation: a("aurora-c") }} />
        <div className="absolute inset-0" style={{ background: "linear-gradient(180deg, rgba(255,255,255,.08), transparent 55%)" }} />
      </div>
      <div className="pointer-events-none absolute inset-0" style={{ borderRadius: "inherit", boxShadow: `inset 0 0 0 1px ${acc(0.55)}, 0 0 22px -4px ${glow(0.45)}` }} aria-hidden />
    </>
  );
}

/* ───────────────────────── content layouts ───────────────────────── */

const fillStyle = (v: number): CSSProperties => ({ transform: `scaleX(${Math.max(0, Math.min(100, v)) / 100})`, transformOrigin: "0 50%" });

function Bolt({ still }: { still: boolean }) {
  return (
    <span className="relative flex h-6 w-6 shrink-0 items-center justify-center text-[rgb(var(--wp-accent-rgb))]">
      <span className="absolute inset-0 rounded-full" style={{ background: acc(0.28), filter: "blur(6px)", animation: still ? undefined : "isl-pulse 1.6s ease-in-out infinite" }} />
      <Ico n="bolt" size={16} sw={2.2} className="relative" style={{ filter: `drop-shadow(0 0 5px ${acc(0.9)})` }} />
    </span>
  );
}

function Charging({ it, still }: { it: Extract<IslandItem, { kind: "charging" }>; still: boolean }) {
  const name = EFFECTS.find((e) => e.id === it.effect)?.name ?? "";
  return (
    <div className="flex h-full items-center justify-between pl-3 pr-4" style={{ width: SIZES.charging.w }}>
      <div className="flex min-w-0 items-center gap-2">
        <Bolt still={still} />
        <span className="text-[12.5px] font-semibold tracking-[-0.01em]">Charging</span>
        <span className="rounded-full px-2 py-[2px] text-[10px] font-medium leading-[14px]" style={{ background: acc(0.16), color: `rgb(var(--wp-accent-rgb))`, boxShadow: `inset 0 0 0 1px ${acc(0.35)}` }}>{name}</span>
      </div>
      <div className="flex items-center gap-2">
        <span className="relative h-[11px] w-[30px] overflow-hidden rounded-full bg-white/15" aria-hidden>
          <span className="absolute inset-0 rounded-full" style={{ ...fillStyle(it.level), background: `linear-gradient(90deg, ${acc(0.85)}, rgb(var(--wp-glow-rgb)))`, boxShadow: `0 0 10px ${glow(0.8)}`, animation: still ? undefined : "isl-fill .9s var(--ease-out-expo) both", ["--to" as string]: it.level / 100 }} />
        </span>
        <span className="tnum min-w-[34px] text-right text-[13px] font-semibold">{it.level}%</span>
      </div>
    </div>
  );
}

function WifiWave({ still }: { still: boolean }) {
  const arc = (d: string, i: number) => <path key={i} d={d} style={{ animation: still ? undefined : `isl-wave 1.5s ease-in-out ${i * 0.16}s infinite` }} />;
  return (
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="rgb(var(--wp-accent-rgb))" strokeWidth="2.1" strokeLinecap="round" aria-hidden style={{ filter: `drop-shadow(0 0 5px ${acc(0.6)})` }}>
      {arc("M8.5 16a5 5 0 0 1 7 0", 0)}
      {arc("M5 12.5a10 10 0 0 1 14 0", 1)}
      {arc("M2 8.8a15 15 0 0 1 20 0", 2)}
      <circle cx="12" cy="19.6" r="1.1" fill="rgb(var(--wp-accent-rgb))" stroke="none" />
    </svg>
  );
}
function WifiNote({ it, still }: { it: Extract<IslandItem, { kind: "wifi" }>; still: boolean }) {
  return (
    <div className="flex h-full items-center justify-between pl-4 pr-5" style={{ width: SIZES.wifi.w }}>
      <WifiWave still={still} />
      <div className="min-w-0 text-right">
        <div className="text-[10.5px] font-medium leading-3 text-white/55">Connected</div>
        <div className="truncate text-[13px] font-semibold leading-[17px] tracking-[-0.01em]">{it.ssid}</div>
      </div>
    </div>
  );
}

const BT_ICON = { headphones: "headphones", mouse: "mouse", keyboard: "keyboard", controller: "gamepad", phone: "phone", earbuds: "earbuds" } as const;
function BatteryRing({ value, dim }: { value: number; dim?: boolean }) {
  const r = 10, c = 2 * Math.PI * r;
  return (
    <span className="relative flex h-[26px] w-[26px] shrink-0 items-center justify-center" aria-hidden>
      <svg width="26" height="26" viewBox="0 0 26 26" className="-rotate-90">
        <circle cx="13" cy="13" r={r} fill="none" stroke="rgba(255,255,255,.16)" strokeWidth="2.6" />
        <circle cx="13" cy="13" r={r} fill="none" stroke={dim ? "rgba(255,255,255,.4)" : "rgb(var(--wp-accent-rgb))"} strokeWidth="2.6" strokeLinecap="round" strokeDasharray={`${(c * value) / 100} ${c}`} />
      </svg>
    </span>
  );
}
function BtNote({ it, still }: { it: Extract<IslandItem, { kind: "bt" }>; still: boolean }) {
  return (
    <div className="flex h-full items-center gap-2.5 pl-3 pr-3.5" style={{ width: SIZES.bt.w }}>
      <span className="relative flex h-[30px] w-[30px] shrink-0 items-center justify-center rounded-full" style={{ background: it.connected ? acc(0.2) : "rgba(255,255,255,.1)", color: it.connected ? "rgb(var(--wp-accent-rgb))" : "rgba(255,255,255,.7)" }}>
        {it.connected && <span className="absolute inset-0 rounded-full" style={{ boxShadow: `inset 0 0 0 1.5px ${acc(0.55)}`, animation: still ? undefined : "isl-ring 1.6s ease-out infinite" }} />}
        <Ico n={BT_ICON[it.device]} size={16} sw={2} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="truncate text-[13px] font-semibold leading-[16px] tracking-[-0.01em]">{it.name}</div>
        <div className="text-[10.5px] font-medium leading-3 text-white/55">{it.connected ? "Connected" : "Disconnected"}</div>
      </div>
      <div className="flex items-center gap-1.5">
        <BatteryRing value={it.battery} dim={!it.connected} />
        <span className={cx("tnum w-[34px] text-right text-[12.5px] font-semibold", !it.connected && "text-white/50")}>{it.battery}%</span>
      </div>
    </div>
  );
}

function Hud({ it }: { it: Extract<IslandItem, { kind: "hud" }> }) {
  const icon = it.hud === "brightness" ? "sun" : it.hud === "focus" ? "moon" : it.value === 0 ? "vol0" : it.value < 50 ? "vol1" : "vol2";
  return (
    <div className="flex h-full items-center gap-3 px-4" style={{ width: SIZES.hud.w }}>
      <Ico n={icon} size={17} sw={2} className="shrink-0 text-white/90" />
      {it.hud === "focus" ? (
        <>
          <span className="flex-1 text-[13px] font-semibold tracking-[-0.01em]">Focus</span>
          <span className="text-[12.5px] font-medium" style={{ color: it.on ? "rgb(var(--wp-accent-rgb))" : "rgba(255,255,255,.55)" }}>{it.on ? "On" : "Off"}</span>
        </>
      ) : (
        <>
          <span className="relative h-[6px] flex-1 overflow-hidden rounded-full bg-white/15" role="meter" aria-label={it.hud} aria-valuemin={0} aria-valuemax={100} aria-valuenow={it.value}>
            <span className="absolute inset-0 rounded-full" style={{ ...fillStyle(it.value), background: "rgb(var(--wp-accent-rgb))", boxShadow: `0 0 8px ${acc(0.7)}`, transition: "transform .16s var(--ease-out-expo)" }} />
          </span>
          <span className="tnum w-[38px] text-right text-[12.5px] font-semibold">{it.value}%</span>
        </>
      )}
    </div>
  );
}

/* ───────────────────────── expanded card: media + shelf ───────────────────────── */

const TRACKS = [
  { title: "Petals at Dusk", artist: "Hanabi Quartet", len: 228 },
  { title: "Slow Lanterns", artist: "Aoi Mizuno", len: 197 },
  { title: "Blue Hour Train", artist: "Tsuki Ensemble", len: 251 },
];
const mmss = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
const BARS = [0.9, 1.25, 0.75, 1.1, 0.95];

function Visualizer({ playing, big }: { playing: boolean; big?: boolean }) {
  return (
    <span className={cx("flex items-end gap-[3px]", big ? "h-5" : "h-3")} aria-hidden>
      {BARS.map((d, i) => (
        <span
          key={i}
          className="w-[3px] rounded-full"
          style={{
            height: "100%",
            background: "linear-gradient(180deg, rgb(var(--wp-glow-rgb)), rgb(var(--wp-accent-rgb)))",
            transformOrigin: "50% 100%",
            transform: "scaleY(.25)",
            animation: playing ? `isl-bar ${d}s ease-in-out ${i * 0.09}s infinite alternate` : undefined,
          }}
        />
      ))}
    </span>
  );
}

interface ShelfItem { id: number; kind: "note" | "file"; label: string; meta?: string }
const SHELF_KEY = "whirlpool-island-shelf-v1";
const bytes = (n: number) => (n > 1048576 ? `${(n / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`);

function Card({ tab, setTab, playing, setPlaying, ticking, shelfRef }: { tab: "media" | "shelf"; setTab: (t: "media" | "shelf") => void; playing: boolean; setPlaying: (v: boolean) => void; ticking: boolean; shelfRef: RefObject<HTMLInputElement | null> }) {
  const { s, embedded } = useOS();
  const [ti, setTi] = useState(0);
  const [pos, setPos] = useState(74);
  const tr = TRACKS[ti];
  useEffect(() => {
    if (!playing || !ticking) return;
    const id = window.setInterval(() => {
      setPos((p) => {
        if (p + 1 >= tr.len) { setTi((i) => (i + 1) % TRACKS.length); return 0; }
        return p + 1;
      });
    }, 1000);
    return () => clearInterval(id);
  }, [playing, ticking, tr.len]);
  const go = (d: number) => { setTi((i) => (i + d + TRACKS.length) % TRACKS.length); setPos(0); };

  const [items, setItems] = useState<ShelfItem[]>(() => {
    if (embedded) return [{ id: 1, kind: "note", label: "Ask design about the dock spacing" }];
    try { return JSON.parse(localStorage.getItem(SHELF_KEY) ?? "[]"); } catch { return []; }
  });
  useEffect(() => {
    if (embedded) return;
    try { localStorage.setItem(SHELF_KEY, JSON.stringify(items.slice(0, 20))); } catch { /* ignore */ }
  }, [items, embedded]);
  const [over, setOver] = useState(false);
  const [draft, setDraft] = useState("");
  const nid = useRef(100);
  const add = (it: Omit<ShelfItem, "id">) => setItems((l) => [{ ...it, id: ++nid.current + Date.now() }, ...l].slice(0, 20));
  const drop = (e: DragEvent) => {
    e.preventDefault();
    setOver(false);
    const files = Array.from(e.dataTransfer.files);
    files.forEach((f) => add({ kind: "file", label: f.name, meta: bytes(f.size) }));
    const text = e.dataTransfer.getData("text/plain");
    if (!files.length && text.trim()) add({ kind: "note", label: text.trim().slice(0, 140) });
  };

  const tabs = [["media", "Music"], ["shelf", "Shelf"]] as const;
  return (
    <div className="absolute left-1/2 top-0 -translate-x-1/2 px-4 pb-4 pt-3.5" style={{ width: SIZES.open.w, height: SIZES.open.h }}>
      <div className="flex items-center justify-between">
        <div role="tablist" aria-label="Island view" className="flex h-8 rounded-full bg-white/[0.08] p-[3px]">
          {tabs.map(([id, label]) => (
            <button key={id} role="tab" aria-selected={tab === id} onClick={() => setTab(id)} className="h-[26px] rounded-full px-3.5 text-[12px] font-medium transition-colors" style={tab === id ? { background: "rgb(var(--wp-accent-rgb))", color: "var(--wp-on-accent)" } : { color: "rgba(255,255,255,.65)" }}>
              {label}
            </button>
          ))}
        </div>
        {tab === "media" ? <Visualizer playing={playing && !s.ecoMode} big /> : <span className="tnum text-[11.5px] text-white/45">{items.length} on shelf</span>}
      </div>

      {tab === "media" ? (
        <div className="mt-3.5 flex gap-3.5">
          <div className="relative h-[84px] w-[84px] shrink-0 overflow-hidden rounded-2xl" style={{ background: "linear-gradient(145deg, rgb(var(--wp-accent-rgb)), rgb(var(--wp-tint-rgb)))", boxShadow: "inset 0 1px 0 rgba(255,255,255,.35), 0 8px 20px -8px rgba(0,0,0,.7)" }} aria-hidden>
            <span className="absolute -left-3 -top-3 h-14 w-14 rounded-full" style={{ background: "radial-gradient(closest-side, rgba(var(--wp-glow-rgb),.95), transparent)" }} />
            <span className="absolute bottom-2 right-2 h-6 w-6 rounded-full border border-white/50" />
            <span className="absolute bottom-[14px] right-[14px] h-3 w-3 rounded-full bg-white/70" />
          </div>
          <div className="flex min-w-0 flex-1 flex-col">
            <div className="truncate text-[14px] font-semibold leading-5 tracking-[-0.01em]">{tr.title}</div>
            <div className="truncate text-[12px] leading-4 text-white/55">{tr.artist}</div>
            <div className="mt-2.5">
              <div className="relative h-[3px] overflow-hidden rounded-full bg-white/15" role="progressbar" aria-label="Track position" aria-valuemin={0} aria-valuemax={tr.len} aria-valuenow={pos}>
                <span className="absolute inset-0 rounded-full bg-white/85" style={{ ...fillStyle((pos / tr.len) * 100), transition: "transform 1s linear" }} />
              </div>
              <div className="tnum mt-1 flex justify-between text-[10.5px] text-white/45"><span>{mmss(pos)}</span><span>-{mmss(tr.len - pos)}</span></div>
            </div>
            <div className="mt-auto flex items-center gap-1.5">
              <button aria-label="Previous track" onClick={() => go(-1)} className="flex h-8 w-8 items-center justify-center rounded-full text-white/80 transition-colors hover:bg-white/10"><svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor" aria-hidden><path d="M6 5h2.4v14H6zM20 5v14L9.5 12z" /></svg></button>
              <button aria-label={playing ? "Pause" : "Play"} aria-pressed={playing} onClick={() => setPlaying(!playing)} className="flex h-9 w-9 items-center justify-center rounded-full text-[var(--wp-on-accent)] transition-transform active:scale-95" style={{ background: "rgb(var(--wp-accent-rgb))" }}>
                {playing ? <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden><path d="M6 4h4v16H6zM14 4h4v16h-4z" /></svg> : <Ico n="play" size={14} sw={0} className="ml-0.5 fill-current" />}
              </button>
              <button aria-label="Next track" onClick={() => go(1)} className="flex h-8 w-8 items-center justify-center rounded-full text-white/80 transition-colors hover:bg-white/10"><svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor" aria-hidden><path d="M16 5h2.4v14H16zM4 5v14l10.5-7z" /></svg></button>
            </div>
          </div>
        </div>
      ) : (
        <div
          className="mt-3 flex h-[116px] flex-col rounded-2xl p-2 transition-colors"
          style={{ background: over ? acc(0.14) : "rgba(255,255,255,.05)", boxShadow: `inset 0 0 0 1px ${over ? acc(0.6) : "rgba(255,255,255,.1)"}` }}
          onDragOver={(e) => { e.preventDefault(); setOver(true); }}
          onDragLeave={() => setOver(false)}
          onDrop={drop}
        >
          <form className="flex gap-1.5" onSubmit={(e) => { e.preventDefault(); if (draft.trim()) { add({ kind: "note", label: draft.trim() }); setDraft(""); } }}>
            <input ref={shelfRef} value={draft} onChange={(e) => setDraft(e.target.value)} placeholder="Drop files or type a note" aria-label="Add a note to the shelf" className="h-8 min-w-0 flex-1 rounded-lg bg-black/40 px-3 text-[12.5px] outline-none placeholder:text-white/35 focus:ring-1 focus:ring-[rgba(var(--wp-accent-rgb),.7)]" />
            <button type="submit" aria-label="Add note" className="flex h-8 w-8 items-center justify-center rounded-lg bg-white/10 hover:bg-white/15"><Ico n="plus" size={15} sw={2.2} /></button>
          </form>
          <ul className="thin-scroll mt-1.5 min-h-0 flex-1 space-y-1 overflow-y-auto pr-0.5">
            {items.length === 0 && <li className="flex h-full items-center justify-center text-[12px] text-white/40">Nothing on the shelf</li>}
            {items.map((it) => (
              <li key={it.id} className="group flex h-7 items-center gap-2 rounded-lg bg-white/[0.06] pl-2 pr-1 text-[12px]">
                <Ico n={it.kind === "file" ? "note" : "sparkles"} size={13} className="shrink-0 text-white/50" />
                <span className="min-w-0 flex-1 truncate">{it.label}</span>
                {it.meta && <span className="tnum text-[10.5px] text-white/40">{it.meta}</span>}
                <button aria-label={`Remove ${it.label}`} onClick={() => setItems((l) => l.filter((x) => x.id !== it.id))} className="flex h-5 w-5 items-center justify-center rounded-md text-white/45 hover:bg-white/10 hover:text-white"><Ico n="x" size={12} sw={2.4} /></button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

/* ───────────────────────── the island ───────────────────────── */

export function Island() {
  const { s } = useOS();
  const prefs = s.islandPrefs;
  const note = prefs.enabled ? s.island : null;
  const still = s.ecoMode || reduced();

  const [open, setOpen] = useState(false);
  const [pinned, setPinned] = useState(false);
  const [tab, setTab] = useState<"media" | "shelf">("media");
  const [playing, setPlaying] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const shell = useRef<HTMLDivElement>(null);
  const shelfInput = useRef<HTMLInputElement>(null);
  const timer = useRef(0);

  const expanded = open && !note && prefs.enabled;
  const mode = !prefs.enabled ? "off" : note ? note.kind === "hud" ? "hud" : note.kind : expanded ? "open" : "rest";
  const size: Size = mode === "rest" || mode === "off" ? REST : SIZES[mode as keyof typeof SIZES];
  useIslandSpring(shell, size);

  const close = useCallback(() => { clearTimeout(timer.current); setOpen(false); setPinned(false); }, []);
  const hoverIn = (e: React.PointerEvent) => {
    if (e.pointerType !== "mouse" || !prefs.hover) return;
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setOpen(true), 140);
  };
  const hoverOut = (e: React.PointerEvent) => {
    if (e.pointerType !== "mouse") return;
    clearTimeout(timer.current);
    if (!pinned) timer.current = window.setTimeout(() => setOpen(false), 380);
  };
  useEffect(() => () => clearTimeout(timer.current), []);
  useEffect(() => {
    if (!open) return;
    const down = (e: PointerEvent) => { if (!root.current?.contains(e.target as Node)) close(); };
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") close(); };
    document.addEventListener("pointerdown", down);
    window.addEventListener("keydown", key);
    return () => { document.removeEventListener("pointerdown", down); window.removeEventListener("keydown", key); };
  }, [open, close]);

  // Content layer with a short cross-fade: the previous layout fades out while the shell springs.
  const key = note ? `${note.kind}-${note.id}` : expanded ? "open" : "rest";
  let node: ReactNode = null;
  if (note?.kind === "charging") node = <Charging it={note} still={still} />;
  else if (note?.kind === "wifi") node = <WifiNote it={note} still={still} />;
  else if (note?.kind === "bt") node = <BtNote it={note} still={still} />;
  else if (note?.kind === "hud") node = <Hud it={note} />;
  else if (expanded) node = <Card tab={tab} setTab={setTab} playing={playing} setPlaying={setPlaying} ticking={expanded} shelfRef={shelfInput} />;
  else
    node = (
      <div className="flex h-full items-center justify-center gap-2" style={{ width: REST.w }}>
        {playing ? <Visualizer playing={!s.ecoMode} /> : <span className="h-[5px] w-[5px] rounded-full bg-white/25" />}
      </div>
    );
  const last = useRef<{ key: string; node: ReactNode } | null>(null);
  const [ghost, setGhost] = useState<{ key: string; node: ReactNode } | null>(null);
  useLayoutEffect(() => {
    const prev = last.current;
    if (prev && prev.key !== key) {
      setGhost(prev);
      const t = window.setTimeout(() => setGhost(null), 150);
      last.current = { key, node };
      return () => clearTimeout(t);
    }
    last.current = { key, node };
  }, [key, node]);

  const chargingFx = note?.kind === "charging" ? note.effect : null;
  const announce =
    note?.kind === "charging" ? `Charging, ${note.level} percent, ${EFFECTS.find((e) => e.id === note.effect)?.name}`
    : note?.kind === "wifi" ? `Wi-Fi connected to ${note.ssid}`
    : note?.kind === "bt" ? `${note.name} ${note.connected ? "connected" : "disconnected"}, battery ${note.battery} percent`
    : note?.kind === "hud" ? `${note.hud} ${note.hud === "focus" ? (note.on ? "on" : "off") : `${note.value} percent`}`
    : "";

  if (!prefs.enabled) return null;
  return (
    <div
      ref={root}
      className="absolute left-1/2 top-2 z-[95] -translate-x-1/2"
      onPointerEnter={hoverIn}
      onPointerLeave={hoverOut}
      onDragEnter={() => { setTab("shelf"); setOpen(true); }}
      data-island={mode}
    >
      <div
        ref={shell}
        className="relative text-white"
        style={{ width: REST.w, height: REST.h, borderRadius: REST.r, contain: "layout style" as CSSProperties["contain"] }}
      >
        {/* The glow and the black body sit in the same box; the body clips, the glow does not. */}
        <div
          className="absolute inset-0 overflow-hidden"
          style={{
            borderRadius: "inherit",
            background: "linear-gradient(180deg, #0b0b0e, #020203)",
            boxShadow: "inset 0 1px 0 rgba(255,255,255,.16), inset 0 0 0 1px rgba(255,255,255,.08), 0 14px 34px -12px rgba(0,0,0,.65)",
          }}
        >
          {chargingFx === "aurora" && <AuroraFill still={still} />}
          {ghost && <div key={`g-${ghost.key}`} className="pointer-events-none absolute left-1/2 top-0 h-full -translate-x-1/2" style={{ animation: "isl-out .15s ease-out both" }} aria-hidden>{ghost.node}</div>}
          <div key={key} className="absolute left-1/2 top-0 h-full -translate-x-1/2" style={{ animation: "isl-in .3s var(--ease-out-expo) .06s both" }}>{node}</div>
          {!expanded && (
            <button
              type="button"
              aria-label="Dynamic Island: open music and shelf"
              aria-expanded={false}
              onClick={() => { setPinned(true); setOpen(true); }}
              className="absolute inset-0 rounded-[inherit] focus-visible:outline-offset-[-3px]"
              style={{ pointerEvents: note ? "none" : "auto" }}
            />
          )}
        </div>
        {chargingFx && chargingFx !== "off" && chargingFx !== "aurora" && <GlowRing effect={chargingFx} still={still} />}
      </div>
      <span className="sr-only" role="status" aria-live="polite">{announce}</span>
    </div>
  );
}
