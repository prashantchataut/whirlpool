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
    }, { threshold: 0.08, rootMargin: "0px 0px -4% 0px" });
    io.observe(el);
    return () => io.disconnect();
  }, []);
  return <div id={id} ref={ref} className={`reveal ${className}`} style={{ "--d": `${delay}ms` } as CSSProperties}>{children}</div>;
}

/** Flat card: #12141c surface, one hairline. No gradients, no hover glow. */
export function Card({ children, className = "" }: { children: ReactNode; className?: string }) {
  return <div className={`rounded-2xl border border-white/[0.07] bg-[#12141c] ${className}`}>{children}</div>;
}
