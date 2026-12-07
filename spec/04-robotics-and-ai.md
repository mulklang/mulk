# `04` — Physical Units, Tensors & Hard Real-Time (`v0.1`)

## 1. Compile-Time SI Dimensional Units

Every unit-suffixed literal carries a 6-component integer exponent vector `[L, M, T, I, Θ, A]` (Length, Mass, Time, Current, Temperature, Angle) checked at compile time with zero runtime overhead:

| Unit | Meaning | `[L, M, T, I, Θ, A]` |
| :--- | :--- | :--- |
| `m` / `Meters` | Length | `[1, 0, 0, 0, 0, 0]` |
| `kg` | Mass | `[0, 1, 0, 0, 0, 0]` |
| `s`, `ms`, `us`, `ns` | Time | `[0, 0, 1, 0, 0, 0]` |
| `Hz` | Frequency | `[0, 0, -1, 0, 0, 0]` |
| `rad` / `Radians` | Angle | `[0, 0, 0, 0, 0, 1]` |
| `Nm` / `NewtonMeters` | Torque (`kg·m²/s²`) | `[2, 1, -2, 0, 0, 0]` |
| `NmPerRad` | Torsional stiffness | `[2, 1, -2, 0, 0, -1]` |
| `mPerS`, `radPerS` | Linear / angular velocity | `[1,0,-1,0,0,0]`, `[0,0,-1,0,0,1]` |

- **Addition/Subtraction (`+`, `-`) & Comparisons:** Operands must have identical dimension vectors; mismatches fail with `[E0310]`.
- **Multiplication (`*`) / Division (`/`):** Exponents add on `*` and subtract on `/`.
- **Scale Conversions:** Sub-multiples (`us` vs `ms` vs `s`) convert deterministically at compile time.

## 2. Fixed-Shape `Tensor<[M, N], T>` & `on: npu0`

- Tensors encode static compile-time dimensions (`Tensor<[4, 16], f16>`).
- Matrix multiplication and elementwise operations verify shape compatibility at compile time (`[E0312]`).
- `on: npu0` / `on: gpu0` requires the target accelerator to appear in `allow: [...]`.

## 3. The 7-Rule Hard Real-Time Verifier (`every:` / `memory: noHeap`)

Tasks with `every: <deadline>` or `memory: noHeap` must pass all seven static rules:

1. `[E0401]` **No Heap Allocation:** No `alloc`, `Box`, `Vec`, or dynamic heap growth.
2. `[E0402]` **Bounded Loops Only:** Every `for` loop must have statically bounded `..<` or `..=` endpoints; unbounded loops are disallowed.
3. `[E0403]` **No Recursion:** Call graph inside real-time tasks/functions must be acyclic (no direct or mutual recursion).
4. `[E0404]` **No Blocking Locks:** Mutex/condvar blocking primitives (`lock`, `mutex`, `sleep`, `wait`) are forbidden; use wait-free `latest ... or ...` or SPSC rings.
5. `[E0405]` **No Unbounded Syscalls:** Blocking file/network/DNS syscalls are forbidden in hard-RT loops.
6. `[E0406]` **No Implicit Aborts:** Unchecked panics/div-by-zero traps are rejected where statically detectable.
7. `[E0407]` **Static WCET Budget:** Estimated worst-case execution time `WCET_est` (in microseconds/cycles) must not exceed the `every:` deadline.
