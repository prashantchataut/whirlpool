# Rules for this workspace

1. **Stack lock.** Vite, React, Tailwind. Do not swap frameworks. Do not edit `package.json` or `vite.config.ts` by hand; use `npm install`.
2. **Honest labels.** The workspace is a simulation. Captures of the real program are labelled as captures. Never describe a render as a screenshot of Windows. No claim beyond what was verified.
3. **Assets.** No pictures from 4kwallpapers.com (403 to automation, personal-use-only). Generated or properly licensed art only, listed in `src/os/data.ts`.
4. **Motion.** Animate `transform` and `opacity` only. One deliberate exception: the Dynamic Island shell springs its width, height and radius (max 392 x 190 px, `contain: layout style`, absolutely positioned contents) because the brief asks for a morphing pill; nothing else may do this. Springs via `--ease-spring`. Respect `prefers-reduced-motion`. Canvas loops pause off-screen and in hidden tabs.
5. **Accessibility.** Real buttons, visible focus, `role="slider"` with keys, `aria-pressed` / `aria-checked`, `inert` on off-screen panel pages. Row height 52 px in settings, `tabular-nums` on numbers.
6. **Chameleon.** New surfaces read `--wp-*` variables; never hard-code an accent. Text on accent uses `--wp-on-accent`.
7. **Preview close.** A `×` or middle-click on a preview card closes that instance and must never focus or raise a window.
8. **Secrets.** Tokens never go in files, commits or remotes. Use them only through a per-command header.
9. **Git.** Author `prashantchataut <prashantchataut@users.noreply.github.com>`. No `Co-authored-by` or bot trailers.
10. **Hand-off.** Update `CONTINUITY.md` with every architectural change, asset and UX fix.
