### Zero-Trust Debugging & Breakpoints (`MulkDbg`)

Set line breakpoints, conditional breakpoints (`i == 2`), hit-count breakpoints, logpoints (`value={x}`), function breakpoints, or trap exception breakpoints directly in any `.mlk` file:

* Press **`F5`** with zero `launch.json` setup (or pick **Debug Current File**).
* `MulkDbg` evaluates expressions live in Watch / Hover / Debug Console, displays **Inline Values** right inside your editor, and **auto-redacts `secret` variables** as `<REDACTED: secret>` unless `allowSecrets: true`.

[Debug Active File](command:mulk.debugFile)
