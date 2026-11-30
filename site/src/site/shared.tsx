import { useEffect, useRef, type CSSProperties, type ReactNode } from "react";
export { Ico } from "../os/Icons";
export { Pill } from "../os/ui";

/** Compositor-only entrance: opacity and translateY, once. */
export function Reveal({ children, delay = 0, className = "", id }: { children: ReactNode; delay?: number; className?: string; id?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current!;
    const io = new IntersectionObserver(([e]) => {
      if (e.isIntersecting) { el.classList.add("in"); io.disconnect(); }
    }, { threshold: 0.12, rootMargin: "0px 0px -6% 0px" });
    io.observe(el);
    return () => io.disconnect();
  }, []);
  return <div id={id} ref={ref} className={`reveal ${className}`} style={{ "--d": `${delay}ms` } as CSSProperties}>{children}</div>;
}

/** Specular card with a cursor-following sheen. */
export function GlassCard({ children, className = "", inner = "" }: { children: ReactNode; className?: string; inner?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  return (
    <div
      ref={ref}
      onPointerMove={(e) => {
        const r = ref.current!.getBoundingClientRect();
        ref.current!.style.setProperty("--mx", `${e.clientX - r.left}px`);
        ref.current!.style.setProperty("--my", `${e.clientY - r.top}px`);
      }}
      className={`group/card relative overflow-hidden rounded-3xl border border-white/[0.08] bg-gradient-to-b from-white/[0.055] to-white/[0.015] p-6 shadow-[inset_0_1px_0_rgba(255,255,255,0.08)] ${className}`}
    >
      <div className="pointer-events-none absolute inset-0 opacity-0 transition-opacity duration-500 group-hover/card:opacity-100" style={{ background: "radial-gradient(420px circle at var(--mx,50%) var(--my,0%), rgba(var(--wp-accent-rgb),.10), transparent 60%)" }} />
      <div className={`relative h-full ${inner}`}>{children}</div>
    </div>
  );
}
