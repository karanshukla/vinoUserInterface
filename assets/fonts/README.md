`Inter-{Regular,Medium,SemiBold,Bold}.ttf` are static Latin-subset instances of Inter (weights 400, 500, 600, 700), generated with `fontTools.varLib.instancer`.

`JetBrainsMono-Regular.ttf` is a matching Latin-subset of JetBrains Mono Regular created with `pyftsubset`. Monospace is used only for file paths and commands; all other UI text uses Inter.

Neither subset includes symbols outside the Latin range. egui falls back to its built-in fonts for missing glyphs, and glyphs missing from all loaded fonts panic in tests, so verify symbols before using them in UI text (`"…"`, `"•"`, `"·"`, and `"×"` are safe).
