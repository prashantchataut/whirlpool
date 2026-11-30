import { useEffect, useRef, useState } from "react";
import { AppGlyph } from "../os/apps";
import { WALLPAPERS, WP_BY_ID } from "../os/data";
import { Island } from "../os/Island";
import { WallpaperLayer } from "../os/Live";
import { useWallpaperPalette } from "../os/palette";
import { QuickSettings } from "../os/QuickSettings";
import { ScaledStage } from "../os/Stage";
import { OSProvider, useOS } from "../os/store";
import { PinnedFlyout } from "../os/Taskbar";
import { cx } from "../os/ui";

/** Wallpaper picker chips: a swatch and a name. */
export function ThemeChips({ className = "" }: { className?: string }) {
  const { s, a } = useOS();
  return (
    <div className={cx("flex flex-wrap gap-1.5", className)} role="group" aria-label="Theme">
      {WALLPAPERS.map((w) => {
        const on = s.wallpaper === w.id;
        return (
          <button
            key={w.id}
            aria-pressed={on}
            onClick={() => a.setWallpaper(w.id)}
            className={cx("flex h-9 items-center gap-2 rounded-full border pl-2.5 pr-3.5 text-[13px] font-medium transition-[background-color,border-color,color,transform] duration-200 active:scale-[.97]", on ? "border-white/25 bg-white/[0.1] text-slate-50" : "border-white/[0.07] bg-white/[0.03] text-slate-400 hover:bg-white/[0.07] hover:text-slate-200")}
          >
            <span className="h-3.5 w-3.5 rounded-full" style={{ background: `rgb(${w.palette.accent.join(",")})`, boxShadow: "inset 0 0 0 1px rgba(255,255,255,.25)" }} />
            {w.short}
          </button>
        );
      })}
    </div>
  );
}

/* ───── Card 1: the island cycling through its states. Hover it for music and the shelf. ───── */
const REEL = ["Charging · Glow Edge", "Wi-Fi", "Bluetooth", "Charging · Aurora"] as const;
function ReelInner() {
  const { s, a } = useOS();
  const ref = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const pal = useWallpaperPalette(s.wallpaper, ref);
  const [i, setI] = useState(-1);
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const io = new IntersectionObserver(([e]) => setSeen(e.isIntersecting), { threshold: 0.35 });
    io.observe(root.current!);
    return () => io.disconnect();
  }, []);
  useEffect(() => {
    if (!seen) return;
    const play = (n: number) => {
      setI(n);
      if (n === 0) a.setEffect("edge");
      if (n === 1) a.triggerIslandNotification({ kind: "wifi", ssid: "Sakura_Studio_5G" });
      if (n === 2) a.triggerIslandNotification({ kind: "bt", name: "AirPods Pro", device: "earbuds", connected: true, battery: 92 });
      if (n === 3) a.setEffect("aurora");
    };
    let n = 0;
    play(0);
    const id = window.setInterval(() => play((n = (n + 1) % REEL.length)), 4200);
    return () => clearInterval(id);
  }, [seen, a]);
  return (
    <div ref={root}>
      <ScaledStage w={620} h={250} className="rounded-xl border border-white/[0.07] bg-black">
        <div ref={ref} className="wp-root absolute inset-0">
          <WallpaperLayer id={s.wallpaper} palette={pal} paused />
          <div className="absolute inset-0 bg-black/20" />
          <Island />
        </div>
      </ScaledStage>
      <ul className="mt-3 flex flex-wrap gap-x-4 gap-y-1 font-mono text-[11.5px]">
        {REEL.map((r, n) => (
          <li key={r} className={cx("transition-colors duration-300", n === i ? "text-slate-100" : "text-slate-500")}>{r}</li>
        ))}
      </ul>
    </div>
  );
}
export const IslandDemo = () => (
  <OSProvider embedded windows={false} wallpaper="sakura-serenity">
    <ReelInner />
  </OSProvider>
);

/* ───── Card 2: the real Quick Settings panel on a wallpaper the visitor can swap ───── */
function QsInner() {
  const { s } = useOS();
  const ref = useRef<HTMLDivElement>(null);
  const pal = useWallpaperPalette(s.wallpaper, ref);
  return (
    <div>
      <ScaledStage w={420} h={470} className="rounded-xl border border-white/[0.07] bg-black">
        <div ref={ref} className="wp-root absolute inset-0">
          <WallpaperLayer id={s.wallpaper} palette={pal} paused />
          <div className="absolute inset-0 flex items-center justify-center">
            <QuickSettings inline />
          </div>
        </div>
      </ScaledStage>
      <ThemeChips className="mt-3" />
    </div>
  );
}
export const QuickSettingsDemo = () => (
  <OSProvider embedded windows={false} wallpaper="shinkai-twilight">
    <QsInner />
  </OSProvider>
);

/* ───── Card 3: two browser windows and their preview strip. Close one with × or middle-click. ───── */
function PreviewInner() {
  const { s, a } = useOS();
  const did = useRef(false);
  useEffect(() => { if (!did.current) { did.current = true; a.open("browser"); a.open("browser"); a.set({ qsOpen: false }); } }, [a]);
  const count = s.windows.filter((w) => w.app === "browser").length;
  const ref = useRef<HTMLDivElement>(null);
  const pal = useWallpaperPalette(s.wallpaper, ref);
  return (
    <ScaledStage w={520} h={300} className="rounded-xl border border-white/[0.07] bg-black">
      <div ref={ref} className="wp-root absolute inset-0">
        <WallpaperLayer id={s.wallpaper} palette={pal} paused />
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
  );
}
export const PreviewDemo = () => (
  <OSProvider embedded windows={false} wallpaper="ghibli-meadow" qsOpen={false}>
    <PreviewInner />
  </OSProvider>
);

export { WP_BY_ID };
