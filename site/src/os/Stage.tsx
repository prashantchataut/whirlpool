import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { ScaleCtx } from "./apps";
import { cx } from "./ui";

/** Renders children on a fixed virtual canvas (default 1440x900) scaled to the width of its container. */
export function ScaledStage({ children, className, w = 1440, h = 900 }: { children: ReactNode; className?: string; w?: number; h?: number }) {
  const ref = useRef<HTMLDivElement>(null);
  const [k, setK] = useState(0.4);
  useLayoutEffect(() => {
    const el = ref.current!;
    const ro = new ResizeObserver(() => setK(el.clientWidth / w));
    ro.observe(el);
    setK(el.clientWidth / w || 0.4);
    return () => ro.disconnect();
  }, [w]);
  return (
    <div ref={ref} className={cx("relative overflow-hidden", className)} style={{ aspectRatio: `${w} / ${h}` }}>
      <ScaleCtx.Provider value={k}>
        <div className="absolute left-0 top-0 origin-top-left" style={{ width: w, height: h, transform: `scale(${k})` }}>
          {children}
        </div>
      </ScaleCtx.Provider>
    </div>
  );
}
