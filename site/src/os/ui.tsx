import type { ReactNode } from "react";
import { Ico } from "./Icons";

export const cx = (...a: (string | false | null | undefined)[]) => a.filter(Boolean).join(" ");

export function Switch({ on, onChange, label, disabled }: { on: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!on)}
      className="relative h-6 w-[42px] shrink-0 rounded-full disabled:opacity-40"
      style={{
        background: on ? "rgb(var(--wp-accent-rgb))" : "rgba(255,255,255,.16)",
        boxShadow: "inset 0 1px 2px rgba(0,0,0,.35), inset 0 -1px 0 rgba(255,255,255,.1)",
        transition: "background-color .25s var(--ease-out-expo)",
      }}
    >
      <span
        className="absolute left-[3px] top-[3px] h-[18px] w-[18px] rounded-full bg-white"
        style={{ transform: on ? "translate3d(18px,0,0)" : "none", transition: "transform .35s var(--ease-spring)", boxShadow: "0 1px 3px rgba(0,0,0,.4), inset 0 -1px 1px rgba(0,0,0,.1)" }}
      />
    </button>
  );
}

export function IconBtn({ n, label, onClick, className, size = 16, children }: { n?: string; label: string; onClick?: () => void; className?: string; size?: number; children?: ReactNode }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className={cx("flex h-8 w-8 items-center justify-center rounded-lg text-white/75 transition-colors hover:bg-white/10 hover:text-white active:bg-white/15", className)}
    >
      {n ? <Ico n={n} size={size} /> : children}
    </button>
  );
}

export function Segmented<T extends string>({ value, options, onChange, label }: { value: T; options: { id: T; label: string }[]; onChange: (v: T) => void; label: string }) {
  return (
    <div role="radiogroup" aria-label={label} className="flex rounded-lg bg-black/30 p-[3px] hair">
      {options.map((o) => (
        <button
          key={o.id}
          role="radio"
          aria-checked={value === o.id}
          onClick={() => onChange(o.id)}
          className={cx("h-7 rounded-md px-3 text-[12.5px] font-medium transition-colors", value === o.id ? "text-[var(--wp-on-accent)] shadow-sm" : "text-white/65 hover:text-white")}
          style={value === o.id ? { background: "rgb(var(--wp-accent-rgb))" } : undefined}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Group({ title, children, className }: { title?: string; children: ReactNode; className?: string }) {
  return (
    <section className={cx("mb-6", className)}>
      {title && <h3 className="mb-2 px-1 text-[11.5px] font-semibold uppercase tracking-[0.08em] text-white/45">{title}</h3>}
      <div className="divide-y divide-white/[0.06] overflow-hidden rounded-xl border border-white/[0.08] bg-white/[0.04]">{children}</div>
    </section>
  );
}

export function Row({ title, desc, children, icon }: { title: string; desc?: string; children?: ReactNode; icon?: string }) {
  return (
    <div className="flex min-h-[52px] items-center gap-3 px-4 py-2">
      {icon && <Ico n={icon} size={18} className="shrink-0 text-white/55" />}
      <div className="min-w-0 flex-1">
        <div className="text-[13.5px] font-medium leading-5 text-white/95">{title}</div>
        {desc && <div className="text-[12px] leading-4 text-white/50">{desc}</div>}
      </div>
      {children && <div className="flex shrink-0 items-center gap-2">{children}</div>}
    </div>
  );
}

export function Pill({ children, tone = "neutral" }: { children: ReactNode; tone?: "neutral" | "accent" | "live" }) {
  return (
    <span
      className={cx("inline-flex h-[18px] items-center rounded-full px-1.5 text-[10px] font-semibold uppercase tracking-wide", tone === "neutral" && "bg-white/10 text-white/70", tone === "live" && "bg-rose-500 text-white")}
      style={tone === "accent" ? { background: "rgba(var(--wp-accent-rgb),.22)", color: "rgb(var(--wp-accent-rgb))" } : undefined}
    >
      {children}
    </span>
  );
}
