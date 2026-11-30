import { useRef } from "react";
import { AppGlyph, AppView, appTitle, useScale } from "./apps";
import { Ico } from "./Icons";
import { useOS, type Win } from "./store";
import { cx } from "./ui";

export function WindowFrame({ win, focused, hidden, peeked }: { win: Win; focused: boolean; hidden: boolean; peeked: boolean }) {
  const { a } = useOS();
  const scale = useScale();
  const el = useRef<HTMLDivElement>(null);
  const drag = useRef<{ sx: number; sy: number; ox: number; oy: number; x: number; y: number } | null>(null);
  const t = (x: number, y: number) => `translate3d(${x}px,${y}px,0)`;

  const down = (e: React.PointerEvent) => {
    if ((e.target as HTMLElement).closest("button") || win.maxed) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag.current = { sx: e.clientX, sy: e.clientY, ox: win.x, oy: win.y, x: win.x, y: win.y };
  };
  const move = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d || !el.current) return;
    d.x = d.ox + (e.clientX - d.sx) / scale;
    d.y = Math.max(0, d.oy + (e.clientY - d.sy) / scale);
    el.current.style.transform = t(d.x, d.y);
  };
  const up = () => {
    const d = drag.current;
    drag.current = null;
    if (d) a.move(win.id, d.x, d.y);
  };

  const gone = win.minimized && !peeked;
  return (
    <div
      ref={el}
      data-win={win.id}
      onPointerDown={() => !focused && a.focus(win.id)}
      className={cx("glass-window absolute left-0 top-0 flex flex-col overflow-hidden rounded-xl", focused && "ring-1 ring-white/15")}
      style={{
        ["--win-t" as string]: win.maxed ? t(0, 0) : t(win.x, win.y),
        transform: gone ? `${win.maxed ? t(0, 0) : t(win.x, win.y + 40)} scale(.9)` : win.maxed ? t(0, 0) : t(win.x, win.y),
        width: win.maxed ? "100%" : win.w,
        height: win.maxed ? "calc(100% - 56px)" : win.h,
        zIndex: peeked ? 9000 : win.z,
        opacity: gone || hidden ? 0 : 1,
        pointerEvents: gone || hidden ? "none" : "auto",
        animation: "win-in .32s var(--ease-out-expo) backwards",
        transition: drag.current ? "none" : "opacity .22s ease, transform .3s var(--ease-out-expo), width .3s var(--ease-out-expo), height .3s var(--ease-out-expo)",
        boxShadow: peeked ? "0 0 0 2px rgb(var(--wp-accent-rgb)), 0 30px 80px -20px rgba(0,0,0,.8)" : undefined,
      }}
    >
      <div onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up} onDoubleClick={() => a.toggleMax(win.id)} className="flex h-10 shrink-0 cursor-default select-none items-center gap-2.5 border-b border-white/[0.07] bg-white/[0.03] pl-3 touch-none">
        <AppGlyph app={win.app} size={10} />
        <span className={cx("min-w-0 flex-1 truncate text-[12.5px] font-medium", focused ? "text-white/90" : "text-white/50")}>{appTitle(win)}</span>
        <div className="flex h-full">
          <button aria-label="Minimize" onClick={() => a.minimize(win.id)} className="flex w-11 items-center justify-center text-white/60 hover:bg-white/10 hover:text-white"><Ico n="min" size={14} /></button>
          <button aria-label={win.maxed ? "Restore" : "Maximize"} onClick={() => a.toggleMax(win.id)} className="flex w-11 items-center justify-center text-white/60 hover:bg-white/10 hover:text-white"><Ico n="max" size={12} /></button>
          <button aria-label="Close" onClick={() => a.close(win.id)} className="flex w-11 items-center justify-center text-white/60 hover:bg-rose-500 hover:text-white"><Ico n="x" size={15} /></button>
        </div>
      </div>
      <div className="relative min-h-0 flex-1">
        <AppView w={win} />
      </div>
    </div>
  );
}
