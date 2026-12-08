# RFC 0002 — Affine Physical Units & Temperature / Position Semantics (`P1-15`)

- **Status:** Implemented (`0.1.0-alpha-4` / Round 4b)
- **Motivation:** Affine physical quantities (temperature scales `degC`/`degF`/`K`, clock timestamps `EpochNs`, Cartesian positions `WorldPos`) differ fundamentally from linear vector quantities (`Meters`, `Seconds`, `Radians`). Adding `20.0.degC + 20.0.degC` is dimensionally meaningless, whereas subtracting two temperatures yields a temperature difference (`DeltaCelsius`), and adding a temperature difference to a temperature yields a new temperature.

## Proposed Semantics

1. **Point (Affine) vs Displacement (Vector) Types:**
   - **Affine Point (`TempC`, `EpochTime`, `Pos1D<Frame>`):** Does **not** support `Point + Point` (`[E0311]`) or scalar multiplication `Point * k` (`[E0311]`).
   - **Displacement (`DeltaC`, `Duration`, `Delta1D<Frame>`):** Supports `Delta + Delta`, `Delta - Delta`, and `Delta * scalar`.
2. **Permitted Cross-Operators:**
   - `TempC - TempC -> DeltaC`
   - `TempC + DeltaC -> TempC`
   - `TempC - DeltaC -> TempC`
   - Explicit conversion helpers `toKelvin(t: TempC) -> Kelvin` (affine offset `+ 273.15`) and `toCelsius(k: Kelvin) -> TempC`.
3. **Compiler Behavior:**
   - `.degC` / `TempC` and `.degF` / `TempF` store internal Kelvin (`f64`), rejecting `Point + Point`, `Point * k`, `Point / k`, and unannotated `TempC` ↔ `Kelvin` mixing with `[E0311]`.
   - Subtraction `TempC - TempC` produces a linear temperature difference `DeltaC` / `Kelvin`; `TempC + DeltaC` and `TempC - DeltaC` produce `TempC`.
   - `toKelvin(t)` and `toCelsius(k)` explicitly convert between affine points and linear Kelvin temperatures.
   - Any unrecognized physical unit suffix continues to be rejected cleanly with `[E0311]`.
