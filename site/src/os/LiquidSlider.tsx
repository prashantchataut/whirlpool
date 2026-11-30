import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent as RPE } from "react";
import { Ico } from "./Icons";

const THUMB = 38;
const PAD = 4;

/**
 * Liquid-glass slider. The fill is a full-width pill that translates (never scales, so the cap stays round),
 * the thumb is a refractive glass bead that swells under the finger. Colour comes from the wallpaper accent.
 */
export function LiquidSlider({
  value,
  onChange,
  label,
  icon,
  onIconClick,
  dim,
  min = 0,
}: {
  value: number;
  onChange: (v: number) => void;
  label: string;
  icon: string;
  onIconClick?: () => void;
  dim?: boolean;
  min?: number;
}) {
  const track = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(300);
  const [drag, setDrag] = useState(false);
  const [hover, setHover] = useState(false);

  useEffect(() => {
    const el = track.current!;
    const ro = new ResizeObserver(() => setW(el.offsetWidth || 300));
    ro.observe(el);
    setW(el.offsetWidth || 300);
    return () => ro.disconnect();
  }, []);

  const v = Math.max(0, Math.min(1, (value - min) / (100 - min)));
  const x = PAD + v * (w - THUMB - PAD * 2);

  const fromPointer = (e: RPE) => {
    const r = track.current!.getBoundingClientRect();
    const f = (e.clientX - r.left) / r.width;
    const nv = (f * w - PAD - THUMB / 2) / (w - THUMB - PAD * 2);
    onChange(Math.round(min + Math.max(0, Math.min(1, nv)) * (100 - min)));
  };
  const key = (e: KeyboardEvent) => {
    const step = e.shiftKey ? 10 : 2;
    const map: Record<string, number> = { ArrowRight: value + step, ArrowUp: value + step, ArrowLeft: value - step, ArrowDown: value - step, PageUp: value + 10, PageDown: value - 10, Home: min, End: 100 };
    if (e.key in map) {
      e.preventDefault();
      onChange(Math.max(min, Math.min(100, map[e.key])));
    }
  };

  const fillShift = x + THUMB / 2 - w;
  return (
    <div className="flex items-center gap-3">
      <div
        ref={track}
        role="slider"
        tabIndex={0}
        aria-label={label}
        aria-valuemin={min}
        aria-valuemax={100}
        aria-valuenow={value}
        aria-valuetext={`${value}%`}
        onKeyDown={key}
        onPointerDown={(e) => {
          (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
          setDrag(true);
          fromPointer(e);
        }}
        onPointerMove={(e) => drag && fromPointer(e)}
        onPointerUp={() => setDrag(false)}
        onPointerCancel={() => setDrag(false)}
        onPointerEnter={() => setHover(true)}
        onPointerLeave={() => setHover(false)}
        className="relative h-[46px] flex-1 cursor-pointer touch-none select-none rounded-full outline-offset-2"
        style={{
          background: "linear-gradient(180deg, rgba(255,255,255,.05), rgba(255,255,255,.09))",
          boxShadow: "inset 0 2px 5px rgba(0,0,0,.4), inset 0 -1px 0 rgba(255,255,255,.12), 0 0 0 1px rgba(255,255,255,.08)",
          backdropFilter: "blur(14px) saturate(150%)",
          WebkitBackdropFilter: "blur(14px) saturate(150%)",
        }}
      >
        <div className="absolute inset-0 overflow-hidden rounded-full">
          <div
            className="absolute inset-0 rounded-full"
            style={{
              transform: `translate3d(${fillShift}px,0,0)`,
              transition: drag ? "none" : "transform .28s var(--ease-out-expo)",
              background: "linear-gradient(180deg, rgba(var(--wp-accent-rgb),.98) 0%, rgba(var(--wp-accent-rgb),.74) 100%)",
              boxShadow: "inset 0 1.5px 0 rgba(255,255,255,.5), inset 0 -8px 14px rgba(0,0,0,.14)",
              opacity: dim ? 0.45 : 1,
            }}
          >
            <div className="pointer-events-none absolute inset-x-5 top-[3px] h-[10px] rounded-full opacity-60" style={{ background: "linear-gradient(180deg, rgba(255,255,255,.5), transparent)" }} />
          </div>
        </div>
        <div className="absolute left-0 top-1/2 -mt-[19px]" style={{ transform: `translate3d(${x}px,0,0)`, transition: drag ? "none" : "transform .28s var(--ease-out-expo)" }}>
          <button
            type="button"
            tabIndex={-1}
            aria-label={onIconClick ? `${label} toggle` : undefined}
            onClick={(e) => { e.stopPropagation(); onIconClick?.(); }}
            onPointerDown={(e) => onIconClick && e.stopPropagation()}
            className="flex items-center justify-center rounded-full text-white"
            style={{
              width: THUMB,
              height: THUMB,
              transform: drag ? "scale(1.22, 1.08)" : hover ? "scale(1.06)" : "scale(1)",
              transition: "transform .38s var(--ease-spring)",
              background: "linear-gradient(180deg, rgba(255,255,255,.42), rgba(255,255,255,.16))",
              backdropFilter: "blur(8px) saturate(220%) brightness(1.25)",
              WebkitBackdropFilter: "blur(8px) saturate(220%) brightness(1.25)",
              border: "1px solid rgba(255,255,255,.6)",
              boxShadow: "inset 0 1.5px 0 rgba(255,255,255,.9), inset 0 -7px 10px rgba(255,255,255,.12), 0 8px 18px rgba(0,0,0,.38), 0 0 0 .5px rgba(0,0,0,.25)",
              filter: "drop-shadow(0 0 0 transparent)",
            }}
          >
            <Ico n={icon} size={18} sw={2} />
          </button>
        </div>
      </div>
      <span className="tnum w-9 text-right text-[12.5px] font-medium text-white/70">{value}%</span>
    </div>
  );
}
