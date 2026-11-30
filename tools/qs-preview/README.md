# qs-preview

Renders the real quick settings panel (`apps/settings/src/qs_view.rs`) over the Sakura Serenity
wallpaper at 1440x900 and writes a PNG. It includes the panel, icon, design and theme modules by
path, so what you see is the code the Windows build runs, minus the Windows glue in `quick.rs`.

```
# Linux, with Xvfb and Mesa:  Xvfb :99 -screen 0 1440x900x24 &
cd tools/qs-preview && cargo build
cd ../.. && DISPLAY=:99 LIBGL_ALWAYS_SOFTWARE=1 tools/qs-preview/target/debug/qs-preview \
    --out screenshots/qs-main.jpg [--page wifi|bt|hotspot|cast] [--clicks "x,y;x,y"] [--scroll 150]
```

Events the panel would send to Windows are printed as `EVENT ...`, followed by the final state.
