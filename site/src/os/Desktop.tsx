import { useRef } from "react";
import { EdgeEffect } from "./Effects";
import { Island } from "./Island";
import { WallpaperLayer } from "./Live";
import { useWallpaperPalette } from "./palette";
import { QuickSettings } from "./QuickSettings";
import { useOS } from "./store";
import { Taskbar } from "./Taskbar";
import { WindowFrame } from "./Window";
import { cx } from "./ui";

/** The whole shell: wallpaper, windows, ambient edge effect, taskbar, quick settings. Fills its positioned parent. */
export function Desktop({ primary = false, className }: { primary?: boolean; className?: string }) {
  const { s, a } = useOS();
  const ref = useRef<HTMLDivElement>(null);
  const pal = useWallpaperPalette(s.wallpaper, ref, { primary, chameleon: s.chameleon, glass: s.glassStrength });
  const dim = ((100 - s.brightness) / 100) * 0.8;
  return (
    <div
      ref={ref}
      className={cx("wp-root absolute inset-0 select-none overflow-hidden bg-black", className)}
      onPointerDown={(e) => s.qsOpen && !(e.target as HTMLElement).closest("[data-qs]") && a.toggleQs(false)}
    >
      <WallpaperLayer id={s.wallpaper} palette={pal} quality={primary ? 1.5 : 1} paused={s.ecoMode} />
      <div className="absolute inset-0 overflow-hidden">
        {s.windows.map((w) => (
          <WindowFrame key={w.id} win={w} focused={s.focusId === w.id && !w.minimized} hidden={!!s.peekId && s.peekId !== w.id} peeked={s.peekId === w.id} />
        ))}
      </div>
      <div className="pointer-events-none absolute inset-0 z-[50] mix-blend-multiply" style={{ background: "rgb(255,188,120)", opacity: s.nightLight ? 0.5 : 0, transition: "opacity .6s ease" }} />
      <EdgeEffect id={s.effect} charging={s.charging} nonce={s.effectNonce} />
      <Island />
      <Taskbar />
      <QuickSettings />
      <div className="pointer-events-none absolute inset-0 z-[90] bg-black" style={{ opacity: dim, transition: "opacity .15s linear" }} />
    </div>
  );
}
