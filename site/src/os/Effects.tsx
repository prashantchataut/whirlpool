import { useEffect, useRef, useState, type CSSProperties } from "react";
import type { EffectId } from "./data";

const glow = (a: number) => `rgba(var(--wp-glow-rgb), ${a})`;
const acc = (a: number) => `rgba(var(--wp-accent-rgb), ${a})`;

/** A thin rotating light ring: blur wrapper, then ring mask, then a spinning conic square. Only transform animates. */
function Ring({ width, blur, opacity, gradient, speed, base }: { width: number; blur: number; opacity: number; gradient: string; speed: number; base?: string }) {
  const mask: CSSProperties = {
    padding: width,
    WebkitMask: "linear-gradient(#000 0 0) content-box exclude, linear-gradient(#000 0 0)",
    WebkitMaskComposite: "xor",
    mask: "linear-gradient(#000 0 0) content-box exclude, linear-gradient(#000 0 0)",
    maskComposite: "exclude",
  };
  return (
    <div className="absolute inset-0" style={{ filter: blur ? `blur(${blur}px)` : undefined, opacity }}>
      <div className="absolute inset-0 overflow-hidden" style={mask}>
        {base && <div className="absolute inset-0" style={{ background: base }} />}
        <div
          className="absolute left-1/2 top-1/2"
          style={{
            width: "max(2800px, 170vmax)",
            height: "max(2800px, 170vmax)",
            background: gradient,
            transform: "translate(-50%, -50%)",
            animation: `edge-rot ${speed}s linear infinite`,
            willChange: "transform",
          }}
        />
      </div>
    </div>
  );
}

function GlowEdge() {
  const g = `conic-gradient(from 0deg, transparent 0deg, ${glow(0)} 30deg, ${glow(0.95)} 110deg, ${acc(0.95)} 160deg, ${glow(0.35)} 215deg, transparent 260deg, transparent 360deg)`;
  return (
    <>
      <div className="absolute inset-0" style={{ boxShadow: `inset 0 0 140px 6px ${glow(0.2)}, inset 0 0 46px 0 ${glow(0.26)}`, animation: "edge-breathe 7s ease-in-out infinite" }} />
      <Ring width={54} blur={30} opacity={0.62} gradient={g} speed={14} base={glow(0.1)} />
      <Ring width={12} blur={8} opacity={0.85} gradient={g} speed={14} base={glow(0.14)} />
      <Ring width={1.5} blur={0} opacity={0.95} gradient={g} speed={14} base={glow(0.28)} />
    </>
  );
}

function Aurora() {
  const rib = (css: CSSProperties) => <div className="absolute rounded-[50%]" style={{ filter: "blur(48px)", mixBlendMode: "screen", willChange: "transform", ...css }} />;
  return (
    <>
      <div className="absolute inset-x-0 top-0 h-[55%]" style={{ background: `linear-gradient(180deg, ${glow(0.14)}, transparent)` }} />
      {rib({ left: "-10%", top: "-24%", width: "70%", height: "58%", background: `radial-gradient(closest-side, ${acc(0.62)}, transparent)`, animation: "aurora-a 19s ease-in-out infinite alternate" })}
      {rib({ left: "34%", top: "-30%", width: "72%", height: "54%", background: `radial-gradient(closest-side, ${glow(0.56)}, transparent)`, animation: "aurora-b 24s ease-in-out infinite alternate" })}
      {rib({ left: "10%", top: "-18%", width: "58%", height: "44%", background: "radial-gradient(closest-side, rgba(160,120,255,.42), transparent)", animation: "aurora-c 29s ease-in-out infinite alternate" })}
      <div className="absolute inset-0" style={{ boxShadow: `inset 0 1px 0 ${glow(0.4)}, inset 0 0 60px ${glow(0.1)}` }} />
    </>
  );
}

function PulseHalo() {
  return <div className="absolute inset-0" style={{ boxShadow: `inset 0 0 0 1.5px ${glow(0.55)}, inset 0 0 90px 4px ${glow(0.34)}`, animation: "halo-pulse 4s ease-in-out infinite", transformOrigin: "50% 50%" }} />;
}

function PrismSilk() {
  const sp = "conic-gradient(from 0deg, rgba(120,170,255,.9), rgba(190,140,255,.9), rgba(255,150,205,.9), rgba(255,205,150,.9), rgba(150,235,205,.9), rgba(120,170,255,.9))";
  return (
    <>
      <div className="absolute inset-0" style={{ boxShadow: "inset 0 0 120px rgba(255,255,255,.06)" }} />
      <Ring width={40} blur={22} opacity={0.5} gradient={sp} speed={26} />
      <Ring width={1.5} blur={0} opacity={0.75} gradient={sp} speed={26} />
    </>
  );
}

/** Ambient edge effect. Shows while charging; Preview plays a 4.5 s burst when the effect is otherwise hidden. */
export function EdgeEffect({ id, charging, nonce }: { id: EffectId; charging: boolean; nonce: number }) {
  const [burst, setBurst] = useState(false);
  const first = useRef(true);
  useEffect(() => {
    if (first.current) { first.current = false; return; }
    setBurst(true);
    const t = window.setTimeout(() => setBurst(false), 4500);
    return () => clearTimeout(t);
  }, [nonce]);
  if (id === "off" || (!charging && !burst)) return null;
  return (
    <div
      key={`${id}-${charging}-${burst}`}
      className="edge-anim pointer-events-none absolute inset-0 z-[55] overflow-hidden"
      style={!charging && burst ? { animation: "burst 4.5s ease-in-out both" } : { animation: "row-in .9s var(--ease-out-expo) both" }}
      aria-hidden
    >
      {id === "edge" && <GlowEdge />}
      {id === "aurora" && <Aurora />}
      {id === "pulse" && <PulseHalo />}
      {id === "prism" && <PrismSilk />}
    </div>
  );
}
