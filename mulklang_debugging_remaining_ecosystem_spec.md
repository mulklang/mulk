# Mulk Debugging, Profiling & Remaining Ecosystem (`mulk-debug.md`)

* **Language:** Mulk (`.mlk`)
* **Toolchain:** `mulk` / `mulkc`
* **Scope:** Live debugging, WCET profiling, hardware probing, zero-config cross-compilation, fleet OTA, WASI 0.3, high-level application kits, stable ABI, and governance.

---

## 1. Live Debugging, Profiling & Hardware Probing

### `MulkDbg` — Native DAP Debugger (`mulk debug`)
* Emits standard **DWARF** debug information out of the box.
* Implements the **Debug Adapter Protocol (DAP)** for seamless breakpoints, step-through, and memory inspection in VS Code, Cursor, Zed, GDB, and LLDB.
* **Security-Aware Inspection:** Automatically masks `secret`-tainted values in debug views unless explicitly unlocked in local dev mode.

### `mulk.probe` — Bare-Metal Hardware Probe (`mulk flash` / `mulk monitor`)
* Flashes ARM Cortex-M, ARM64, and RISC-V targets directly over **SWD / JTAG** without vendor IDEs.
* Streams low-overhead **RTT** logs, register dumps, and deterministic panic traces straight to the terminal.

### `MulkProf` — WCET & Latency Profiler (`mulk profile`)
* Generates flamegraphs for CPU cycle counts inside `@realtime` (`every:`) tasks, NPU/GPU kernel wait times, and `StaticArena` peak memory usage.
* Flags regressions whenever measured or estimated execution approaches hard real-time deadlines.

---

## 2. Zero-Config Cross-Compilation (`mulk.targets`)
* Bundles a built-in linker and minimal cross-compilation sysroots inside `mulk`.
* `mulk build --target=aarch64-linux-musl` or `--target=thumbv7em-none-eabihf` works directly from macOS, Linux, or Windows with zero Docker containers or external C cross-compiler setup.

---

## 3. Secure Fleet OTA & Atomic Rollback (`mulk.boot` / `mulk.ota`)
* **Signed A/B Bootloader (`mulk.boot`):** Verifies cryptographic firmware signatures before flashing, boots into an inactive slot, and rolls back automatically if a hardware watchdog trips or power drops mid-update.
* **Staged Rollouts (`mulk.ota`):** Canary cohort deployments (e.g., 5% of a robot/IoT fleet) gated by live boot-loop and crash-dump metrics from `mulk.otel`.

---

## 4. WebAssembly & WASI 0.3 Component Target (`wasm32-wasip3`)
* Maps Mulk's `allow` capabilities directly onto **WASI 0.3** capability handles (zero ambient authority).
* Compiles Mulk modules (`mulk.schema`, `mulk.crypto`, AI guardrails) into portable WASI components that plug directly into Node.js, Python, Go, or Rust runtimes as native function calls.
* Powers the browser-based **`MulkPlay`** playground.

---

## 5. High-Level Application Kits (`org.mulk/*`)
* **`mulk.http`:** Ergonomic, zero-GC REST/RPC router wiring `mulk.schema` validation and compile-time OpenAPI generation straight into route signatures.
* **`mulk.auth`:** Production OIDC, OAuth2, Passkeys/WebAuthn, mTLS, and JWT/PASETO wired natively into `secret` taint tracking.
* **`mulk.agent`:** Native AI-agent runtime toolkit with MCP client/server bindings, `mulk.schema`-backed tool execution, rate/token circuit breakers, and human-in-the-loop approval hooks.

---

## 6. Stable Binary ABI (`@abi(stable)`)
* Explicitly versioned calling convention and memory layout for dynamic `.so` / `.dylib` / `.dll` plugins.
* Enables OEMs and hardware vendors to ship closed-source sensor drivers and perception modules across `mulkc` versions without recompiling entire fleets or falling back to unsafe C pointers.

---

## 7. Governance, Stability & Learning Ramp
* **Editions & LTS Policy:** Edition-based compatibility (e.g., `edition = "2027"`) backed by 5–10 year Long-Term Support security branches.
* **RFC & PSIRT:** Lightweight public RFC process for language evolution plus a documented CVE/security advisory response process.
* **Onboarding Docs:** *The Mulk Book*, *Mulk by Example*, and three side-by-side migration guides (**C++/ROS 2 → Mulk**, **Rust → Mulk**, **Python/TypeScript → Mulk**).

---

## 8. Priority Rollout Matrix

| Layer | Target Release | Role |
| :--- | :--- | :--- |
| **DWARF `--debug`, `MulkProf` (`mulk profile`), `mulk bindgen`, `schemaAgentHint()`** | **`v0.1-alpha-2` (Shipped)** | Local DWARF debugging, cycle profiling, C/Python/TS FFI & AI agent loops |
| **`mulk.probe` (SWD/JTAG/RTT), `mulk flash`, `wasm32-wasip3` (`mulk play`)** | **`v0.1-alpha-4` (Shipped)** | Embedded board flashing, RTT telemetry, and WASM sandboxing |
| **`mulk.http`, `mulk.auth`, `mulk.agent`, `io_uring` HTTP/3** | **`v0.1-alpha-5` (Shipped)** | Zero-trust cloud APIs and AI-agent services alongside `mulk.schema` |
| **`MulkDbg` (DAP), `@abi(stable)`, `mulk.ota`, Editions/RFC/PSIRT & *The Mulk Book*** | **`v0.1-alpha-6` (Shipped)** | Stage-2 self-hosted IDE debugger, fleet OTA, and LTS governance |