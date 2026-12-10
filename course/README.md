# Mulk Professional Engineer: Curriculum (Edition 2027)

> **Status:** curriculum v0.1 (2026-12-07), aligned to toolchain `mulk 0.1.0-alpha-4`.
> **Owner:** Mulk Docs & Course (see [feedback.md](../feedback.md)).
> **Audience:** human engineers **and** AI code agents. The agent track is in [SKILLS.md](../SKILLS.md).
> **Honesty note:** "Mulk Professional Engineer" is a project-internal competency framework. It is **not** an accredited certification. The standards below are what the curriculum is *aligned to*, not what it is *certified by*.

---

## 1. Design principles of this course

| Principle | Standard or practice it follows | How we apply it |
|---|---|---|
| Outcome-based | Bloom's revised taxonomy; ABET-style learning outcomes | Every module lists measurable outcomes ("the learner can…") at a stated Bloom level |
| Body of knowledge | IEEE SWEBOK v4 knowledge areas | Each module maps to SWEBOK areas: Construction, Testing, Security, Quality, Configuration Management |
| Safety-critical practice | IEC 61508, ISO 26262 and DO-178C *engineering patterns* (not certification) | Bounded loops, no recursion, no heap in real-time code, WCET budgets, traceable tests |
| Secure development | NIST SSDF (SP 800-218); OWASP ASVS; SLSA | Least privilege (`allow:`), secret taint, signed releases, SBOM, lockfiles |
| Verifiable assessment | Performance-based assessment (as in hands-on vendor exams) | Learners pass by **making programs compile, run and get rejected correctly**, not by multiple choice alone |
| Living material | Docs-as-code | Every lesson is a runnable `.mlk` file checked by `mulk ci examples` in CI |

---

## 2. Levels

| Level | Title | Prerequisite | Learner can… | Exam format |
|---|---|---|---|---|
| L1 | **Mulk Associate** | Any programming language | Write, test and debug pure Mulk programs; read every diagnostic | 3 labs + 20 diagnostic-reading items |
| L2 | **Mulk Engineer** | L1 | Use ownership, units, frames, contracts, secrets and AEAD correctly across modules | 4 labs + 1 multi-module mini-project |
| L3 | **Mulk Professional Engineer** | L2 | Build hard real-time, concurrent, accelerator and schema-validated systems that pass the verifier | Capstone: a real-time system with a negative-test suite |
| L4 | **Mulk Enterprise Architect** | L3 | Design zero-trust, multi-tenant, supply-chain-secure services and lead human + AI teams on Mulk | Capstone + architecture review written in `feedback.md` style |

An AI agent "passes" a level when it completes the same labs autonomously using the [SKILLS.md](../SKILLS.md) loop, with no human edits, and keeps `verify.sh` at 0 failed.

---

## 3. Modules

Each module = lessons (existing runnable files) + outcomes + a lab + an assessment. Bloom levels: **U**nderstand, **Ap**ply, **An**alyse, **E**valuate, **C**reate.

### L1: Mulk Associate

| Module | Lessons (run with `mulk run` / `mulk test`) | Outcomes | Bloom |
|---|---|---|---|
| 1.1 Toolchain and workflow | `mulk new`, `fmt`, `check`, `run`, `test`, `--diag=json` · [hello.mlk](../examples/hello.mlk) | Install the toolchain, run the agent loop, read a JSON diagnostic | Ap |
| 1.2 Values and purity | [01_hello_and_variables](../examples/01_basics/01_hello_and_variables.mlk), [02_functions_and_purity](../examples/01_basics/02_functions_and_purity.mlk) | Explain `let`/`var`, pure-by-default functions, `allow: []` | U/Ap |
| 1.3 Control flow and checked arithmetic | [03_control_flow_and_loops](../examples/01_basics/03_control_flow_and_loops.mlk), [spec/05](../spec/05-arithmetic-and-overflow.md) | Use bounded loops; predict overflow traps; choose `wrapping`/`saturating`/`checked` | Ap/An |
| 1.4 Data modelling | [04_records_and_methods](../examples/01_basics/04_records_and_methods.mlk), [05_enums_optionals_and_match](../examples/01_basics/05_enums_optionals_and_match.mlk), [RFC 0001](../spec/rfcs/0001-match-and-enum-syntax.md) | Model state with records and payload enums; write exhaustive `match` | Ap |
| **Lab L1** | [L1-01](labs/L1-01-battery-state-machine/starter.mlk.lab) battery state machine (5 seeded diagnostics) · [L1-02](labs/L1-02-checked-arithmetic/starter.mlk.lab) checked arithmetic (runtime traps) | | Ap |

### L2: Mulk Engineer

| Module | Lessons | Outcomes | Bloom |
|---|---|---|---|
| 2.1 Ownership | [01_ownership_read_edit_take](../examples/02_intermediate/01_ownership_read_edit_take.mlk), [spec/02](../spec/02-ownership-and-mem.md) | Choose `read`/`edit`/`take`; diagnose `E0301`–`E0304` | Ap/An |
| 2.2 Contracts and errors | [02_contracts_and_bounds](../examples/02_intermediate/02_contracts_and_bounds.mlk) | Write `requires`/`ensures`; propagate errors with `throws` and `or fail` | Ap |
| 2.3 Physical units and frames | [03_si_units_and_frames](../examples/02_intermediate/03_si_units_and_frames.mlk), [RFC 0002](../spec/rfcs/0002-affine-units.md) | Use dimensional algebra and frame transforms; use affine temperatures (`TempC + DeltaC`, `toKelvin`) and explain why `TempC + TempC` is rejected (`E0311`) | Ap/U |
| 2.4 Generics and traits | [04_generics_and_traits](../examples/02_intermediate/04_generics_and_traits.mlk) | Write generic functions and trait impls | Ap |
| 2.5 Capabilities and secrets | [05_secrets_and_aead](../examples/02_intermediate/05_secrets_and_aead.mlk), [spec/03](../spec/03-zero-trust-security.md) | Trace capabilities transitively; seal with `encrypt`; justify every `declassify` | An/E |
| 2.6 Modules and imports | [Lab L2-04](labs/L2-04-modules-and-imports/starter.mlk.lab), [guarantee_rover](../examples/guarantee_rover/README.md) (`nav`, `link`, `vault`) | Split a program into modules; explain fail-closed imports (`E0290`, `E0306`) and reserved `std.*` namespaces | Ap/U |
| 2.7 Memory, collections and closures (Phase F) | [guarantee_rover/fleet.mlk](../examples/guarantee_rover/fleet.mlk), [docs §3 Phase F](../docs.md) | Choose `memory: noHeap`/`arena`/`heap`; use `List`/`Map`/`Set`, `Own<T>` with `always`, `onFail`, closures, generic enums and `where` bounds; apply the soundness rules in [RFC 0004](../spec/rfcs/0004-heap-memory-and-own.md)–[0006](../spec/rfcs/0006-containers-and-sync.md) ([SKILLS.md](../SKILLS.md) §6) | Ap/E |
| **Lab L2** | [L2-01](labs/L2-01-ownership/starter.mlk.lab) ownership · [L2-02](labs/L2-02-units-and-frames/starter.mlk.lab) units and frames · [L2-03](labs/L2-03-secrets-and-aead/starter.mlk.lab) secrets and AEAD · then extend `guarantee_rover` with a new module and a matching `.mlk.neg` case | | Ap/C |

### L3: Mulk Professional Engineer

| Module | Lessons | Outcomes | Bloom |
|---|---|---|---|
| 3.1 Hard real-time | [01_realtime_control_wcet](../examples/03_advanced/01_realtime_control_wcet.mlk), [spec/04](../spec/04-robotics-and-ai.md) | Meet an `every:` budget; resolve `E0401`–`E0407`; annotate FFI with `@wcet` ([RFC 0003](../spec/rfcs/0003-ffi-wcet-and-channels.md)) | Ap/An |
| 3.2 Concurrency and channels | [02_channels_and_concurrency](../examples/03_advanced/02_channels_and_concurrency.mlk), [Lab L3-02](labs/L3-02-bounded-channels/starter.mlk.lab) | Use SPSC `Channel`, `parallel`, `latest … or`, `race`, `within`, `supervise` (`E0303`/`E0404` enforced, TSan clean per P1-4) | Ap |
| 3.3 Tensors and edge AI | [03_tensors_and_edge_ai](../examples/03_advanced/03_tensors_and_edge_ai.mlk) | Use static tensor shapes (`E0312`); know which NPU paths are simulated on host | Ap/U |
| 3.4 Boundary schemas | [04_zero_heap_schemas](../examples/03_advanced/04_zero_heap_schemas.mlk), [Lab L3-03](labs/L3-03-boundary-schemas/starter.mlk.lab) | Parse, don't validate; emit JSON Schema; redact secrets | Ap |
| 3.0 Lab | [L3-01](labs/L3-01-realtime-budget/starter.mlk.lab) meeting a 1 kHz budget (`E0402`, `E0403`, `E0407`) | Fix real-time violations without slowing the loop | Ap/An |
| 3.5 Verification engineering | [guarantee_rover/verify.sh](../examples/guarantee_rover/verify.sh), `architect_probes.rs` | Write negative tests; distinguish compile-time rejection, runtime trap and compiler bug (`E9000`) | E |
| **Capstone L3** | A 2-task real-time controller (sensor → control → sealed telemetry) with ≥ 6 tests, ≥ 5 `.mlk.neg` cases, and a WCET report from `mulk profile` | | C |

### L4: Mulk Enterprise Architect

| Module | Lessons | Outcomes | Bloom |
|---|---|---|---|
| 4.1 Zero-trust services | [01_zero_trust_api_gateway](../examples/04_enterprise/01_zero_trust_api_gateway.mlk) | Design `.env` → schema → JWT → AEAD flows with least privilege | C |
| 4.2 Multi-tenant data | [Lab L4-01](labs/L4-01-tenant-isolation/starter.mlk.lab), [02_multi_tenant_orm_service](../examples/04_enterprise/02_multi_tenant_orm_service.mlk), [docs §9](../docs.md#9-mulkdb-compile-time-relational-orm-guide-for-humans--ai-agents) | Enforce tenancy at compile time (`E0601`–`E0605`); run safe migrations (`DB01`/`DB02`) | Ap/E |
| 4.3 Edge-to-cloud systems | [03_fleet_robotics_pipeline](../examples/04_enterprise/03_fleet_robotics_pipeline.mlk), [05_domains/](../examples/05_domains/) | Integrate real-time, AI, storage and cloud tiers | C |
| 4.4 Supply chain and release | [Lab L4-02](labs/L4-02-supply-chain-policy/lab.directives) (project lab), [docs §6](../docs.md#6-part-iv--enterprise-zero-trust-supply-chain-multi-boms-ed25519-signing--industry-standards) | Lock, sign, SBOM, verify, air-gap bundle; review `Mulk.toml` policy | Ap/E |
| 4.5 Leading human + AI teams | [SKILLS.md](../SKILLS.md), [feedback.md](../feedback.md) | Write agent rules; run a review round; turn findings into regression tests | E/C |
| **Capstone L4** | Architecture review of a multi-module app: threat model, capability map, `declassify` audit, release pipeline | | E/C |

---

## 4. Assessment rules

1. **Performance-based.** A lab passes only if `mulk fmt --check`, `mulk check`, `mulk test` and the learner's negative cases all behave as specified.
2. **Diagnostics literacy.** Learners must name the code *and* the right fix (see the [SKILLS.md §5 playbook](../SKILLS.md)). Silencing an error with `allow:` widening or `declassify` fails the item.
3. **Traceability** (IEC 61508 / DO-178C style). Each requirement in a capstone maps to a test or a negative case.
4. **Honesty.** Capstones must state which parts run on simulated hardware.

---

## 5. Roadmap for this course

| Item | Status |
|---|---|
| Curriculum and outcomes (this file) | ✅ v0.1 |
| Lessons L1–L4 as runnable files | ✅ exist in `examples/01_basics` … `04_enterprise` (CI-checked) |
| Seeded-error labs with answer keys and an auto-grader ([course/labs/](labs/README.md)): 11 labs across L1–L4, including multi-module and whole-project labs | ✅ v0.2 |
| Labs L2-04 modules/imports, L3-02 channels, L3-03 schemas, L4-01 tenant isolation, L4-02 supply-chain project | ✅ (`grade.sh --selfcheck`: 11/11) |
| Diagnostic-reading item bank (codes `E0100`–`E0702`, `DB01`–`DB02`, `E9000`) | ✅ [diagnostic-bank.md](diagnostic-bank.md) |
| Per-level `SKILLS.md` guides for agents | ✅ [L1](skills/L1-basics.md) · [L2](skills/L2-engineer.md) · [L3](skills/L3-realtime.md) · [L4](skills/L4-enterprise.md) |
| Instructor guide and grading rubrics | ⏳ planned |
