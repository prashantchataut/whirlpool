import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { APP_META, BATTERY, type AppId } from "./data";
import { AppGlyph, AppView, appTitle } from "./apps";
import { Ico } from "./Icons";
import { useOS, type Win } from "./store";
import { cx } from "./ui";

const APPS: AppId[] = ["browser", "terminal", "notes", "settings"];
const CARD_W = 224;
const GAP = 8;

function Card({ win, focused, onClose, closing }: { win: Win; focused: boolean; onClose: () => void; closing: boolean }) {
  const { s, a } = useOS();
  const title = appTitle(win);
  const vw = win.app === "settings" ? 1020 : 700;
  const k = (CARD_W - 16) / vw;
  return (
    <div
      data-card={win.id}
      role="group"
      aria-label={title}
      onMouseEnter={() => s.taskbar.peek && a.peek(win.id)}
      onClick={() => a.focus(win.id)}
      onMouseDown={(e) => e.button === 1 && e.preventDefault()}
      onAuxClick={(e) => {
        if (e.button === 1) { e.preventDefault(); onClose(); }
      }}
      className={cx("group relative shrink-0 cursor-default rounded-xl p-2 transition-colors", focused ? "bg-white/[0.12]" : "bg-white/[0.05] hover:bg-white/[0.1]")}
      style={{
        width: CARD_W,
        opacity: closing ? 0 : 1,
        transform: closing ? "scale(.9) translate3d(0,6px,0)" : undefined,
        transition: "opacity .16s ease, transform .16s var(--ease-out-expo), background-color .2s",
        boxShadow: focused ? "inset 0 0 0 1px rgba(var(--wp-accent-rgb),.55)" : "inset 0 0 0 1px rgba(255,255,255,.07)",
      }}
    >
      <div className="flex h-6 items-center gap-2 pr-8">
        <AppGlyph app={win.app} size={8} />
        <span className="truncate text-[12px] font-medium text-white/90">{title}</span>
      </div>
      <button
        type="button"
        aria-label={`Close ${title}`}
        title="Close"
        onClick={(e) => { e.stopPropagation(); onClose(); }}
        onMouseDown={(e) => e.stopPropagation()}
        className="absolute right-2 top-2 flex h-6 w-6 items-center justify-center rounded-md text-white/80 opacity-0 transition-[opacity,background-color,color] hover:bg-rose-500 hover:text-white focus-visible:opacity-100 group-hover:opacity-100"
      >
        <Ico n="x" size={14} sw={2.2} />
      </button>
      <div className="relative mt-1.5 overflow-hidden rounded-lg border border-white/10 bg-black/40" style={{ height: ((CARD_W - 16) * 9) / 16 }}>
        <div aria-hidden inert className="pointer-events-none absolute left-0 top-0 origin-top-left" style={{ width: vw, height: (vw * 9) / 16, transform: `scale(${k})` }}>
          <AppView w={win} preview />
        </div>
        {win.minimized && <div className="absolute inset-0 flex items-end justify-start bg-black/35 p-1.5"><span className="rounded bg-black/50 px-1.5 text-[10px] font-medium text-white/70">Minimized</span></div>}
      </div>
    </div>
  );
}

function Flyout({ app, left, onEnter, onLeave }: { app: AppId; left: number; onEnter: () => void; onLeave: () => void }) {
  const { s, a } = useOS();
  const list = s.windows.filter((w) => w.app === app).sort((p, q) => p.id.localeCompare(q.id, undefined, { numeric: true }));
  const [closing, setClosing] = useState<string[]>([]);
  const row = useRef<HTMLDivElement>(null);
  const prev = useRef(new Map<string, number>());
  const sig = list.map((w) => w.id).join();

  // FLIP: surviving cards slide into the gap with transform only.
  useLayoutEffect(() => {
    const cards = Array.from(row.current?.querySelectorAll<HTMLElement>("[data-card]") ?? []);
    cards.forEach((c) => {
      const id = c.dataset.card!;
      const now = c.offsetLeft;
      const was = prev.current.get(id);
      if (was !== undefined && was !== now) {
        c.style.transition = "none";
        c.style.translate = `${was - now}px 0`;
        void c.offsetWidth;
        c.style.transition = "translate .36s var(--ease-spring), opacity .16s ease, transform .16s var(--ease-out-expo), background-color .2s";
        c.style.translate = "0 0";
      }
      prev.current.set(id, now);
    });
    prev.current.forEach((_, id) => !cards.some((c) => c.dataset.card === id) && prev.current.delete(id));
  }, [sig]);

  useEffect(() => { if (!list.length) onLeave(); }, [list.length, onLeave]);
  useEffect(() => () => a.peek(null), [a]);
  if (!list.length) return null;

  const close = (id: string) => {
    setClosing((c) => [...c, id]);
    window.setTimeout(() => { a.close(id); setClosing((c) => c.filter((x) => x !== id)); }, 150);
  };

  return (
    <div
      onMouseEnter={onEnter}
      onMouseLeave={() => { onLeave(); a.peek(null); }}
      className="glass-flyout flyout-in absolute bottom-[62px] z-[75] rounded-2xl p-2"
      style={{ left, transformOrigin: "50% 100%" }}
      role="region"
      aria-label={`${APP_META[app].name} windows`}
    >
      <div ref={row} className="flex" style={{ gap: GAP }}>
        {list.map((w) => (
          <Card key={w.id} win={w} focused={s.focusId === w.id && !w.minimized} onClose={() => close(w.id)} closing={closing.includes(w.id)} />
        ))}
      </div>
    </div>
  );
}

/** Always-open preview strip, used by the site's interactive demo. */
export function PinnedFlyout({ app, left }: { app: AppId; left: number }) {
  return <Flyout app={app} left={left} onEnter={() => {}} onLeave={() => {}} />;
}

function Clock() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => { const t = setInterval(() => setNow(new Date()), 20000); return () => clearInterval(t); }, []);
  return (
    <div className="tnum flex flex-col items-end px-2 text-right leading-[15px]">
      <span className="text-[12.5px] font-medium">{now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false })}</span>
      <span className="text-[11px] text-white/55">{now.toLocaleDateString([], { day: "numeric", month: "short" })}</span>
    </div>
  );
}

export function Taskbar() {
  const { s, a } = useOS();
  const bar = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState<{ app: AppId; left: number } | null>(null);
  const [menu, setMenu] = useState<{ app: AppId; left: number } | null>(null);
  const t = useRef<number>(0);

  const placeFor = (app: AppId, el: HTMLElement) => {
    const n = s.windows.filter((w) => w.app === app).length || 1;
    const width = n * CARD_W + (n - 1) * GAP + 16;
    const W = bar.current?.offsetWidth ?? 1440;
    const c = el.offsetLeft + el.offsetWidth / 2;
    return Math.max(10, Math.min(W - width - 10, c - width / 2));
  };
  const enter = (app: AppId, el: HTMLElement) => {
    if (!s.taskbar.previews || !s.windows.some((w) => w.app === app)) return;
    clearTimeout(t.current);
    const left = placeFor(app, el);
    if (hover) setHover({ app, left });
    else t.current = window.setTimeout(() => setHover({ app, left }), 130);
  };
  const leave = () => {
    clearTimeout(t.current);
    t.current = window.setTimeout(() => { setHover(null); a.peek(null); }, 240);
  };
  const keep = () => clearTimeout(t.current);
  const stable = useRef(() => { setHover(null); a.peek(null); });
  stable.current = () => { setHover(null); a.peek(null); };
  const hide = useRef(() => stable.current()).current;

  useEffect(() => {
    if (!menu) return;
    const d = (e: PointerEvent) => !(e.target as HTMLElement).closest("[data-menu]") && setMenu(null);
    window.addEventListener("pointerdown", d);
    return () => window.removeEventListener("pointerdown", d);
  }, [menu]);

  const click = (app: AppId) => {
    setHover(null);
    const list = s.windows.filter((w) => w.app === app);
    if (!list.length) return a.open(app);
    if (list.length === 1) {
      const w = list[0];
      return s.focusId === w.id && !w.minimized ? a.minimize(w.id) : a.focus(w.id);
    }
    const order = [...list].sort((p, q) => p.z - q.z);
    const cur = order.findIndex((w) => w.id === s.focusId && !w.minimized);
    a.focus(order[cur === -1 ? order.length - 1 : (cur + order.length - 1) % order.length].id);
  };

  return (
    <>
      <div ref={bar} className="glass-dock absolute inset-x-0 bottom-0 z-[70] flex h-14 items-center px-3" style={{ ["--wp-glass-a" as string]: String(0.35 + (s.taskbar.transparency / 100) * 0.4) }}>
        <div className={cx("flex flex-1 items-center gap-1.5", s.taskbar.align === "center" ? "justify-center pl-[132px]" : "justify-start")}>
          {APPS.map((app) => {
            const list = s.windows.filter((w) => w.app === app);
            const focused = list.some((w) => w.id === s.focusId && !w.minimized);
            return (
              <div key={app} className="relative" onMouseEnter={(e) => enter(app, e.currentTarget)} onMouseLeave={leave}>
                <button
                  type="button"
                  aria-label={`${APP_META[app].name}${list.length ? `, ${list.length} window${list.length > 1 ? "s" : ""}` : ""}`}
                  onClick={() => click(app)}
                  onAuxClick={(e) => { if (e.button === 1) { e.preventDefault(); a.open(app); } }}
                  onContextMenu={(e) => { e.preventDefault(); setHover(null); setMenu({ app, left: placeFor(app, e.currentTarget.parentElement!) }); }}
                  className={cx("flex h-11 items-center gap-2 rounded-xl px-2.5 transition-[background-color,transform] duration-200 hover:bg-white/10 active:scale-95", focused && "bg-white/[0.09]")}
                >
                  <AppGlyph app={app} size={18} />
                  {s.taskbar.labels && <span className="pr-1 text-[12.5px] font-medium">{APP_META[app].name}</span>}
                </button>
                <span className="pointer-events-none absolute inset-x-0 bottom-[2px] flex justify-center gap-[3px]">
                  {list.slice(0, 3).map((w, i) => (
                    <span key={w.id + i} className="h-[3px] rounded-full transition-all duration-300" style={{ width: focused && list.length === 1 ? 14 : 5, background: focused ? "rgb(var(--wp-accent-rgb))" : "rgba(255,255,255,.55)" }} />
                  ))}
                </span>
              </div>
            );
          })}
        </div>
        <button
          data-qs
          type="button"
          aria-label="Quick settings"
          aria-expanded={s.qsOpen}
          onClick={() => a.toggleQs()}
          className={cx("flex h-11 items-center gap-3 rounded-xl px-3 transition-colors hover:bg-white/10", s.qsOpen && "bg-white/12")}
        >
          <Ico n={s.wifi.on && s.wifi.connected ? "wifi" : "wifiOff"} size={16} />
          <Ico n={s.bt.on ? "bluetooth" : "wifiOff"} size={16} className={s.bt.on ? "" : "hidden"} />
          <Ico n={s.muted || s.volume === 0 ? "vol0" : s.volume < 50 ? "vol1" : "vol2"} size={16} />
          <span className="flex items-center gap-1 text-[12px]"><Ico n={s.charging ? "bolt" : "battery"} size={16} /><span className="tnum">{BATTERY}%</span></span>
          <Clock />
        </button>
      </div>
      {hover && s.taskbar.previews && <Flyout key={hover.app} app={hover.app} left={hover.left} onEnter={keep} onLeave={hide} />}
      {menu && (
        <div data-menu className="glass-flyout flyout-in absolute bottom-[62px] z-[76] w-48 rounded-xl p-1.5" style={{ left: Math.min(menu.left, 1200) }} role="menu">
          <button role="menuitem" onClick={() => { a.open(menu.app); setMenu(null); }} className="flex h-9 w-full items-center gap-2 rounded-lg px-2.5 text-[13px] hover:bg-white/10"><Ico n="plus" size={15} /> New window</button>
          <button role="menuitem" onClick={() => { s.windows.filter((w) => w.app === menu.app).forEach((w) => a.close(w.id)); setMenu(null); }} className="flex h-9 w-full items-center gap-2 rounded-lg px-2.5 text-[13px] hover:bg-rose-500 hover:text-white"><Ico n="x" size={15} /> Close all windows</button>
        </div>
      )}
    </>
  );
}
