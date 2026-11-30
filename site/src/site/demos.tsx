import { useEffect, useRef, useState } from "react";
import { AppGlyph } from "../os/apps";
import { EFFECTS, WALLPAPERS, WP_BY_ID, type EffectId } from "../os/data";
import { EdgeEffect } from "../os/Effects";
import { Ico, Pill } from "./shared";
import { WallpaperLayer } from "../os/Live";
import { useWallpaperPalette } from "../os/palette";
import { QuickSettings } from "../os/QuickSettings";
import { MiniMonitor } from "../os/Settings";
import { ScaledStage } from "../os/Stage";
import { OSProvider, useOS } from "../os/store";
import { PinnedFlyout } from "../os/Taskbar";
import { cx } from "../os/ui";

/** Card 1: the real Quick Settings component, on a wallpaper the visitor can swap. */
function QsInner() {
  const { s, a } = useOS();
  const ref = useRef<HTMLDivElement>(null);
  const pal = useWallpaperPalette(s.wallpaper, ref);
  const picks = ["live-gotham", "live-verse", "live-aurora", "noir-crimson"];
  return (
    <div ref={ref} className="wp-root relative h-full min-h-[440px] overflow-hidden rounded-2xl border border-white/10">
      <WallpaperLayer id={s.wallpaper} palette={pal} />
      <div className="absolute inset-0 bg-gradient-to-t from-black/40 to-transparent" />
      <div className="relative flex h-full items-center justify-center p-4">
        <QuickSettings inline />
      </div>
      <div className="absolute left-3 top-3 flex gap-1.5 rounded-full bg-black/35 p-1 backdrop-blur-md" role="group" aria-label="Preview wallpaper">
        {picks.map((id) => (
          <button key={id} aria-label={WP_BY_ID[id].name} aria-pressed={s.wallpaper === id} title={WP_BY_ID[id].name} onClick={() => a.setWallpaper(id)} className="h-6 w-6 overflow-hidden rounded-full outline-offset-2 transition-transform hover:scale-110" style={{ boxShadow: s.wallpaper === id ? "0 0 0 2px #fff" : "0 0 0 1px rgba(255,255,255,.3)", background: `rgb(${WP_BY_ID[id].palette.accent.join(",")})` }} />
        ))}
      </div>
    </div>
  );
}
export const QuickSettingsDemo = () => (
  <OSProvider embedded windows={false} wallpaper="live-verse">
    <QsInner />
  </OSProvider>
);

/** Card 2: three browser windows and their preview strip. Close one with × or middle-click and the rest reflow. */
function PreviewInner() {
  const { s, a } = useOS();
  const did = useRef(false);
  useEffect(() => { if (!did.current) { did.current = true; a.open("browser"); a.open("browser"); a.set({ qsOpen: false }); } }, [a]);
  const count = s.windows.filter((w) => w.app === "browser").length;
  const ref = useRef<HTMLDivElement>(null);
  const pal = useWallpaperPalette(s.wallpaper, ref);
  return (
    <div className="relative">
      <ScaledStage w={520} h={270} className="rounded-2xl border border-white/10 bg-black">
        <div ref={ref} className="wp-root absolute inset-0">
          <WallpaperLayer id={s.wallpaper} palette={pal} />
          <div className="glass-dock absolute inset-x-0 bottom-0 flex h-14 items-center justify-center gap-2">
            <AppGlyph app="browser" size={18} />
            <AppGlyph app="terminal" size={18} />
            <AppGlyph app="notes" size={18} />
          </div>
          <PinnedFlyout app="browser" left={14} />
          {count === 0 && (
            <div className="absolute inset-x-0 bottom-[70px] flex justify-center">
              <button onClick={() => { a.open("browser"); a.open("browser"); }} className="glass-flyout h-9 rounded-full px-4 text-[13px] font-medium">Reopen two windows</button>
            </div>
          )}
        </div>
      </ScaledStage>
    </div>
  );
}
export const PreviewDemo = () => (
  <OSProvider embedded windows={false} wallpaper="live-gotham" qsOpen={false}>
    <PreviewInner />
  </OSProvider>
);

/** Card 3: the real effect renderer and the preview monitor from Settings. */
function EngineInner() {
  const { s, a } = useOS();
  return (
    <div>
      <MiniMonitor className="mb-3" />
      <div className="flex flex-wrap gap-1.5" role="radiogroup" aria-label="Ambient effect">
        {EFFECTS.filter((e) => e.id !== "off").map((e) => (
          <button key={e.id} role="radio" aria-checked={s.effect === e.id} onClick={() => a.set({ effect: e.id as EffectId })} className={cx("h-8 rounded-full px-3 text-[12.5px] font-medium transition-colors", s.effect === e.id ? "text-[var(--wp-on-accent)]" : "bg-white/[0.07] text-white/70 hover:bg-white/12")} style={s.effect === e.id ? { background: "rgb(var(--wp-accent-rgb))" } : undefined}>
            {e.name}
          </button>
        ))}
      </div>
    </div>
  );
}
export const EngineDemo = () => (
  <OSProvider embedded windows={false} wallpaper="live-aurora">
    <EngineInner />
  </OSProvider>
);

/** Card 4: the vault. Clicking a card applies it to the hero above. */
export function VaultCarousel({ current, onPick }: { current: string; onPick: (id: string) => void }) {
  const row = useRef<HTMLDivElement>(null);
  const [edge, setEdge] = useState({ l: true, r: false });
  const upd = () => {
    const el = row.current!;
    setEdge({ l: el.scrollLeft < 8, r: el.scrollLeft + el.clientWidth >= el.scrollWidth - 8 });
  };
  const by = (d: number) => row.current?.scrollBy({ left: d * 320, behavior: "smooth" });
  return (
    <div className="relative">
      <div ref={row} onScroll={upd} className="no-scrollbar -mx-6 flex snap-x snap-mandatory gap-3 overflow-x-auto px-6 pb-1">
        {WALLPAPERS.map((w) => (
          <button key={w.id} onClick={() => onPick(w.id)} aria-pressed={current === w.id} className="group relative aspect-[16/10] w-[300px] shrink-0 snap-start overflow-hidden rounded-2xl text-left outline-offset-2 transition-transform duration-300 hover:-translate-y-0.5" style={{ boxShadow: current === w.id ? "0 0 0 2px rgb(var(--wp-accent-rgb))" : "0 0 0 1px rgba(255,255,255,.1)" }}>
            {w.img ? <img src={w.img} alt={w.name} loading="lazy" className="h-full w-full object-cover transition-transform duration-700 group-hover:scale-[1.04]" /> : <div className="h-full w-full" style={{ background: w.css }} />}
            <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/90 to-transparent p-3 pt-10">
              <div className="text-[13px] font-semibold leading-4">{w.name}</div>
              <div className="mt-0.5 text-[11.5px] leading-4 text-white/60">{w.blurb}</div>
            </div>
            {w.live && <span className="absolute left-3 top-3"><Pill tone="live">Live</Pill></span>}
            {current === w.id && <span className="absolute right-3 top-3 rounded-full px-2 py-0.5 text-[10.5px] font-semibold text-[var(--wp-on-accent)]" style={{ background: "rgb(var(--wp-accent-rgb))" }}>On hero</span>}
          </button>
        ))}
      </div>
      <div className="mt-4 flex items-center justify-between">
        <p className="text-[12.5px] text-white/45">Click any wallpaper to apply it to the desktop above.</p>
        <div className="flex gap-1.5">
          <button aria-label="Previous" disabled={edge.l} onClick={() => by(-1)} className="flex h-9 w-9 items-center justify-center rounded-full bg-white/[0.07] hover:bg-white/12 disabled:opacity-30"><Ico n="chevL" size={16} sw={2.2} /></button>
          <button aria-label="Next" disabled={edge.r} onClick={() => by(1)} className="flex h-9 w-9 items-center justify-center rounded-full bg-white/[0.07] hover:bg-white/12 disabled:opacity-30"><Ico n="chevR" size={16} sw={2.2} /></button>
        </div>
      </div>
    </div>
  );
}

export { EdgeEffect };
