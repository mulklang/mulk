# `04` — Physical Units, Tensors & Hard Real-Time (`v0.1`)

> **Status:** Normative (`0.1.0-alpha-4`) · **Related:** [RFC 0002](rfcs/0002-affine-units.md) · [RFC 0003](rfcs/0003-ffi-wcet-and-channels.md)

---

## 1. Compile-Time SI Dimensional & Affine Units

Every unit-suffixed literal carries a 6-component integer exponent vector `[L, M, T, I, Θ, A]` (Length, Mass, Time, Current, Temperature, Angle) checked at compile time with zero runtime overhead:

| Unit | Meaning | `[L, M, T, I, Θ, A]` |
| :--- | :--- | :--- |
| `m` / `Meters`, `km`, `mm` | Length | `[1, 0, 0, 0, 0, 0]` |
| `kg` | Mass | `[0, 1, 0, 0, 0, 0]` |
| `s`, `ms`, `us`, `ns` | Time | `[0, 0, 1, 0, 0, 0]` |
| `Hz` | Frequency | `[0, 0, -1, 0, 0, 0]` |
| `rad` / `Radians` | Angle | `[0, 0, 0, 0, 0, 1]` |
| `Nm` / `NewtonMeters` | Torque (`kg·m²/s²`) | `[2, 1, -2, 0, 0, 0]` |
| `NmPerRad` | Torsional stiffness | `[2, 1, -2, 0, 0, -1]` |
| `mPerS`, `radPerS` | Linear / angular velocity | `[1,0,-1,0,0,0]`, `[0,0,-1,0,0,1]` |
| `K`, `degC`/`TempC`, `degF`/`TempF`, `deltaC`/`DeltaC` | Thermodynamic & affine temperature | `[0, 0, 0, 0, 1, 0]` |

- **Addition/Subtraction (`+`, `-`) & Comparisons:** Dimensional operands must match (`[E0310]`). Affine temperature points (`TempC`, `TempF`) obey [RFC 0002](rfcs/0002-affine-units.md): adding two absolute temperatures (`Temp + Temp`) or invalid unit mixing fails with `[E0311]`, while `Temp - Temp -> Delta` and `Temp ± Delta -> Temp` preserve thermal offsets.
- **Multiplication (`*`) / Division (`/`):** Exponents add on `*` and subtract on `/`.
- **Spatial Coordinate Frames (`[E0313]`):** Typed vector quantities (`LidarFrame`, `BodyFrame`, `WorldFrame`) cannot mix directly; explicit `transform(v, from: FrameA, to: FrameB)` conversions are required.

---

## 2. Fixed-Shape `Tensor<[M, N], T>` & `on: npu0`

- Tensors encode static compile-time dimensions (`Tensor<[4, 16], f16>`).
- Matrix multiplication and elementwise operations verify shape compatibility at compile time (`[E0312]`).
- `on: npu0` / `on: gpu0` requires the target accelerator to appear in `allow: [...]` (`[E0501]`).

---

## 3. The 7-Rule Hard Real-Time Verifier (`every:` / `memory: noHeap`)

Tasks with `every: <deadline>` or `memory: noHeap` must pass all seven static rules:

1. `[E0401]` **No Heap Allocation:** No `alloc`, `Box`, `Vec`, or dynamic heap growth.
2. `[E0402]` **Bounded Loops Only:** Every `for` loop must have statically bounded `..<` or `..=` endpoints; `while` loops are disallowed.
3. `[E0403]` **No Recursion:** Call graph inside real-time tasks/functions must be acyclic (no direct or mutual recursion).
4. `[E0404]` **No Blocking Locks or Forking:** Mutex/condvar blocking (`lock`, `mutex`, `sleep`, `wait`) and structured concurrency blocks (`parallel`, `race`, `supervise`) are forbidden inside `every:` / `memory: noHeap`; use wait-free `latest ... or ...` or SPSC `Channel` rings.
5. `[E0405]` **No Unbounded Syscalls:** Blocking file/network/DNS syscalls are forbidden in hard-RT loops.
6. `[E0406]` **No Implicit Aborts:** Unchecked panics/div-by-zero traps are rejected where statically detectable.
7. `[E0407]` **Static WCET Budget & FFI Bounds:** Estimated worst-case execution time `WCET_est` must not exceed the `every:` deadline, and user C FFI imports reachable from `every:` require `@wcet(ns: N)` ([RFC 0003](rfcs/0003-ffi-wcet-and-channels.md)).

---

## 4. Task Scheduling (`every:` vs. One-Shot Tasks) & Wait-Free Channels

- **One-Shot Startup Tasks** (`task main ...` without `every:`): Execute **exactly once** at process startup before any periodic loop runs, even when the same module defines periodic `every:` tasks.
- **Periodic Control Tasks** (`task control every: <period> ...`): Execute repeatedly for `MULK_TICKS` iterations (defaulting to `1` when unset) at the configured periodic cadence.
- **Statement vs. Non-Blocking Channel Sends ([RFC 0003](rfcs/0003-ffi-wcet-and-channels.md)):** `send val to ch` traps cleanly if the C11 `_Atomic` SPSC ring is full or closed (preventing silent telemetry drops); `ch.send(val) -> bool` returns `false` when full so hard-RT callers handle backpressure without aborting.
