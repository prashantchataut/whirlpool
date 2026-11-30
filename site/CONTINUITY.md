# Continuity (web workspace and showcase)

Living hand-off. Read first, update last. Rules are in `RULES.md`.

## What this is

A Vite + React 19 + Tailwind 4 app (stack unchanged) with two routes, switched by hash:

- `#/` the showcase site (`src/site/`)
- `#/workspace` the full-screen **Whirlpool web workspace**, a browser simulation of the shell (`src/os/`)

The workspace is a design simulation. It is **not** the native Windows program (Rust, `apps/dock`, `apps/settings`). Nothing here changes the Rust code.

## Layout

| Path | Role |
| --- | --- |
| `src/os/store.tsx` | Reducer + actions: windows, Wi-Fi, Bluetooth, sliders, effect, taskbar prefs. Persists to localStorage (primary workspace only). |
| `src/os/palette.ts` | `useWallpaperPalette`: samples the picture on an offscreen canvas (64x40), HSL-clamps a surface tint, accent and glow, publishes `--wp-tint-rgb`, `--wp-accent-rgb`, `--wp-glow-rgb`, `--wp-on-accent`, `--wp-surface-glass` on the root element (and `:root` when primary). |
| `src/os/Live.tsx` | `WallpaperLayer`: poster + canvas shaders (rain and lightning, halftone embers, aurora, glass rain). Pauses off-screen / hidden tab; off under reduced motion. |
| `src/os/Effects.tsx` | `EdgeEffect`: Glow Edge (default), Aurora, Pulse Halo, Prism Silk. Only transform/opacity animate. |
| `src/os/LiquidSlider.tsx` | Brightness and volume slider (translate-only fill, glass bead, keyboard + ARIA). |
| `src/os/QuickSettings.tsx` | Chameleon glass panel; split-pill Wi-Fi/Bluetooth tiles; sliding inline Wi-Fi and Bluetooth sub-pages. |
| `src/os/Taskbar.tsx` | Dock, tray, hover preview flyout (all instances, live thumbnails, `×` per card, middle-click close, FLIP reflow, peek). |
| `src/os/Settings.tsx` | Settings app: `w-60` mica sidebar with search, seven pages, live preview monitor, gallery with filters. |
| `src/site/*` | Showcase: hero in a bezel (live workspace), theme switcher, bento with real-component demos, captures, changes, download. |
| `scripts/shoot.mjs` | Playwright run at 1440x900: screenshots plus assertions (inline Wi-Fi, slider keys, `×` close, middle-click close). |

## Decisions

- **Wallpapers.** 4kwallpapers.com answers non-browser clients with a Cloudflare 403 (pages and images) and its policy is personal use only, so its pictures are **not** bundled or hotlinked. The twelve wallpapers are original generated artwork (about 1600 px wide, not native 4K) in two directions: Gotham-style noir and Spider-Verse-style comic neon, plus two gradients. The image generator refused prompts that depicted the licensed characters, so none are shown. To use licensed art locally, add a file under `src/assets/wp/` and an entry in `src/os/data.ts` (`img`).
- **Live wallpapers** are canvas shaders over a poster, not video. `Wallpaper.video` is supported if a licensed loop is supplied.
- **Charging effects.** Surge and the old second preset are gone. Default is Glow Edge, second is Aurora. Pulse Halo and Prism Silk are quiet extras.
- **Real captures** on the site (`src/assets/captures/`) come from the repository's `site/public/captures/desk/` and are labelled as Windows captures. The hero frame is labelled as a simulation.

## Verified

`tsc --noEmit`, `npm run build` (single file, about 4 MB), and `node scripts/shoot.mjs` all pass: inline Wi-Fi connect, tile sub-label update, slider keyboard, `×` closes only that instance without raising any window, flyout stays open, middle-click closes. Screenshots in `screenshots/`.

## Not done / next

- Native Rust parity (quick settings sub-pages, preview close button, Glow Edge default in `crates/whirlpool-config` and `apps/dock/src/charge.rs`). No Rust toolchain was available in this session, so nothing native was touched.
- Wi-Fi and Bluetooth are simulated data. No real radios.
- Wallpaper palette is sampled from the poster, so live shader colours do not feed back into it.
- A personal access token was pasted into the chat for this session. Revoke it.
