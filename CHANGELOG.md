# Changelog

All notable changes to **Mulk** (`.mlk`, `mulk` CLI, `mulkc`, and `mulk-lsp`) are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), following the **Mulk** release progression from early internal milestones (`v0.1-alpha` .. `v0.1-alpha-6`) to public semantic pre-releases (`v0.1.0-alpha-4`+).

---

## [Unreleased]

- **Documentation, Governance & Enterprise Standards:**
  - Overhauled [ROADMAP.md](ROADMAP.md) for external/enterprise evaluation (removed obsolete Day-1 scratch notes; added Tier-1/2 platform support matrix and post-`alpha-4` milestones `v0.1.0-beta.1` → `v0.1.0` → `v1.0.0 LTS`).
  - Established contributor Zero-Drift rules, Conventional Commits, and pre-push/deep-CI checklists in [CONTRIBUTING.md](CONTRIBUTING.md), [.github/PULL_REQUEST_TEMPLATE.md](.github/PULL_REQUEST_TEMPLATE.md), `.github/ISSUE_TEMPLATE/`, [CODEOWNERS](.github/CODEOWNERS), [scripts/pre-push-check.sh](scripts/pre-push-check.sh), and [.githooks/pre-push](.githooks/pre-push).
  - Added Enterprise Trust & Operations documentation ([docs/enterprise.md](docs/enterprise.md)), centralized documentation hub ([docs/README.md](docs/README.md)), and generated standard library reference ([docs/std-reference.md](docs/std-reference.md)).
- **Mulk Docstrings (`//!` & `///`) & Toolchain Support:**
  - Specified `//!` module docstrings and `///` declaration/field/variant docstrings in [spec/01-lexical-and-syntax.md](spec/01-lexical-and-syntax.md).
  - Implemented `mulk_ast::doc` (`extract_module_docs`), upgraded `mulk doc` with directory scanning, Markdown/`--json` rendering, and `--check` enforcement, and wired `//!`/`///` docstrings into `mulk-lsp` Hover and Completion (`stage0/lsp/`).
  - Annotated all `37` `std/*/*.mlk` modules, all `9` `compiler/*.mlk` files, and starter `examples/` (`hello.mlk`, `first_loop.mlk`, `examples/01_basics/*`), and added CI docstring/snippet/link gates to [scripts/ci-deep.sh](scripts/ci-deep.sh) and [.github/workflows/ci.yml](.github/workflows/ci.yml).
- **Project Standards:**
  - Added [GOVERNANCE.md](GOVERNANCE.md), [MAINTAINERS.md](MAINTAINERS.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) (Contributor Covenant 2.1), [SUPPORT.md](SUPPORT.md), [RELEASING.md](RELEASING.md), [CITATION.cff](CITATION.cff) and `.github/release.yml` release-note categories.
  - Changes to `master` go through pull requests; PR titles are checked against Conventional Commits (`.github/workflows/pr-title.yml`).
  - Releases after `v0.1.0-alpha-4` use SemVer dotted pre-release names (`v0.1.0-alpha.5`, `v0.1.0-beta.1`). Editions are previews until `1.0.0`; "LTS" wording was removed from docs and from `mulk new` output.
  - Renamed `CHANGELOGS.md` to `CHANGELOG.md` and updated every reference, including the release archive.
  - Evergreen docs no longer hard-code test or file counts; per-release results live in this changelog.
- **CI & Supply Chain:**
  - `scripts/check-version-sync.sh` fails CI when the version in `stage0/Cargo.toml` and `Cargo.lock` differs from `CITATION.cff`, the Homebrew formula, `README.md`, `llms.txt`, `SECURITY.md`, `ROADMAP.md` or `CHANGELOG.md`; the release workflow also rejects a tag that does not match.
  - CI fails when `docs/std-reference.md` differs from `mulk doc std` output.
  - Added Dependabot (Cargo and GitHub Actions) and CodeQL scanning (Rust and workflows).
  - Fixed the Homebrew formula: correct version, SHA-256 checksums for every archive, and a clear error on Intel macOS, which has no prebuilt archive yet.
- **Structured Doc Comments:**
  - Doc comments support `# Parameters`, `# Returns`, `# Errors`, `# Traps`, `# Security` and `# Example` sections ([spec/01 §1.1](spec/01-lexical-and-syntax.md#11-doc-comment-standard)); `mulk doc` renders them as labelled blocks.
  - `mulk doc --check` now also requires `# Errors` on `throws` functions and `# Security` on functions with `secret` parameters.
  - New `mulk doc --test [--json]` type-checks every `# Example` block (` ```mulk,ignore ` skips one).
  - Added `# Security` sections to all 11 std functions that take `secret` parameters, and checked examples to `std.net.auth`.
- **Open Carry-Over Items:**
  - Windows CI job temporarily paused in `.github/workflows/ci.yml` while SQLite AV isolation in `pr12` / `pr46` on Windows runners is stabilized.
  - Open architectural & tooling follow-ups tracked in [feedback.md](feedback.md):
    - `P1-29`: include transitive `#include` header contents in `.mulk-cache/objects/` dependency keys.
    - Physical Jetson `PREEMPT_RT` + ROS 2 CAN-FD hardware-in-the-loop benchmark run (pending hardware attach).

---

## [v0.1.0-alpha-4] - 2026-12-10

First public release (`tag: v0.1.0-alpha-4`), unifying the compiler (`0.1.0-alpha-4`, Edition `2027` LTS), documentation, cross-platform CI, and binary release artifacts.

### Added — Documentation, Benchmarks & Public Distribution
- **Kickstart Documentation & AI Index:**
  - Rewrote [README.md](README.md) with a plain-English kickstart guide, key-facts summary, platform support matrix, verified release installer steps (`https://raw.githubusercontent.com/mulklang/mulk/master/scripts/install.sh`), AI agent workflow, and FAQ.
  - Added [llms.txt](llms.txt) providing a compact machine-readable overview of Mulk for LLMs and search agents.
- **Language Benchmark Suite (`benchmarks/lang-suite/`):**
  - Added cross-language performance benchmarks comparing `mulk` (C23/LLVM), C, Rust, Go, and Python (including multi-core atomic sync contention in [benchmarks/lang-suite/RESULTS.md](benchmarks/lang-suite/RESULTS.md)) and streamlined 2 kHz torque/velocity limits (`benchmarks/ros2-vs-mulk/`).
- **Deep 9-Phase CI & Multi-Arch Release Packaging:**
  - Added [scripts/ci-deep.sh](scripts/ci-deep.sh) covering `clippy -D warnings`, debug/release workspace tests, recursive `.mlk` checking, `--strict` linting, `-std=c17 -Wall -Wextra -Werror` normal + `-DMULK_NO_HEAP` header matrix, `guarantee_rover/verify.sh` (`114/114`), ASan+UBSan+TSan suites, install/uninstall smoke tests, and Debian `.deb` packaging (`scripts/build-deb.sh`).
  - Updated [scripts/install.sh](scripts/install.sh) to enforce SHA-256 verification on downloaded release archives and updated `.github/workflows/release.yml` + `scripts/build-deb.sh` so `.deb` filenames (`mulk_0.1.0-alpha-4_amd64.deb` / `arm64.deb`) match `.sha256` assets on GitHub Releases while preserving `~` sorting in `DEBIAN/control`.

### Fixed — Cross-Platform Portability, Soundness & Backend Parity (Round 5–6 Closures)
- **Guarantee Rover `114/114` & Phase F Soundness (`pr56`, [RFC 0004](spec/rfcs/0004-heap-memory-and-own.md)–[0006](spec/rfcs/0006-containers-and-sync.md)):**
  - Closed `P0-20`–`P0-26`, `P1-22`–`P1-28`, and `P2-7`: heap UAF/double-free (`Own.free` -> `E0301`), dangling `Text.asStr()` (`E0302`), parallel `List`/collection data races & SPSC single-producer checks (`E0303`), polymorphic/container/closure/trait `secret` taint propagation (`E0510`), closure effect-row capability checks (`E0501`), labelled call validation/reordering (`E0318`), `[T; N]` length checks (`E0316`), local `Channel` escape checks (`E0302`), runtime traps for computed `limit` / `Bytes.addByte` / `Atomic.add`, enum payload field names in `mulk fmt`, and C-keyword identifier mangling.
  - Brought the LLVM IR backend (`stage0/codegen/src/llvm.rs`) into verified parity across `guarantee_rover/differential/llvm_core.mlk`, `llvm_phase_f.mlk`, and `llvm_traps.mlk`.
- **Cross-Platform Runtime & Compiler Fixes:**
  - Replaced GCC `__builtin_cpu_supports("sha")` with portable CPUID intrinsics (`std/crypto/sha256_rt.h`), added conditional `#ifdef`/`#if` preprocessor tracking during C header symbol extraction in `sema`, added MinGW/Windows OpenSSL + LLVM target/linker support (`lld`), portable wall-clock helpers, closure exit cleanup (`mulk_clos_env_alloc`), incomplete SQLite library detection on Windows, and strict `-std=c17 -Werror` header cleanliness across `std/*/*.h`.

### Verification Snapshot (`v0.1.0-alpha-4`)
- `stage0` workspace suites: `60/60` `architect_probes` (`pr01`–`pr60`) + `50/50` `dod_v01` + `mulk_cli` unit tests & `mulk_lsp` workspace tests.
- Native & examples suites: `76/76` checked `.mlk` example files (`mulk ci examples`), `9/9` native `tests/*.mlk` suites, `114/114` `guarantee_rover/verify.sh` proofs, `11/11` self-checked course labs, and `0` failed docs snippets (`course/check_snippets.sh`).

### Earlier `0.1.0-alpha-4` Foundation & Ecosystem Additions (Pre-Tag)

### Added & Hardened (Foundational Language Completeness)
- **Cross-Module Verification, Type/Arity Checks & Record Literals (`stage0/sema`, `stage0/parser`, `stage0/codegen`, `stage0/lsp`):**
  - Added `RecordType { field: val }` record-literal expression parsing, formatting, sema validation (`[E0309]`), and C23 designated-initializer lowering.
  - Wired cross-module `.mlk` import & C header `.h` symbol discovery into `mulk check` / `mulk-lsp` (`mulk_sema::imports`), enforcing undefined identifiers (`[E0305]`), undefined functions (`[E0306]`), call arity mismatches (`[E0307]`), and return/type mismatches (`[E0308]`) alongside cross-module capabilities (`[E0501]`).
- **Foundational Standard Library & Dynamic Bounds (`std/math`, `std/time`, `std/fs`, `std/core/str`, `stage0/codegen`):**
  - Added `std.math` (`abs`, `min`, `max`, `clamp`, `sqrt`, `sin`, `cos`, `atan2`, `pow`, `exp`, `log`), `std.time.clock` (`monotonicNs`, `unixMs`, `sleepMs` under `allow: [clock]`), `std.fs.file` (`fileExists`, `readFileStr`, `writeFileStr` under `allow: [fs]`), and `std.core.str` (`strLen`, `strEq`, `strContains`, `strStartsWith`, `parseI64`, `parseF64`).
  - Added `mulk_bounds_check` runtime bounds checking on dynamic array/tensor indexing.
- **Native Language Testing (`test "..." { ... }`, `assert`, `assertEq`):**
  - Added first-class `test "name" [allow: [...]] { ... }` declarations, `assert(cond)` / `assertEq(a, b)` intrinsics, and [tests/stdlib_test.mlk](tests/stdlib_test.mlk) executed by `mulk test`.
- **Core Language, Polymorphic Generics & Structured Concurrency (`stage0/parser`, `stage0/sema`, `stage0/codegen`):**
  - Added bounded/general `while` loops + `break`/`continue` validation (`[E0320]` outside loops, `[E0402]` in `memory: noHeap` real-time tasks), `impl` method resolution & arity checking (`[E0306]`/`[E0307]`), and polymorphic generic function monomorphization (`fn__mono`) in C23 codegen.
  - Replaced sequential/placeholder lowering with real POSIX `pthread_create`/`pthread_join` concurrency (`parallel`/`race`/`supervise`) and mutex-guarded `MulkChannel`, WASM 1.0 stack bytecode + WAT emission (`stage0/codegen/src/wasm.rs`), PTX `fma.rn.f32` / SPIR-V `OpFMul`+`OpFAdd` tensor lowering, and native ELF/Mach-O `Item::Task` stub emission (`stage0/codegen/src/native_obj.rs`).
- **Real Standard Library Runtimes (`std/crypto`, `std/sync`, `std/fs`, `std/net`, `std/data`, `std/robot`):**
  - Implemented FIPS 180-4 SHA-256 & RFC 2104 HMAC-SHA256 (`std/crypto/sha256_rt.h`), constant-time RFC 8439 ChaCha20-Poly1305 AEAD & RFC 7748 X25519 ECDH (`std/crypto/pq_aead_rt.h`, `std/crypto/aead.mlk`), C11 `_Atomic` lock-free SPSC ring (`std/sync/ring_rt.h`), rotating multi-slot bounded FS (`std/fs/fs_rt.h`), genuine RFC 7519 HS256 JWT + live POSIX TCP/UDP loopback (`std/net/http3_uring_rt.h`, `quic_rt.h`), real SQLite `SELECT`/`UPDATE`/`DELETE WHERE` (`std/data/sqlite_rt.h`), strict PG Wire v3 reply validation (`std/data/pg_rt.h`), and leak-free SocketCAN-FD slot handles (`std/robot/canfd_ecat_rt.h`).
- **LSP, Registry, Simulation, Debugging, Stage-1 Compiler & Documentation:**
  - Added cross-module LSP completion, hover, and go-to-definition (`stage0/lsp`), live compiled `mulk sim` execution (`stage0/cli/src/alpha6.rs`), `"evaluate"` + redacted execution in `MulkDbg` (`stage0/cli/src/dap.rs`), `MULK_REGISTRY_DIR` SHA-256 + Ed25519 signed registry tarball verification (`mulk add`), ASan/UBSan + `mulk test` + install/uninstall CI checks (`.github/workflows/ci.yml`), expanded Stage-1 multi-function/loop/branch Mulk-to-C17 lowering (`mulk_s1_compile_to_c`, `1 MiB`/`2 MiB` buffers), and standalone *The Mulk Book* (`book/01`–`book/05`).
- **Governance, Uninstaller & Verification Suite:**
  - **Syntax, Verification, Tensors & IDE Extensions (`stage0/`, `std/tensor`, `std/net/reactor`, `std/robot`, `editors/`):**
    - Added triple-quoted multiline strings `"""..."""` (`stage0/lexer`), leading-dot enum/symbol inference (`.Pending`), trailing closures (`{ row in ... }`, `step("name") { ... }`), `@wire(endian: .little)` / `@aligned(64)` (`_Alignas`), linear interval propagation for `requires`/`ensures` (`[E0315]`), and `[MULK_CT_AUDIT]` branchless `CMOV`/`CSEL` verification.
    - Implemented mixed-precision `bf16` / `int8` / `int4` + host NPU launcher (`std/tensor/tensor_rt.h`, `mulk kernel`), OS-adaptive non-blocking `kqueue`/`io_uring`/`epoll` reactor (`std/net/reactor_rt.h`), POSIX `fork`/`waitpid` process restart supervisor (`std/robot/supervisor_rt.h`), upgraded `MulkDbg` source breakpoints & stepping (`stage0/cli/src/dap.rs`), and built `editors/vscode-mulk/mulk-lang-0.0.1-Alpha.vsix`.
  - **`mulk.db` End-to-End Compile-Time ORM (`std/db`, `stage0/ast`, `stage0/parser`, `stage0/sema`, `stage0/codegen`, `stage0/cli`):**
    - Extended `table record` grammar & formatter with `allow: [db.only(tables: [...]), db.readOnly(tables: [...])]`, `@primaryKey(...)`, composite/partial/HNSW `@index(...)`, `@foreign(..., onDelete: ...)`, `@encrypted(.aead)`, `@outbox`, `@systemAdmin`, structural `{ k: T }` types, and parameterized `task` headers (`within:`, `param: Type -> Ret or Err`), preserving `@systemAdmin` in `mulk fmt`.
    - Implemented full offline SQL/builder safety verifier (`[E0601]`–`[E0605]`) including CTE/`pgvector` `<=>` checking, projection mismatch detection (`[E0604]`), N+1 lazy relation detection (`[E0605]`), `@systemAdmin` exemption, `db` capability subsumption over `db.only(...)`, and `[E0510]` secret/encrypted column tainting.
    - Added zero-GC C23 ORM codegen lowering: per-table `mulk_db_migrate_<Table>`, `mulk_db_insert_<Table>`, and `mulk_db_hydrate_<Table>`, `sql("... \(var)")` -> positional `?1, ?2` prepared binds, stack-buffer fluent query builders (`.scoped`, `.from`, `.join`, `.select`, `.whereIf`, `.orderBy`, `.limit`, `.first`, `.count`, `.all`, `.delete`) with enum column support and `strcmp` string equality, and lexical `transaction`/`savepoint` lowering.
    - Implemented genuine embedded SQLite3 via POSIX `dlopen("libsqlite3")` (`std/db/sqlite_driver_rt.h`), PostgreSQL Wire v3 `Parse`/`Bind` binary encoder & prepared cache (`std/db/pg_wire_rt.h`), Apache Arrow C Data Interface columnar hydrator (`std/db/arrow_rt.h`), and lock-free C11 `_Atomic` NUMA pool (`std/db/pool_rt.h`).
    - Upgraded `mulk db diff/migrate/rollback/verify/pull` with column/index JSON snapshot diffing (`.mulk_schema_snapshot.json`), `[DB01]`/`[DB02]` guardrails, and live `--db=` SQLite execution & schema introspection; added [examples/orm_fullstack_app.mlk](examples/orm_fullstack_app.mlk), [examples/edge_robot_sqlite_sync.mlk](examples/edge_robot_sqlite_sync.mlk), [examples/multi_tenant_saas_ledger.mlk](examples/multi_tenant_saas_ledger.mlk), [examples/README.md](examples/README.md), and [tests/db_orm_test.mlk](tests/db_orm_test.mlk).
    - Added native Post-Quantum **`MUID-256 PQ`** & **`MUID-128s`** (`std.id`, [std/id/muid_rt.h](std/id/muid_rt.h), [std/id/id.mlk](std/id/id.mlk)): 256-bit zero-heap Forward-Secure ChaCha20 + atomic nanosecond monotonic Crockford Base32 IDs with CRC-16-CCITT typo check, compile-time phantom `Muid<Record>` entity type safety (`[E0308]` / `[E0601]`), deterministic SHA-256 `muidFrom`, public API blinding (`muidMask`/`muidUnmask`), `mulk.schema` validation, `mulk.db` storage, [examples/muid_pq_identity.mlk](examples/muid_pq_identity.mlk), [tests/id_muid_test.mlk](tests/id_muid_test.mlk), and `muid_pq_end_to_end_and_phantom_type_safety` (`165` workspace tests, `6` native `tests/*.mlk` suites, `26` runnable examples).
    - Upgraded `editors/vscode-mulk` (`v0.2.0`, [mulk-lang-0.2.0.vsix](editors/vscode-mulk/mulk-lang-0.2.0.vsix)), [editors/tree-sitter-mulk](editors/tree-sitter-mulk/grammar.js), and `mulk-lsp` ([stage0/lsp/src/intel.rs](stage0/lsp/src/intel.rs)) with `@` attribute completion, `db.` / ORM chain & `Muid<T>` / `web*` / `test` highlighting, hover docs, `Item::Test` & `Item::Route` Go-to-Definition, `Test File` / `Serve` / `Lint` / `db` commands, and SemVer `0.2.0` packaging installed into Antigravity IDE.
    - Added `route` / `durable endpoint`, duplicate route & QUIC 0-RTT checks (`[E0701]`–`[E0702]`), `mulk web openapi/mcp/a2a` & `mulk serve --probe`, and `std/web/web_rt.h` (`64 KiB` RequestArena, anti-smuggling HTTP/1.1 parser, H2 bomb shield, 7 strict security headers, deny-all CORS, RFC 9421, SCITT receipts, MOQT track packing, durable step WAL, virtual actors).
    - Added Native **RFC 6455 WebSocket** (`std/web/ws_sse_rt.h`, `std/web/web.mlk`): zero-heap FIPS 180-4 SHA-1 + Base64 `Sec-WebSocket-Accept`, HTTP `101 Switching Protocols` Upgrade handshake, binary frame XOR masking/unmasking (`0x1`/`0x2`/`0x8`/`0x9`/`0xA`), Ping/Pong + Close status framing, `route WS`, and live POSIX TCP loopback sockets (`webWsListenLocal`, `webWsAcceptClient`, `webWsConnectLocal`).
    - Added Native **Server-Sent Events (`SSE` / `text/event-stream`)**: zero-heap response headers, multiline `data:` framing + CR/LF header sanitization, circular ring buffer with `Last-Event-ID` reconnect replay (`webSseStreamOpen`, `webSsePublish`, `webSsePollSince`), `route SSE`, and live POSIX TCP `Last-Event-ID` streaming (`webSseServeOnce`, `webSseFetchLocal`), verified in [tests/ws_sse_test.mlk](tests/ws_sse_test.mlk), [examples/ws_sse_realtime_stream.mlk](examples/ws_sse_realtime_stream.mlk), LSP (`stage0/lsp`), TextMate (`editors/vscode-mulk`), and `dod_v01.rs` (`168` workspace tests, `7` native `tests/*.mlk` suites, `27` runnable examples).
    - Upgraded **`mulk serve`** ([alpha6.rs](stage0/cli/src/alpha6.rs), [codegen](stage0/codegen/src/lib.rs), [web_rt.h](std/web/web_rt.h)) into a live zero-heap multi-protocol HTTP/1.1 + RFC 6455 WebSocket + SSE TCP listener driven by the OS-adaptive `kqueue`/`io_uring`/`epoll` reactor, added TLS 1.3 ALPN (`h3`/`h2`/`http/1.1`) + `0-RTT` replay policy (`webAlpnSelect`, `webTlsHandshake`, `webReactorOpen`/`Poll`/`Backend`/`Close`), fixed Linux glibc `-std=c17` feature macros (`_DEFAULT_SOURCE`/`_GNU_SOURCE`, `ifr_ifindex`, portable `mulk_web_strncasecmp`), and upgraded Stage-1 self-hosted compiler parity ([compiler/](compiler/), [io_rt.h](std/core/io_rt.h)) for `table record`, `Muid<T>`, `route`, and `test` blocks.
  - Updated [SECURITY.md](SECURITY.md) coverage through `v0.1-alpha-6`, updated `mulk uninstall` / [scripts/uninstall.sh](scripts/uninstall.sh) to cleanly unlink `mulk-lang` IDE extension symlinks, cleaned [examples/edge_npu_inference.mlk](examples/edge_npu_inference.mlk) (`[L0101]`), added [tests/crypto_sync_test.mlk](tests/crypto_sync_test.mlk), [tests/net_auth_data_test.mlk](tests/net_auth_data_test.mlk), [tests/db_web_test.mlk](tests/db_web_test.mlk), [examples/modern_systems_showcase.mlk](examples/modern_systems_showcase.mlk), and [examples/orm_web_fullstack.mlk](examples/orm_web_fullstack.mlk), upgraded [examples/commerce_order_hub.mlk](examples/commerce_order_hub.mlk) and [examples/zero_trust_vault.mlk](examples/zero_trust_vault.mlk), and verified `159` workspace tests + `4` native `tests/*.mlk` suites + `22` showcase examples.

    - Added 3 real-world multi-module demo projects under `examples/` ([fintech_payment_clearing](examples/fintech_payment_clearing/README.md), [autonomous_drone_fleet](examples/autonomous_drone_fleet/README.md), [ai_gateway_rag_service](examples/ai_gateway_rag_service/README.md)) and expanded `MulkSqliteRow.col_key` to `128` bytes in [sqlite_rt.h](std/data/sqlite_rt.h) for full 68-char `MUID-256 PQ` primary key lookup parity (`168` workspace tests, `7` native `tests/*.mlk` suites, `33` runnable `.mlk` example files).
    - Added End-to-End **Non-SQL Databases (`std.data.mongo`, `std.data.dynamo`)** & **Native VectorDB (`std.db.vector`)**: zero-heap MongoDB BSON/`OP_MSG` (`2013`) wire protocol & collection CRUD (`nosql_rt.h`), Amazon DynamoDB PK/SK partition engine + conditional puts + Change Streams + AWS SigV4 HMAC-SHA256 signing, zero-heap multi-dimensional VectorDB (`vector_rt.h`, up to 64D, Cosine/L2/Dot, pre-filtered metadata search, Scalar Int8 quantization, Qdrant JSON response & `"MVEC1"` binary snapshots), [tests/nosql_vector_db_test.mlk](tests/nosql_vector_db_test.mlk), [examples/nosql_vector_hybrid_app](examples/nosql_vector_hybrid_app/README.md), LSP/VS Code highlighting & snippets, and `nosql_mongodb_dynamodb_and_vectordb_end_to_end` (`169` workspace tests, `8` native `tests/*.mlk` suites, `35` runnable `.mlk` example files).
    - Added End-to-End **Real Web Search & Fetch Engine (`std.net.websearch`, [websearch_rt.h](std/net/websearch_rt.h))**: non-blocking POSIX HTTP/1.1 + dynamic `dlopen("libcurl")` HTTPS fetch (`webFetch`), RFC 3986 percent encoding (`webUrlEncode`), HTML `<title>`/`href` extractor & `<script>`/`<style>` stripper (`webHtmlToText`), zero-heap Okapi BM25 full-text search index (`searchQueryBM25`), and full polyglot showcase [examples/web_search_fetch_engine/](examples/web_search_fetch_engine/README.md) (`crawler.mlk` + `main.mlk`) combining live HTTP fetch, MongoDB doc storage, BM25 + VectorDB ranking, and HTTP/MCP/SSE routes (`170` workspace tests, `8` native `tests/*.mlk` suites, `37` runnable `.mlk` example files).
    - Upgraded HTTP Stack to **Multi-Version HTTP Engine ([http_multi_rt.h](std/web/http_multi_rt.h), [web_rt.h](std/web/web_rt.h), [web.mlk](std/web/web.mlk), [websearch_rt.h](std/net/websearch_rt.h))**: added semantic ALPN/protocol registry & negotiator (`http/1.0`, `http/1.1`, `h2c`, `h2`, `h3` framing, plus custom ALPN protocol registration via `webProtoRegister`), RFC 9113 HTTP/2 binary frames (`PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n` prior-knowledge, `Upgrade: h2c` -> `101 Switching Protocols` + `SETTINGS`/`HEADERS`/`DATA`), RFC 9114/9204 HTTP/3 QPACK framing (`webH3EncodeHeadersHex`, `Alt-Svc: h3=":443"; ma=86400`), versioned routing (`webDispatchVersioned`), `webFetchWithProto(url, proto)`, updated LSP/TextMate/`.vsix`, [tests/ws_sse_test.mlk](tests/ws_sse_test.mlk), [examples/ws_sse_realtime_stream.mlk](examples/ws_sse_realtime_stream.mlk), and live TCP multi-version verification in `dod_v01.rs`.
    - Upgraded **`examples/web_search_fetch_engine/` & `std.net.websearch`** ([crawler.mlk](examples/web_search_fetch_engine/crawler.mlk), [indexer.mlk](examples/web_search_fetch_engine/indexer.mlk), [main.mlk](examples/web_search_fetch_engine/main.mlk), [websearch_rt.h](std/net/websearch_rt.h)) into a full end-to-end 3-module search & crawl engine: added RFC 9309 `robots.txt` prefix evaluator (`webRobotsAllowed`), canonical URL resolver (`webResolveUrl`), search snippet extractor (`webSearchSnippet`), multi-route origin server (`webOriginServeN`) crawled live across `http/1.0`, `http/1.1`, `Upgrade: h2c`, and binary `h2` (`webFetchWithProto`), DynamoDB crawl-frontier indexing, MongoDB archive, Okapi BM25 + VectorDB cosine retrieval, HTTP/3 QPACK framing & custom ALPN routing, and `GET /v1/search`, `POST /v1/fetch`, `POST /v1/crawl/run`, `SSE /v1/crawl/events`, and `WS /v1/search/ws`.
    - Added **Zero-Heap Industry Formats Suite (`std.fmt.text`, `std.fmt.bin`, `std.fmt.columnar`, [text_rt.h](std/fmt/text_rt.h), [bin_rt.h](std/fmt/bin_rt.h), [columnar_rt.h](std/fmt/columnar_rt.h))** & repo `./mulk` launcher: Group A (RFC 8259 JSON, JSONC/JSON5, NDJSON, TOML v1.0, YAML 1.2 Core, RFC 4180 CSV/TSV, XML & INI), Group B (MessagePack, RFC 8949 CBOR, Protocol Buffers ZigZag/varint wire codec & `MZCF` zero-copy frames), Group C (HuggingFace `safetensors` F32 weight packing/dot-product & CSV-to-Arrow IPC `ARROW1` streams), plus [tests/formats_test.mlk](tests/formats_test.mlk), [examples/formats_polyglot_pipeline.mlk](examples/formats_polyglot_pipeline.mlk), LSP/VS Code highlighting, and `formats_groups_a_b_c_end_to_end` (`171` workspace tests, `9` native `tests/*.mlk` suites, `39` runnable `.mlk` example files).
    - Added **Live Search Web UI & External HTTPS Gateway** ([web_rt.h](std/web/web_rt.h), [web.mlk](std/web/web.mlk), [websearch_rt.h](std/net/websearch_rt.h), [websearch.mlk](std/net/websearch.mlk), [examples/web_search_fetch_engine/main.mlk](examples/web_search_fetch_engine/main.mlk)): URL-decoded query parameter & request body access in `mulk.web` (`webReqPath`, `webReqQueryParam`, `webReqBody`), dynamic `text/html; charset=utf-8` + strict CSP support alongside JSON routes, `libcurl` error surfacing via `curl_easy_strerror`, `searchQueryJson` + `webFetchGatewayJson`, and interactive HTML5 Search & Multi-HTTP/HTTPS Fetch dashboard (`GET /`, `GET /v1/search?q=...`, `GET/POST /v1/fetch`, live `EventSource` telemetry).

### Streamlined Development Train
- Post-`v0.1-alpha-6` hardware Jetson `PREEMPT_RT` + ROS 2 board-in-the-loop verification *(postponed pending target hardware attach)*.

---

## [v0.1-alpha-6] - 2026-12-06

### Added
- **Stage-2 Self-Hosting Bootstrap (`compiler/main.mlk`, `std/core/io_rt.h`, `mulk selfhost`):**
  - Expanded static source/output capacities (`64 KB` / `128 KB`), added comment- & string-aware scanning in `compiler/main.mlk`, and implemented `mulk selfhost --diag=json` verifying `Stage-1 -> Stage-2 -> Stage-3` byte-for-byte self-hosted reproducibility (`stage2.c == stage3.c`).
- **`MulkDbg` Zero-Trust DAP Server (`stage0/cli/src/dap.rs`, `editors/vscode-mulk/package.json`):**
  - Added `mulk debug` / `mulk dap` speaking Debug Adapter Protocol over stdio with automatic `<REDACTED: secret>` masking (`--allow-secrets` dev opt-in) and `--check --diag=json`.
- **`MulkHub` Package CLI, VEX & Edition LTS (`stage0/sema/src/manifest.rs`, `stage0/cli/src/alpha6.rs`):**
  - Added `mulk new <name> [--edition=2027|2028]` and `mulk add <org/pkg>` with signed package policy checks, CycloneDX 1.6 VEX advisory enforcement (`[E0503]`), and `mulk audit --diag=json` `"vex"` output.
- **Simulation, Atomic OTA & OpenTelemetry (`mulk sim`, `mulk ota`, `mulk otel`):**
  - Added `mulk sim` (deterministic seeded physics/CAN-FD fault simulator), `mulk ota` (Ed25519-signed A/B OTA manifest & binary digest bundler), and `mulk otel` (OTLP span & WCET telemetry JSON).
- **`@abi(stable)` & *The Mulk Book* (`stage0/`, `book/`):**
  - Lexed `@` (`TokenKind::At`), parsed `@abi(stable)` on functions in AST/formatter/parser/codegen (`__attribute__((visibility("default")))`), and created [book/README.md](book/README.md).
- **`.env` Loading & Full-Stack Data Drivers (`std/core/env.mlk`, `std/data/`):**
  - Added `std.core.env` (`.env` loader + `UPPER_SNAKE_CASE` & inline `.env` `mulk.schema` matching) alongside Redis/Valkey (`std.data.redis`), embedded SQLite3 (`std.data.sqlite`), PostgreSQL Wire v3 (`std.data.postgres`), BullMQ (`std.data.bullmq`), and end-to-end showcase [examples/commerce_order_hub.mlk](examples/commerce_order_hub.mlk).
- **Showcase & Tests:**
  - Added runnable example [examples/alpha6_stage2_ecosystem.mlk](examples/alpha6_stage2_ecosystem.mlk) and `alpha6_stage2_selfhost_dap_mulkhub_sim_ota_otel_abi_end_to_end` (`147` passing workspace tests, `20` runnable examples passing `mulk ci`).

---

## [v0.1-alpha-5] - 2026-12-06

### Added
- **Networking, HTTP/3, Auth & AI Agent Services (`std/net/`):**
  - Added zero-heap `io_uring` SQE/CQE ring abstraction, HTTP/3 GET framing, OIDC/JWT HS256 bearer verification, and AI agent tool-dispatch framing in [std/net/http3_uring_rt.h](std/net/http3_uring_rt.h), [http.mlk](std/net/http.mlk), [auth.mlk](std/net/auth.mlk), and [agent.mlk](std/net/agent.mlk).
- **Enterprise Data Drivers (`std/data/`):**
  - Added zero-`malloc` wire/ring framing for Arrow ADBC, Kafka/Redpanda, RESP3, MQTT 5, and PostgreSQL Wire Protocol v3 in [std/data/data_rt.h](std/data/data_rt.h) and [drivers.mlk](std/data/drivers.mlk).
- **Constant-Time AEAD, FIPS 203/204 PQ Crypto & Hardware `CMOV`/`CSEL` Audit (`std/crypto/`, `stage0/`):**
  - Added branchless ChaCha20 AEAD (`mulk_aead_chacha_seal`), ML-KEM NTT (`mulk_mlkem_ntt_checksum`), and constant-time ML-DSA signature verification (`mulk_mldsa_verify_sig`) in [std/crypto/pq_aead_rt.h](std/crypto/pq_aead_rt.h) and [pq.mlk](std/crypto/pq.mlk).
  - Added branchless `ctSelect(cond, a, b)` intrinsic (`mulk_ct_select_i64`) allowed cleanly on `secret` flags alongside ARM64 `CSEL` / x86_64 `CMOVNE` emission and `verify_ct_select_has_no_branch` auditing in `stage0/codegen/src/native_obj.rs`.
- **`mulk.schema` v2 (`OpenAPI 3.1`, `from: form`, `from: env`, `@wire` Binary Framing):**
  - Added `toOpenApiSchema(Record)` (`"openapi":"3.1.0"`), URL form decoding (`check(..., form: ...)` / `parseForm`), environment variable parsing (`check(..., env: ...)` / `parseEnv`), and `MWIR:` `@wire` zero-copy frame verification (`check(..., wire: ...)`).
- **Showcase & Tests:**
  - Added runnable example [examples/alpha5_cloud_data_pq.mlk](examples/alpha5_cloud_data_pq.mlk) and end-to-end tests (`hardware_csel_and_cmov_have_no_secret_branches`, `ct_select_allows_secret_condition_without_e0510`, `alpha5_cloud_data_pq_and_schema_v2_work_end_to_end` — `143` passing workspace tests, `18` runnable examples).

---

## [v0.1-alpha-4] - 2026-12-06

### Added
- **Physical AI Fieldbus (`std.robot` SocketCAN-FD & EtherCAT):**
  - Added zero-heap Linux SocketCAN-FD (64-byte BRS frames) + EtherCAT PDO cyclic runtime header [std/robot/canfd_ecat_rt.h](std/robot/canfd_ecat_rt.h) and module [std/robot/fieldbus.mlk](std/robot/fieldbus.mlk) with deterministic host simulation loopback.
- **Target-Calibrated WCET Tables & Live NPU Kernel Host Runtime:**
  - Added per-architecture WCET cycle/nanosecond tables (`arm64-apple-darwin`, `aarch64-linux-gnu` Jetson Orin, `x86_64-unknown-linux-gnu`, `riscv32`, `thumbv8m`) in `stage0/sema/src/realtime.rs` (`analyze_module_for_target`), wired into `mulk check --target=`, `mulk bench --target=`, and `mulk flash --target=`.
  - Upgraded `mulk_aipolicy_predict` (`on: npu0`) to run a deterministic 4-lane fused inference kernel cleanly alongside MLIR/PTX/SPIR-V lowering.
- **Edge AI, Embedded & WebAssembly (`wasm32-wasip3`) CLI Tooling:**
  - Added `stage0/codegen/src/wasm.rs` (`emit_wasm_wasip3` binary `\0asm\x01\0\0\0` encoder + `emit_wat_wasip3`), `--emit-wasm`, and `--target=wasm32-wasip3` in `mulk build`.
  - Added `mulk quant` (`--dtype=int8|fp16`), `mulk probe` (`--diag=json`), `mulk flash` (`--target=`, `--dry-run`, `--diag=json`), `mulk monitor` (`--ticks=N`, `--diag=json`), and `mulk play` (`MulkPlay` `wasm32-wasip3` sandbox runner).
- **Showcase & Tests:**
  - Added runnable example [examples/alpha4_fieldbus_npu.mlk](examples/alpha4_fieldbus_npu.mlk) and unit/integration tests across `stage0/codegen`, `stage0/sema`, and `stage0/cli/tests/dod_v01.rs` (`140` passing workspace tests, `17` runnable examples).

---

## [v0.1-alpha-3] - 2026-12-06

### Added
- **Generics & Traits (`<T>`, `trait`, `impl`):**
  - Added generic `<T>` parameter lists on `func`, `record`, `trait`, and `impl`, plus contextual `trait` and `impl [Trait for] Type` parsing, formatting (`mulk fmt`), and documentation (`mulk doc`).
  - Added compile-time trait conformance verification (`[E0318]` missing trait method or parameter arity mismatch) and C23 method/monomorphic lowering (`Type_method`, record constructors `Type(...)`).
- **Scoped Typed Errors (`throws(E)` / `or fail`) & Optional Ergonomics (`if let` / `?.`):**
  - Added `throws(ErrType)` function signatures lowering to zero-alloc tagged result structs (`MulkRes_<fn>`), `<expr> or fail <err>` propagation (`[E0319]` when used outside a `throws` function), and `??` fallback unwrapping.
  - Added `?.` optional chaining (`TokenKind::QuestionDot`, `ExprKind::OptionalChain`), `MulkOpt_<Record>` / `MulkOptStr` codegen, and `if let x = opt { ... } else { ... }`.
- **Colorless Structured Concurrency (`parallel`, `race`, `within`, `supervise`, `Channel<T, limit: N>`):**
  - Added lexical structured concurrency blocks (`parallel`, `race`, `within: <dur>`, `supervise`) with monotonic `mulk_now_ns()` / `withinOk()` deadline verification and zero-GC ring-buffered `Channel<T, limit: N>` (`channel()`, `.send()`, `.recv()`).
  - Enforced strict real-time isolation (`[E0404]`): `parallel`/`race` are rejected inside `every:` / `memory: noHeap` hard real-time tasks.
- **Deductive Contracts (`requires` / `ensures` — `[E0315]`):**
  - Upgraded `stage0/sema/src/checks.rs` to evaluate symbolic call-site preconditions against known constants and return postconditions (`result`) statically.
- **Showcase & Tests:**
  - Added runnable example [examples/alpha3_concurrency_traits.mlk](examples/alpha3_concurrency_traits.mlk) and unit/end-to-end tests across `stage0/lexer`, `stage0/parser`, `stage0/sema`, and `stage0/cli/tests/dod_v01.rs`.

---

## [v0.1-alpha-2] - 2026-12-06

### Added
- **Extended `mulk.schema` Boundary Validators & Agent Loops:**
  - Added linear-time, zero-ReDoS validators and JSON Schema mappings in `std/schema/schema_rt.h` and `stage0/codegen` for `Hostname`, `Slug`, `MacAddress`, `IsoDate`, `SemVer`, and `Port` (`1..=65535`).
  - Added `allowUnknownFields` modifier inside `record` declarations (preserved in `mulk fmt`, controlling runtime strict unknown-key rejection and `"additionalProperties"` in `toJsonSchema()`).
  - Added `schemaAgentHint()` returning structured self-correction JSON (`{"tool":"mulk.schema","ok":false,"field":"...","reason":"...","action":"fix_field_and_retry"}`) populated on schema validation failures.
- **Native Debugging, Profiling & FFI Binding Generation:**
  - `mulk build --debug` (`-g`) emits native DWARF debug information alongside executables for `lldb`/`gdb`.
  - `mulk profile <file.mlk> [--diag=json]` runs `MulkProf` monotonic latency profiling across warmup + measured runs (`min_ns`, `avg_ns`, `p95_ns`, `max_ns`).
  - `mulk bindgen <file.mlk> [-o <dir>]` generates C23 (`.h`), Python `ctypes` (`.py`), and TypeScript (`.d.ts`) FFI bindings for exported functions and records.
- **Extended CycloneDX 1.6 Multi-BOM (SBOM + CBOM + ML-BOM + HBOM):**
  - `mulk build --release` now emits `<binary>.multi-bom.json` and `mulk audit --diag=json` includes the full `multi_bom` breakdown (`sbom`, `cbom`, `mlbom`, `hbom`).

### Verified
- `cargo test --manifest-path stage0/Cargo.toml --workspace`: **130 passed, 0 failed** (`27` `dod_v01`, `8` codegen, `52` lexer, `2` LSP, `6` parser, `35` sema).
- `./stage0/target/debug/mulk ci --diag=json examples`, `mulk profile examples/first_loop.mlk`, `mulk bindgen`, and `mulk audit --diag=json examples/first_loop.mlk` verified end to end.

---

## [v0.1-alpha-1] - 2026-12-06

### Added
- **CLI Developer, CI & AI-Agent Services (`stage0/cli/src/tools.rs`):**
  - `mulk lint [path...] [--write] [--strict] [--diag=json]` (`[L0101]` unused `allow` capability, `[L0102]` unused `secret`, `[L0103]` missing pure headers, `[L0104]` formatting drift).
  - `mulk ci [path...] [--diag=json]`: single-pass zero-trust CI gate verifying `Mulk.toml`/`Mulk.lock`, semantic/RT checks, and `mulk test`.
  - `mulk mcp`: Model Context Protocol (MCP) JSON-RPC 2.0 server on stdio exposing `check_file`, `inspect_ast`, `query_wcet_budget`, and `list_approved_packages`.
- **Boundary Schema Validation (`mulk.schema` `v0.1-alpha-1` Core — `std/schema/schema_rt.h` & `stage0/`):**
  - `record` field `secret` modifiers, `limit lo..hi` constraints (`[E0317]`), and cross-field `ensure <expr> error: "..."` invariants plus contextual `or` boolean operators.
  - Zero-`malloc` C23 `check(T, from: ...)` and `parse(T, from: ..., maxBytes, maxDepth)` with strict unknown-field rejection, linear-time `Email`/`Uuid`/`Url`/`Ipv4` format verification, automatic `[REDACTED]` secret masking on errors (`schemaLastError()`), and compile-time static `toJsonSchema(T)`.
- **Real-World Showcase Suite (`examples/` — 15 runnable programs):**
  - Added `drone_flight_controller.mlk`, `edge_npu_inference.mlk`, `zero_trust_vault.mlk`, `industrial_plc_safety.mlk`, `iot_mesh_gateway.mlk`, `schema_api_gateway.mlk`, `autonomous_braking_adas.mlk`, `medical_infusion_pump.mlk`, `financial_fix_validator.mlk`, `smart_grid_inverter.mlk`, and `satellite_obc_telemetry.mlk`.
- **Editor & IDE Integrations (`editors/`):**
  - Added `editors/tree-sitter-mulk` incremental grammar + `queries/highlights.scm` and `editors/vscode-mulk` extension wired directly to `mulk-lsp`.

### Verified
- `cargo test --manifest-path stage0/Cargo.toml --workspace`: **128 passed, 0 failed** (`25` `dod_v01`, `8` codegen, `52` lexer, `2` LSP, `6` parser, `35` sema).
- `./stage0/target/debug/mulk test examples`: **15 passed; 0 failed**.
- `./stage0/target/debug/mulk ci --diag=json examples` and `mulk mcp` verified end to end.

---

## [v0.1-alpha] - 2026-12-06

### Added
- **Language Specification & Core Frontend (`spec/`, `stage0/`):**
  - Frozen 6 constitutional design laws and 29-keyword English vocabulary in `spec/00`–`spec/04`.
  - UTF-8 lexer (`stage0/lexer`) with exact byte/line/col spans, nested `/* ... */` comments, and SI unit-suffixed literals (`500.us`, `42.0.NmPerRad`).
  - Typed AST (`stage0/ast`), canonical formatter (`mulk fmt --check --stdout`), and recursive-descent + Pratt parser (`stage0/parser`) with single-pass error recovery.
  - Language server (`stage0/lsp` / `mulk-lsp`) publishing live diagnostics.
- **Compile-Time Verification Engine (`stage0/sema`):**
  - Ownership & move pass (`read`, `edit`, `take`, `let`/`var` mutability: `[E0301]`–`[E0304]`), exhaustive `enum` `match` (`[E0314]`), static `requires`/`ensures` contracts (`[E0315]`), static container bounds (`[E0316]`), `StaticArena<N>`, and `T?` + `??` coalesce.
  - 6D SI dimensional algebra (`[L, M, T, I, Θ, A]`) and spatial coordinate frames (`[E0310]`–`[E0313]`).
  - Fixed-shape tensor verification (`Tensor<[M, N], T>`: `[E0312]`).
  - 7-rule hard real-time verifier for `every:` and `memory: noHeap` (`[E0401]`–`[E0407]`).
  - Zero-ambient-authority `allow` checker + shrink-only attenuation (`[E0501]`), `secret` taint/constant-time pass (`[E0510]`), and zero-trust manifest/dependency rules (`[E0502]`–`[E0504]`).
- **Multi-Target & Direct Native Backends (`stage0/codegen`, `compiler/`):**
  - C23 emitter (with scope-exit secret zeroing and `import c "..."` ABI interop), LLVM IR (`--emit-llvm`), MLIR `linalg`/`tensor` (`--emit-mlir`), NVIDIA PTX 8.0 `sm_87` (`--emit-ptx`), and SPIR-V compute (`--emit-spirv`).
  - Direct deterministic ARM64, x86_64, and RISC-V 64 Mach-O/ELF64 object emitters (`--emit-native-obj`) and zero-linker standalone `ET_EXEC` ELF64 emitters (`--emit-standalone-elf`).
- **Stage-1 Self-Hosting (`compiler/`, `std/core/io_rt.h`):**
  - `compiler/main.mlk` + 8 `.mlk` modules compiling cleanly via `stage0` with byte-for-byte reproducible outputs, pure-`.mlk` `[E0501]`/`[E0510]` verification, structured JSON diagnostics (`MULK_STAGE1_DIAG=json`), runnable C23 output, and ARM64 Mach-O `.o`, ELF64 `.o`, and standalone `ET_EXEC` ELF64 emission (`MULK_STAGE1_ELF_EXEC`).
  - Added `encodeArm64Csel` branchless `CSEL` instruction encoder in `compiler/backends/native.mlk` and bounds/contract guards (`isIndexInBounds`, `holdsStaticContract`) in `compiler/sema.mlk`.
- **Supply Chain, Compliance & Unified CLI (`stage0/cli`):**
  - Implemented `mulk init`, `check`, `fmt`, `build`, `run`, `test` (`--diag=json`), `bench` (`--diag=json`), `audit` (`--diag=json`), `doc`, `clean`, `uninstall`, `doctor`, `approve --lock/--check`, `keygen`, `verify`, `bundle`, and `version`.
  - Release builds (`--release --sign-key`) emit CycloneDX 1.5 SBOMs, capability audits, and RFC 8032 Ed25519 `.provenance.json` signatures.
  - Structured `--diag=json` diagnostics for AI agent loops.
- **Distribution, Installers & Documentation:**
  - Executable-relative and `$MULK_HOME` `std/` sysroot resolution so `mulk` works from any directory outside the repository.
  - Release archive builder (`scripts/build-release-archive.sh`), auto-PATH installer (`scripts/install.sh`), clean uninstaller (`scripts/uninstall.sh`), Homebrew formula (`packaging/homebrew/mulk.rb`), and CI/release workflows (`.github/workflows/ci.yml`, `release.yml`).
  - Release optimization (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true` in `stage0/Cargo.toml`) and full governance/legal files (`LICENSE-APACHE`, `LICENSE-MIT`, `SECURITY.md`, `CONTRIBUTING.md`, `.gitattributes`, `.editorconfig`).
  - Added comprehensive learning guide (`docs.md`), `README.md`, robotics/benchmark harness (`benchmarks/ros2-vs-mulk/`), standard library starter modules (`std/`), and examples (`examples/`).

### Verified
- `cargo test --manifest-path stage0/Cargo.toml --workspace`: **125 passed, 0 failed** (`23` `dod_v01` integration tests, `8` codegen, `52` lexer, `2` LSP, `6` parser, `34` sema).
- Release binary footprint (`macos-aarch64`): `639K` `mulk`, `426K` `mulk-lsp`, `590K` compressed `.tar.gz` release archive, `33K` compiled native binary (`examples/first_loop.mlk`), `148B` standalone ELF64 (`--emit-standalone-elf`).
