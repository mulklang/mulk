# Mulk API & Capability Reference

## Module `std.core` (`std/core/core.mlk`)

`std.core` — Fundamental zero-heap containers and scalar utilities.

Provides stack-friendly slice descriptors, fixed-capacity bump arenas,
status results, and pure bounding helpers usable inside `memory: noHeap`
and hard real-time (`every:`) tasks.

**Imports:**
- `import c "std/core/core_rt.h"`

- **`record Slice`** — `{ ptr: u64, len: u64 }`
  > Contiguous non-owning view (`ptr`, `len`) over a raw memory slice.
  - `ptr: u64` — Base byte address of the slice.
  - `len: u64` — Element count stored in the slice.
- **`record StaticArena`** — `{ base: u64, capacity: u64, used: u64 }`
  > Fixed-capacity bump allocator metadata for zero-`malloc` real-time scratchpads.
  - `base: u64` — Start address of the backing stack buffer.
  - `capacity: u64` — Total byte capacity of the arena.
  - `used: u64` — Number of bytes currently allocated from the arena.
- **`enum Status`** — `{ Ok | Err }`
  > Generic status tag for non-throwing fallible operations.
  - `Ok` — Operation completed without errors.
  - `Err` — Operation failed with a signed status code.
- **`func clampScalar(value: f64, lo: f64, hi: f64) -> f64`** — `allow: []`
  > Clamps `value` inclusively into `[lo, hi]` with zero heap allocations.
- **`func i64ToF64(x: i64) -> f64`** — `allow: []`
  > Converts a signed 64-bit integer `x` cleanly into IEEE-754 `f64` without heap allocation.
- **`func f64ToI64(x: f64) -> i64`** — `allow: []`
  > Truncates finite `f64` `x` toward zero into `i64` (returning `0` on NaN and saturating out-of-range magnitudes safely without UB).

## Module `std.core.env` (`std/core/env.mlk`)

`std.core.env` — Zero-heap `.env` loader and process environment readers.

Reads configuration values without dynamic heap allocation. Requires explicit
`allow: [fs, env]` for loading files from disk and `allow: [env]` for lookups.

**Imports:**
- `import c "std/core/env_rt.h"`
- `import hal.{fs, env}`

- **`func loadDotEnv(path: str) -> i64`** — `allow: [fs, env]`
  > Parses `KEY=VALUE` entries from `path` into the process environment without heap allocation.
  > Existing OS environment variables keep precedence over `.env` entries.
  >
  > - Requires: `allow: [fs, env]`
  > - Returns: Count of parsed keys (`>= 0`), or `-1` if `path` could not be opened.
- **`func envString(key: str, fallback: str) -> str`** — `allow: [env]`
  > Reads an environment variable by `key`, returning `fallback` when unset.
- **`func envInt(key: str, fallback: i64) -> i64`** — `allow: [env]`
  > Reads an environment variable as a base-10 integer, returning `fallback` when unset or invalid.

## Module `std.core.str` (`std/core/str.mlk`)

`std.core.str` — Pure zero-heap string and scalar parsing primitives.

All helpers operate deterministically in `memory: noHeap` with `allow: []`.

**Imports:**
- `import c "std/core/str_rt.h"`

- **`func strLen(s: str) -> i64`** — `allow: []`
  > Returns the byte length of `s`.
- **`func strEq(a: str, b: str) -> bool`** — `allow: []`
  > Returns `true` when `a` and `b` have identical byte sequences.
- **`func strContains(s: str, sub: str) -> bool`** — `allow: []`
  > Returns `true` when `sub` occurs anywhere inside `s`.
- **`func strContainsCi(s: str, sub: str) -> bool`** — `allow: []`
  > Returns `true` when `sub` occurs inside `s` using ASCII case-insensitive comparison.
- **`func strCat(a: str, b: str) -> str`** — `allow: []`
  > Concatenates `a` and `b` in a thread-local zero-heap ring buffer (up to 8191 bytes).
- **`func strPrefix(s: str, n: i64) -> str`** — `allow: []`
  > Returns up to the first `n` bytes of `s` in a thread-local zero-heap ring buffer.
- **`func strStartsWith(s: str, prefix: str) -> bool`** — `allow: []`
  > Returns `true` when `s` starts with `prefix`.
- **`func parseI64(s: str, fallback: i64) -> i64`** — `allow: []`
  > Parses `s` as a signed 64-bit integer, returning `fallback` if invalid.
- **`func parseF64(s: str, fallback: f64) -> f64`** — `allow: []`
  > Parses `s` as an IEEE-754 double (`f64`), returning `fallback` if invalid.

## Module `std.crypto` (`std/crypto/aead.mlk`)

`std.crypto` — Constant-time RFC 8439 ChaCha20-Poly1305 AEAD, SHA-256, and X25519 primitives.

Executes in `memory: noHeap` with `allow: []`. Functions annotated `@declassifies`
live exclusively inside toolchain `std.*` and are audited by `mulk audit --diag=json`.

**Imports:**
- `import c "std/crypto/sha256_rt.h"`
- `import c "std/crypto/pq_aead_rt.h"`

- **`record SealedFrame`** — `{ tag: u64, ciphertext: u64 }`
  > Fixed metadata frame holding an AEAD authentication tag and sealed ciphertext word.
  - `tag: u64` — 64-bit Poly1305 authentication tag prefix.
  - `ciphertext: u64` — Sealed ciphertext payload word.
- **`func ctSelectU64(secret maskZeroOrOne: u64, ifOne: u64, ifZero: u64) -> u64`** — `allow: []`
  > Selects `ifOne` when `maskZeroOrOne == 1` or `ifZero` when `maskZeroOrOne == 0` without branches (`[E0510]` safe).
  >
  > **Security**
  > Runs without branches on the secret mask. `maskZeroOrOne` must be exactly `0` or `1`;
  > any other value gives a meaningless result.
  > The result stays `secret` (this function is not `@declassifies`), so the compiler rejects
  > sending it to a console, file or network sink (`E0510`).
- **`func ctDiffU64(secret a: u64, secret b: u64) -> u64`** — `allow: []`
  > Computes constant-time modular difference (`wrappingSub(a, b)`) on `secret` values without branching.
  >
  > **Security**
  > Runs without branches and wraps on overflow instead of trapping, so timing does not depend on the inputs.
  > The result stays `secret` (this function is not `@declassifies`), so the compiler rejects
  > sending it to a console, file or network sink (`E0510`).
- **`func sealTelemetry(payload: f64, secret key: u64) -> Sealed`** — `allow: []`
  > Seals a public `f64` telemetry reading using `secret` 64-bit `key` into a `Sealed` envelope.
  >
  > **Security**
  > `@declassifies`: the returned `Sealed` envelope is public and may leave the program; the key never does.
  > The key is only 64 bits: use this for telemetry framing, and `chachaSealStr` for general encryption.
- **`func sealedTagU64(s: Sealed) -> u64`** — `allow: []`
  > Extracts the 64-bit authentication tag prefix from a `Sealed` value.
- **`func sealedHex(s: Sealed) -> str`** — `allow: []`
  > Formats a `Sealed` payload and authentication tag as a lowercase hex string.
- **`func sha256Hex(input: str) -> str`** — `allow: []`
  > Computes a FIPS 180-4 SHA-256 digest of `input` as a 64-character lowercase hex string.
- **`func hmacSha256Hex(secret key: str, msg: str) -> str`** — `allow: []`
  > Computes an RFC 2104 HMAC-SHA256 authentication code for `msg` under `secret key` as hex.
  >
  > **Security**
  > `@declassifies`: the returned MAC is public and may leave the program; the key never does.
- **`func chachaSealStr(key: str, nonce: str, plaintext: str) -> str`** — `allow: []`
  > Encrypts `plaintext` with RFC 8439 ChaCha20-Poly1305 using `key` and `nonce`, returning hex ciphertext+tag.
- **`func chachaOpenVerifyStr(key: str, nonce: str, sealedHex: str, expectedPt: str) -> bool`** — `allow: []`
  > Verifies `sealedHex` against `expectedPt` under `key` and `nonce` in constant time.
- **`func x25519PublicHex(secretKeyHex: str) -> str`** — `allow: []`
  > Derives the RFC 7748 Curve25519 public key hex string from a 32-byte private scalar hex string.
- **`func x25519SharedHex(secretKeyHex: str, peerPubHex: str) -> str`** — `allow: []`
  > Performs RFC 7748 Curve25519 ECDH key agreement between `secretKeyHex` and `peerPubHex`.
  > Result remains tainted if derived from a `secret` key.

## Module `std.crypto.pq` (`std/crypto/pq.mlk`)

`std.crypto.pq` — NIST FIPS 202 (SHA3-256 / SHAKE), NIST FIPS 203 ML-KEM-768, NIST FIPS 204 ML-DSA-65, and PQ ChaCha20 helpers.

**Imports:**
- `import c "std/crypto/pq_aead_rt.h"`
- `import c "std/crypto/fips203_rt.h"`
- `import c "std/crypto/fips204_rt.h"`

- **`func sha3Digest256Hex(msg: str) -> str`** — `allow: []`
  > Computes the hex-encoded NIST FIPS 202 SHA3-256 digest of `msg`.
  >
  > **Parameters**
  > - `msg`: Input UTF-8 string to hash.
  >
  > **Returns**
  > Lowercase 64-character hexadecimal SHA3-256 digest.
- **`func fips202SelfTest() -> bool`** — `allow: []`
  > Runs NIST FIPS 202 Known-Answer Tests (`SHA3-256("")`, `SHAKE128("")`, `SHA3-512("abc")`).
  >
  > **Returns**
  > `true` when every FIPS 202 reference KAT vector matches byte-for-byte.
- **`func mlkem768SelfTest() -> bool`** — `allow: []`
  > Runs NIST FIPS 203 ML-KEM-768 roundtrip and implicit-rejection tamper self-tests.
  >
  > **Returns**
  > `true` when KeyGen -> Encaps -> Decaps match identically and tampered ciphertexts trigger rejection.
- **`record MlKem768KeyPair`** — `{ publicKey: Bytes, secretKey: Bytes }`
  > NIST FIPS 203 ML-KEM-768 keypair (`ek` 1184 bytes, `dk` 2400 bytes).
  >
  > **Security**
  > `secretKey` is marked `secret` and tracked by `[E0510]` information-flow analysis.
- **`record MlKem768Encapsulation`** — `{ ciphertext: Bytes, sharedSecret: Bytes }`
  > Output of FIPS 203 ML-KEM-768 encapsulation (`ct` 1088 bytes, `sharedSecret` 32 bytes).
  >
  > **Security**
  > `sharedSecret` is marked `secret` and must be sealed or explicitly `declassify`ed before leaving the trust boundary.
- **`record MlDsa65KeyPair`** — `{ publicKey: Bytes, secretKey: Bytes }`
  > NIST FIPS 204 ML-DSA-65 signing keypair (`pk` 1952 bytes, `sk` 4032 bytes).
  >
  > **Security**
  > `secretKey` is marked `secret` and tracked by `[E0510]` information-flow analysis.
- **`func mlkem768KeyGen() -> MlKem768KeyPair throws(str)`** — `allow: []`
  > Generates a fresh NIST FIPS 203 ML-KEM-768 keypair from 64 bytes of OS CSPRNG entropy.
  >
  > **Security**
  > Draws `d` (32 bytes) and `z` (32 bytes) from the platform CSPRNG (`arc4random_buf` / `getrandom` / `BCryptGenRandom`)
  > and wipes transient seeds and thread-local key buffers before returning. `secretKey` stays `secret`.
  >
  > **Returns**
  > `MlKem768KeyPair` with 1184-byte `publicKey` and 2400-byte `secret secretKey`.
  >
  > **Errors**
  > Throws `str` if OS CSPRNG entropy generation fails.
- **`func mlkem768Encaps(read publicKey: Bytes) -> MlKem768Encapsulation throws(str)`** — `allow: []`
  > Encapsulates a fresh 32-byte ML-KEM-768 shared secret against `publicKey` using OS CSPRNG entropy.
  >
  > **Parameters**
  > - `publicKey`: 1184-byte FIPS 203 encapsulation key (`ek`).
  >
  > **Security**
  > Validates polynomial coefficient range (`q = 3329`), samples fresh `m` (32 bytes) from OS CSPRNG,
  > and wipes thread-local shared-secret scratch buffers before returning. `sharedSecret` stays `secret`.
  >
  > **Returns**
  > `MlKem768Encapsulation` (`ciphertext` 1088 bytes, `sharedSecret` 32 bytes).
  >
  > **Errors**
  > Throws `str` if `publicKey` length/coefficients are invalid or OS CSPRNG entropy fails.
- **`func mlkem768Decaps(read secret secretKey: Bytes, read ciphertext: Bytes) -> Bytes throws(str)`** — `allow: []`
  > Decapsulates `ciphertext` using `secretKey` with constant-time FO implicit rejection.
  >
  > **Parameters**
  > - `secretKey`: 2400-byte `secret` FIPS 203 decapsulation key (`dk`).
  > - `ciphertext`: 1088-byte FIPS 203 ciphertext (`ct`).
  >
  > **Security**
  > Never branches on secret key material or ciphertext verification; corrupted ciphertexts yield a
  > pseudorandom rejection secret and the returned `Bytes` stays tainted as `secret` (`E0510`).
  >
  > **Returns**
  > 32-byte `secret` shared secret.
  >
  > **Errors**
  > Throws `str` if `secretKey` or `ciphertext` length is malformed.
- **`func mldsa65KeyGen() -> MlDsa65KeyPair throws(str)`** — `allow: []`
  > Generates a fresh NIST FIPS 204 ML-DSA-65 signing keypair from 32 bytes of OS CSPRNG entropy.
  >
  > **Security**
  > Draws `xi` (32 bytes) from the OS CSPRNG and zeroes thread-local secret key buffers before returning.
  >
  > **Returns**
  > `MlDsa65KeyPair` with 1952-byte `publicKey` and 4032-byte `secret secretKey`.
  >
  > **Errors**
  > Throws `str` if OS CSPRNG entropy generation fails.
- **`func mldsa65Sign(read secret secretKey: Bytes, read msg: Bytes) -> Bytes throws(str)`** — `allow: []`
  > Signs arbitrary message bytes `msg` under `secretKey` using hedged NIST FIPS 204 ML-DSA-65.
  >
  > **Parameters**
  > - `secretKey`: 4032-byte `secret` ML-DSA-65 signing key (`sk`).
  > - `msg`: Message bytes to sign.
  >
  > **Security**
  > `@declassifies`: returns a public 3309-byte ML-DSA-65 signature (`sig`) while keeping `secretKey` non-leaking
  > and drawing fresh 32-byte `rnd` hedged randomness from the OS CSPRNG.
  >
  > **Returns**
  > 3309-byte ML-DSA-65 signature.
  >
  > **Errors**
  > Throws `str` if `secretKey` length/format is invalid or OS CSPRNG entropy fails.
- **`func mldsa65Verify(read publicKey: Bytes, read msg: Bytes, read sig: Bytes) -> bool`** — `allow: []`
  > Verifies a NIST FIPS 204 ML-DSA-65 `sig` over `msg` against `publicKey`.
  >
  > **Parameters**
  > - `publicKey`: 1952-byte ML-DSA-65 verification key (`pk`).
  > - `msg`: Signed message bytes.
  > - `sig`: 3309-byte ML-DSA-65 signature.
  >
  > **Returns**
  > `true` iff `sig` is a valid FIPS 204 signature over `msg` under `publicKey`.
- **`func pqBytesCtEq(read secret a: Bytes, read secret b: Bytes) -> bool`** — `allow: []`
  > Compares two non-empty byte buffers in constant time without branching on secret contents.
  >
  > **Security**
  > `@declassifies`: returns only the boolean equality decision (`false` if either input is empty, mismatched in length, or differs in any byte).
- **`func mlkem768DeriveShared(secret keySeed: u64, msgSeed: u64) -> u64`** — `allow: []`
  > Test-only helper: derives a 64-bit shared-secret fold via deterministic FIPS 203 ML-KEM-768 seeds.
  >
  > **Parameters**
  > - `keySeed`: Test-only 64-bit key seed (`secret` tainted; do not use in production — use `mlkem768KeyGen`).
  > - `msgSeed`: Test-only message seed.
  >
  > **Security**
  > **Test-only helper** (only 64 bits of seed entropy). Production code MUST use `mlkem768KeyGen`,
  > `mlkem768Encaps`, and `mlkem768Decaps`, which draw full 256-bit seeds from the OS CSPRNG.
  >
  > **Returns**
  > 64-bit fold of the derived ML-KEM-768 shared secret (keeps `secret` taint).
- **`func sealPostQuantum(secret key: u64, msg: u64, nonce: u64) -> u64`** — `allow: []`
  > Test-only helper: seals scalar `msg` using `secret key` and an NTT-mixed `nonce` checksum.
  >
  > **Security**
  > **Test-only helper** (64-bit key). Production code should use `std.crypto.aead` or `mlkem768KeyGen`/`mlkem768Encaps`.
- **`func mldsa65SelfTest() -> bool`** — `allow: []`
  > Runs NIST FIPS 204 ML-DSA-65 keygen, signing, verification, and tamper-rejection self-tests.
  >
  > **Returns**
  > `true` when keypair generation, signing, verification, and message/signature/key tamper rejection all succeed.
  >
  > **Example**
  > ```mulk
  > module doc.pq_mldsa_example
  > import std.crypto.pq.{mldsa65SelfTest}
  >
  > func ok() -> bool
  >     allow: []
  > {
  >     return mldsa65SelfTest()
  > }
  > ```
- **`func mldsa65SignVerify(secret keySeed: u64, msg: str) -> bool`** — `allow: []`
  > Test-only helper: derives an ML-DSA-65 keypair from 64-bit `keySeed`, signs `msg`, and verifies it.
  >
  > **Parameters**
  > - `keySeed`: Test-only 64-bit signing key seed (`secret` tainted; do not use in production — use `mldsa65KeyGen`).
  > - `msg`: Input UTF-8 message string to sign and verify.
  >
  > **Security**
  > **Test-only helper** (64-bit seed). Production code MUST use `mldsa65KeyGen`, `mldsa65Sign`, and `mldsa65Verify`.
  >
  > **Returns**
  > `true` when signing and signature verification succeed.
- **`func mldsa65SignDigest(secret keySeed: u64, msg: str) -> u64`** — `allow: []`
  > Test-only helper: signs `msg` with ML-DSA-65 derived from 64-bit `keySeed` and returns a 64-bit fold.
  >
  > **Parameters**
  > - `keySeed`: Test-only 64-bit signing key seed (`secret` tainted; production code should use `mldsa65KeyGen` + `mldsa65Sign`).
  > - `msg`: Input UTF-8 message string to sign.
  >
  > **Security**
  > **Test-only helper** (64-bit seed). Returns a 64-bit signature fold that retains `secret` taint.
  >
  > **Returns**
  > Verified 64-bit signature fold derived from `keySeed`.

## Module `std.data.bullmq` (`std/data/bullmq.mlk`)

`std.data.bullmq` — Zero-heap distributed priority job queue backed by Redis/Valkey.

Requires `allow: [net]` for queue coordination with retry and dead-letter-queue (DLQ) semantics.

**Imports:**
- `import c "std/data/bullmq_rt.h"`
- `import hal.{net}`

- **`func queueOpen(name: str, redisConn: i64) -> i64`** — `allow: [net]`
  > Opens or binds a named BullMQ queue handle over an active Redis/Valkey connection.
- **`func queueAdd(queue: i64, jobName: str, payloadJson: str, priority: i64) -> i64`** — `allow: [net]`
  > Enqueues job `jobName` with JSON payload and integer `priority`, returning its job ID.
- **`func queueTakeNext(queue: i64) -> i64`** — `allow: [net]`
  > Claims the highest-priority waiting job ID from `queue`, or returns `-1` if empty.
- **`func queueComplete(queue: i64, jobId: i64) -> i64`** — `allow: [net]`
  > Marks active `jobId` in `queue` as completed (`1` on success).
- **`func queueFail(queue: i64, jobId: i64, maxAttempts: i64) -> i64`** — `allow: [net]`
  > Records failure on `jobId`; requeues up to `maxAttempts` before moving to DLQ.

## Module `std.data.drivers` (`std/data/drivers.mlk`)

`std.data.drivers` — Zero-heap multi-protocol streaming drivers (`ADBC`, `Kafka`, `RESP3`, `MQTT 5`, `PG3`).

**Imports:**
- `import c "std/data/data_rt.h"`
- `import hal.{net}`

- **`record DataEvent`** — `{ topic: str, partition: i64, bytes: i64 }`
  > Validated streaming event metadata record with compile-time range constraints.
  - `topic: str` — Target stream/topic name.
  - `partition: i64` — Zero-based partition ID (`0..1024`).
  - `bytes: i64` — Bounded payload size in bytes (`1..1048576`).
- **`func emitDataPipeline(topic: str, sql: str, qos: i64) -> i64`** — `allow: [net]`
  > Emits a unified multi-protocol data pipeline batch across ADBC, Kafka, RESP3, MQTT 5, and PG3.

## Module `std.data.dynamo` (`std/data/dynamo.mlk`)

`std.data.dynamo` — Zero-heap DynamoDB PK/SK partition engine, conditional writes, streams & SigV4.

Network operations require `allow: [net]`; request signing (`dynamoSignSigV4`) is pure (`allow: []`).

**Imports:**
- `import c "std/data/nosql_rt.h"`
- `import hal.{net}`

- **`func dynamoOpen(tableName: str, endpoint: str) -> i64`** — `allow: [net]`
  > Opens a DynamoDB table session for `tableName` at `endpoint`.
- **`func dynamoPutItem(table: i64, pk: str, sk: str, attrsJson: str) -> i64`** — `allow: [net]`
  > Unconditionally writes or overwrites item `(pk, sk)` with `attrsJson`.
- **`func dynamoPutIfAbsent(table: i64, pk: str, sk: str, attrsJson: str) -> i64`** — `allow: [net]`
  > Conditionally inserts item `(pk, sk)` (`attribute_not_exists(pk)`); returns `-2` on conflict.
- **`func dynamoUpdateConditional(table: i64, pk: str, sk: str, expectedRev: i64, attrsJson: str) -> i64`** — `allow: [net]`
  > Updates item `(pk, sk)` only if its revision equals `expectedRev`; returns `-2` on conflict.
- **`func dynamoGetItem(table: i64, pk: str, sk: str) -> str`** — `allow: [net]`
  > Reads an item JSON payload by primary key `(pk, sk)`.
- **`func dynamoQueryPkPrefix(table: i64, pk: str, skPrefix: str) -> str`** — `allow: [net]`
  > Queries items under partition key `pk` matching sort-key prefix `skPrefix` (`begins_with`).
- **`func dynamoDeleteItem(table: i64, pk: str, sk: str) -> i64`** — `allow: [net]`
  > Deletes item `(pk, sk)` from `table`.
- **`func dynamoStreamPoll(table: i64, sinceSeq: i64) -> str`** — `allow: [net]`
  > Polls DynamoDB change-stream records emitted since sequence number `sinceSeq`.
- **`func dynamoSignSigV4(secret secretKey: str, dateYyyymmdd: str, region: str, targetOp: str, payloadJson: str) -> str`** — `allow: []`
  > Computes an AWS Signature Version 4 (HMAC-SHA256) request signature using `secretKey`.
  >
  > **Security**
  > `secretKey` is the AWS secret access key; load it from the environment or a secret store, never from source.
  > The result stays `secret` (this function is not `@declassifies`), so the compiler rejects
  > sending it to a console, file or network sink (`E0510`).
- **`func dynamoClose(table: i64) -> i64`** — `allow: [net]`
  > Closes a DynamoDB table handle and releases resources.

## Module `std.data.mongo` (`std/data/mongo.mlk`)

`std.data.mongo` — Zero-heap MongoDB document store & `OP_MSG` (opcode `2013`) wire codec.

Connection and CRUD calls require `allow: [net]`; wire-frame helpers run pure (`allow: []`).

**Imports:**
- `import c "std/data/nosql_rt.h"`
- `import hal.{net}`

- **`func mongoConnect(uri: str) -> i64`** — `allow: [net]`
  > Connects to a MongoDB URI (`mongodb://`, `mongodb+srv://`, or local loopback), returning a handle.
- **`func mongoInsertOne(conn: i64, collection: str, id: str, docJson: str) -> i64`** — `allow: [net]`
  > Inserts JSON/BSON document `docJson` into `collection` with `_id = id`; returns `-2` on duplicate `_id`.
- **`func mongoFindOne(conn: i64, collection: str, filterKey: str, filterVal: str) -> str`** — `allow: [net]`
  > Queries `collection` for the first document matching `filterKey == filterVal`.
- **`func mongoUpdateOne(conn: i64, collection: str, id: str, newDocJson: str) -> i64`** — `allow: [net]`
  > Updates document `_id = id` inside `collection` with `newDocJson`.
- **`func mongoDeleteOne(conn: i64, collection: str, id: str) -> i64`** — `allow: [net]`
  > Deletes document `_id = id` from `collection`.
- **`func mongoCount(conn: i64, collection: str) -> i64`** — `allow: [net]`
  > Returns total document count inside `collection`.
- **`func mongoCreateIndex(conn: i64, collection: str, field: str) -> i64`** — `allow: [net]`
  > Creates a secondary index on `field` inside `collection`.
- **`func mongoEncodeOpMsgHex(command: str, collection: str, dbName: str, reqId: i64) -> str`** — `allow: []`
  > Encodes a MongoDB `OP_MSG` (`2013`) wire command frame as lowercase hex.
- **`func mongoVerifyOpMsgHex(opMsgHex: str) -> i64`** — `allow: []`
  > Validates a hex-encoded MongoDB `OP_MSG` header and BSON section length (`>= 0` on valid).
- **`func mongoClose(conn: i64) -> i64`** — `allow: [net]`
  > Closes a MongoDB handle and frees session resources.

## Module `std.data.postgres` (`std/data/postgres.mlk`)

`std.data.postgres` — Zero-heap PostgreSQL Wire v3 client (`SCRAM-SHA-256`, SQL queries & pgvector).

All operations execute over `allow: [net]` without heap allocation.

**Imports:**
- `import c "std/data/pg_rt.h"`
- `import hal.{net}`

- **`func pgConnect(url: str) -> i64`** — `allow: [net]`
  > Connects to PostgreSQL using `url` (`postgresql://...`), returning a connection handle.
- **`func pgConnectStrict(url: str) -> i64`** — `allow: [net]`
  > Connects to PostgreSQL strictly requiring verified live TCP + authentication (`-1` on fallback/failure).
- **`func pgIsTcpLive(conn: i64) -> bool`** — `allow: [net]`
  > Returns `true` when `conn` is backed by a live TCP socket session.
- **`func pgExec(conn: i64, sql: str) -> i64`** — `allow: [net]`
  > Executes a DDL or DML SQL statement on `conn`.
- **`func pgQuery(conn: i64, sql: str) -> i64`** — `allow: [net]`
  > Executes a SQL query and hydrates `RowDescription` / `DataRow` result sets.
- **`func pgRowCount(conn: i64) -> i64`** — `allow: [net]`
  > Returns the number of hydrated rows from the most recent `pgQuery`.
- **`func pgColCount(conn: i64) -> i64`** — `allow: [net]`
  > Returns the column count from the most recent `pgQuery`.
- **`func pgCellStr(conn: i64, row: i64, col: i64) -> str`** — `allow: [net]`
  > Reads hydrated cell `(row, col)` as a string.
- **`func pgCellI64(conn: i64, row: i64, col: i64) -> i64`** — `allow: [net]`
  > Reads hydrated cell `(row, col)` parsed as a signed 64-bit integer.
- **`func pgInsertLedger(conn: i64, refId: str, cents: i64) -> i64`** — `allow: [net]`
  > Inserts a committed financial ledger entry `(refId, cents)` inside PostgreSQL.
- **`func pgCommittedTotalCents(conn: i64) -> i64`** — `allow: [net]`
  > Queries the committed ledger sum in integer cents.
- **`func pgClose(conn: i64) -> i64`** — `allow: [net]`
  > Closes a PostgreSQL connection handle cleanly.
- **`func pgVectorSearch(conn: i64, table: str, embCol: str, idCol: str, vecLiteral: str, limit: i64) -> i64`** — `allow: [net]`
  > Runs a cosine nearest-neighbor pgvector search over `table.embCol` returning matched count/status.

## Module `std.data.redis` (`std/data/redis.mlk`)

`std.data.redis` — Zero-heap Redis & Valkey RESP3 client (`redis://`, `rediss://`, `valkeys://`, `memory://`).

**Imports:**
- `import c "std/data/redis_rt.h"`
- `import hal.{net}`

- **`func redisConnect(url: str) -> i64`** — `allow: [net]`
  > Connects to Redis or Valkey at `url`, returning a connection handle.
- **`func redisSet(conn: i64, key: str, value: str) -> i64`** — `allow: [net]`
  > Stores string `value` under `key`.
- **`func redisGet(conn: i64, key: str) -> str`** — `allow: [net]`
  > Fetches string value stored at `key`, or `""` if missing.
- **`func redisIncr(conn: i64, key: str) -> i64`** — `allow: [net]`
  > Atomically increments integer counter at `key` and returns the new value.
- **`func redisClose(conn: i64) -> i64`** — `allow: [net]`
  > Closes Redis/Valkey handle `conn`.

## Module `std.data.sqlite` (`std/data/sqlite.mlk`)

`std.data.sqlite` — Zero-dependency embedded SQLite3 persistence engine (`allow: [fs]`).

**Imports:**
- `import c "std/data/sqlite_rt.h"`
- `import hal.{fs}`

- **`func sqliteOpen(path: str) -> i64`** — `allow: [fs]`
  > Opens a file-backed or `:memory:` SQLite3 database handle.
- **`func sqliteExec(db: i64, sql: str) -> i64`** — `allow: [fs]`
  > Executes raw DDL or DML SQL statement `sql` on `db`.
- **`func sqliteInsert(db: i64, table: str, key: str, value: str, amount: i64) -> i64`** — `allow: [fs]`
  > Inserts a key/value/amount row into `table` cleanly using parameterized statements.
- **`func sqliteCount(db: i64, table: str) -> i64`** — `allow: [fs]`
  > Returns total row count in `table`.
- **`func sqliteFindVal(db: i64, table: str, key: str) -> str`** — `allow: [fs]`
  > Looks up the value column for `key` inside `table`.
- **`func sqliteLastStr(db: i64) -> str`** — `allow: [fs]`
  > Returns the last string message/result recorded on handle `db`.
- **`func sqliteClose(db: i64) -> i64`** — `allow: [fs]`
  > Closes SQLite database handle `db`.
- **`func sqlitePrepare(db: i64, sql: str) -> i64`** — `allow: [fs]`
  > Prepares a parameterized SQL statement or `SELECT` cursor on database handle `db`.
  >
  > **Errors**
  > Returns `-1` when `db` is invalid or SQL compilation fails; inspect [`sqliteLastError`] for details.
  >
  > **Security**
  > Uses prepared statements (`?1`, `?2`, ...) so bound parameters cannot inject SQL syntax.
- **`func sqliteBindStr(stmt: i64, pos1: i64, val: str) -> i64`** — `allow: [fs]`
  > Binds UTF-8 string `val` at 1-based parameter slot `pos1` on prepared cursor `stmt`.
- **`func sqliteBindI64(stmt: i64, pos1: i64, val: i64) -> i64`** — `allow: [fs]`
  > Binds 64-bit signed integer `val` at 1-based parameter slot `pos1` on prepared cursor `stmt`.
- **`func sqliteBindF64(stmt: i64, pos1: i64, val: f64) -> i64`** — `allow: [fs]`
  > Binds 64-bit floating-point `val` at 1-based parameter slot `pos1` on prepared cursor `stmt`.
- **`func sqliteBindNull(stmt: i64, pos1: i64) -> i64`** — `allow: [fs]`
  > Binds SQL `NULL` at 1-based parameter slot `pos1` on prepared cursor `stmt`.
- **`func sqliteStep(stmt: i64) -> i64`** — `allow: [fs]`
  > Advances cursor `stmt` to the next result row (`1` = row ready, `0` = done, `-1` = error).
- **`func sqliteColCount(stmt: i64) -> i64`** — `allow: [fs]`
  > Returns the number of columns produced by prepared cursor `stmt`.
- **`func sqliteColName(stmt: i64, col0: i64) -> str`** — `allow: [fs]`
  > Returns the SQL result column name at zero-based index `col0`.
- **`func sqliteColIsNull(stmt: i64, col0: i64) -> bool`** — `allow: [fs]`
  > Returns `true` when column `col0` of the current row in `stmt` is SQL `NULL`.
- **`func sqliteColStr(stmt: i64, col0: i64) -> str`** — `allow: [fs]`
  > Reads column `col0` of the current row in `stmt` as a dynamically sized UTF-8 string.
- **`func sqliteColI64(stmt: i64, col0: i64) -> i64`** — `allow: [fs]`
  > Reads column `col0` of the current row in `stmt` as an `i64`.
- **`func sqliteColF64(stmt: i64, col0: i64) -> f64`** — `allow: [fs]`
  > Reads column `col0` of the current row in `stmt` as an `f64`.
- **`func sqliteReset(stmt: i64) -> i64`** — `allow: [fs]`
  > Resets cursor `stmt` and clears parameter bindings for reuse.
- **`func sqliteFinalize(stmt: i64) -> i64`** — `allow: [fs]`
  > Finalizes and releases prepared cursor `stmt`.
- **`func sqliteChanges(db: i64) -> i64`** — `allow: [fs]`
  > Returns the number of rows modified by the most recent DML statement on `db`.
- **`func sqliteLastError() -> str`** — `allow: [fs]`
  > Returns the last SQLite diagnostic error message captured on this thread.

## Module `mulk.db` (`std/db/db.mlk`)

`mulk.db` — Zero-GC compile-time relational ORM runtime backed by `libsqlite3`, PostgreSQL v3, and Apache Arrow.

Paired with compiler passes (`[E0601]`–`[E0605]`) that enforce parameterized binds,
`@tenantScoped` isolation, `@foreign` keys, optimistic `@version`, and `@encrypted(.aead)` columns.

**Imports:**
- `import c "std/db/db_rt.h"`
- `import c "std/crypto/pq_aead_rt.h"`
- `import hal.{fs, net}`

- **`func dbOpenSqlite(path: str) -> i64`** — `allow: [fs]`
  > Opens a file or `:memory:` SQLite3 database handle for ORM operations (`allow: [fs]`).
- **`func dbOpenPostgres(dsn: str) -> i64`** — `allow: [net]`
  > Opens a PostgreSQL connection from DSN for ORM queries (`allow: [net]`).
- **`func dbClose(conn: i64) -> i64`** — `allow: [fs]`
  > Closes an open database handle cleanly (`0` on success).
- **`func dbSql(conn: i64, queryText: str) -> i64`** — `allow: [fs]`
  > Executes a SQL statement on `conn`.
- **`func dbPrepare(conn: i64, queryText: str) -> i64`** — `allow: [fs]`
  > Prepares a parameterized SQL statement handle on `conn`.
- **`func dbBindStr(stmt: i64, pos1: i64, value: str) -> i64`** — `allow: [fs]`
  > Binds string `value` to 1-based parameter slot `pos1` on prepared `stmt`.
- **`func dbBindI64(stmt: i64, pos1: i64, value: i64) -> i64`** — `allow: [fs]`
  > Binds 64-bit integer `value` to 1-based parameter slot `pos1` on prepared `stmt`.
- **`func dbBindF64(stmt: i64, pos1: i64, value: f64) -> i64`** — `allow: [fs]`
  > Binds 64-bit float `value` to 1-based parameter slot `pos1` on prepared `stmt`.
- **`func dbStep(stmt: i64) -> i64`** — `allow: [fs]`
  > Advances prepared statement `stmt` by one row (`100` for row ready, `101` for done).
- **`func dbColStr(stmt: i64, col0: i64) -> str`** — `allow: [fs]`
  > Reads 0-based text column `col0` from the current row of `stmt`.
- **`func dbColI64(stmt: i64, col0: i64) -> i64`** — `allow: [fs]`
  > Reads 0-based `i64` column `col0` from the current row of `stmt`.
- **`func dbColF64(stmt: i64, col0: i64) -> f64`** — `allow: [fs]`
  > Reads 0-based `f64` column `col0` from the current row of `stmt`.
- **`func dbFinish(stmt: i64) -> i64`** — `allow: [fs]`
  > Finalizes and frees prepared statement `stmt`.
- **`func dbChanges(conn: i64) -> i64`** — `allow: [fs]`
  > Returns rows modified by the most recent DML operation on `conn`.
- **`func dbLastError() -> str`** — `allow: []`
  > Returns the most recent database error message without touching FS capabilities.
- **`func dbInsertRow(conn: i64, tableName: str, key: str, value: str, revOrAmount: i64) -> i64`** — `allow: [fs]`
  > Executes a parameterized row insert into `tableName`.
- **`func dbUpdateVersioned(conn: i64, tableName: str, key: str, expectedRev: i64, newValue: str) -> i64`** — `allow: [fs]`
  > Updates a row guarded by optimistic concurrency revision `expectedRev` (`-2` on version conflict).
- **`func dbFindValue(conn: i64, tableName: str, key: str) -> str`** — `allow: [fs]`
  > Looks up a single value by key in `tableName`.
- **`func dbCountRows(conn: i64, tableName: str) -> i64`** — `allow: [fs]`
  > Counts rows in `tableName`.
- **`func dbBeginTx(conn: i64) -> i64`** — `allow: [fs]`
  > Begins a database transaction on `conn`.
- **`func dbCommitTx(conn: i64) -> i64`** — `allow: [fs]`
  > Commits the active database transaction on `conn`.
- **`func dbRollbackTx(conn: i64) -> i64`** — `allow: [fs]`
  > Rolls back the active database transaction on `conn`.
- **`func dbSavepoint(conn: i64, name: str) -> i64`** — `allow: [fs]`
  > Creates a nested SQL `SAVEPOINT` after validating `name` is a safe identifier.
- **`func dbReleaseSavepoint(conn: i64, name: str) -> i64`** — `allow: [fs]`
  > Releases a nested SQL `SAVEPOINT` named `name`.
- **`func dbRollbackTo(conn: i64, name: str) -> i64`** — `allow: [fs]`
  > Rolls back transaction state to nested `SAVEPOINT` `name`.
- **`func dbSealEncryptedCol(keyHex: str, nonceHex: str, plaintext: str) -> str`** — `allow: []`
  > Encrypts a column value via ChaCha20-Poly1305 AEAD for `@encrypted(.aead)` storage.
- **`func dbVerifyEncryptedCol(keyHex: str, nonceHex: str, sealedHex: str, expected: str) -> bool`** — `allow: []`
  > Verifies an AEAD-encrypted column payload against `expected` plaintext.
- **`func dbVectorCosineDist(a0: f64, a1: f64, a2: f64, a3: f64, b0: f64, b1: f64, b2: f64, b3: f64) -> f64`** — `allow: []`
  > Computes cosine distance between two 4D vectors (pgvector `<=>` semantics).
- **`func dbOutboxPush(conn: i64, topic: str, payload: str) -> i64`** — `allow: [fs]`
  > Appends an atomic event into the `_mulk_outbox` transactional outbox table.
- **`func dbPgWireCheck(queryText: str, orgId: str) -> i64`** — `allow: [net]`
  > Encodes and verifies a PostgreSQL Wire v3 `Parse` + `Bind` frame for `queryText` and `orgId`.
- **`func dbArrowSumI64(a0: i64, a1: i64, a2: i64, a3: i64) -> i64`** — `allow: []`
  > Computes a zero-copy 4-lane Apache Arrow `i64` columnar sum.
- **`func dbArrowDotF64(a0: f64, a1: f64, b0: f64, b1: f64) -> f64`** — `allow: []`
  > Computes a zero-copy Apache Arrow 2D `f64` columnar dot product.
- **`func dbPoolRegister(conn: i64, isReplica: i64) -> i64`** — `allow: [fs]`
  > Registers connection `conn` with the lock-free C11 `_Atomic` primary/replica pool.
- **`func dbPoolAcquire(preferReplica: i64) -> i64`** — `allow: [fs]`
  > Acquires an idle connection handle from the lock-free pool (`preferReplica != 0` prefers read replicas).
- **`func dbPoolRelease(conn: i64) -> i64`** — `allow: [fs]`
  > Returns `conn` cleanly back to the lock-free connection pool.

## Module `std.db.vector` (`std/db/vector.mlk`)

`std.db.vector` — Zero-heap native VectorDB (`cosine` / `l2` / `dot`), metadata pre-filtering, Int8 quantization & `MVEC1` snapshots.

**Imports:**
- `import c "std/db/vector_rt.h"`
- `import hal.{fs}`

- **`func vecOpen(collection: str, dims: i64, metric: str) -> i64`** — `allow: []`
  > Opens a zero-heap VectorDB collection with `dims` dimensions and distance `metric` (`cosine`, `l2`, or `dot`).
- **`func vecUpsert(col: i64, id: str, vectorCsv: str, metadataJson: str) -> i64`** — `allow: []`
  > Inserts or updates vector embedding `id` from CSV floats `vectorCsv` alongside `metadataJson`.
- **`func vecUpsert4(col: i64, id: str, metadataJson: str, v0: f64, v1: f64, v2: f64, v3: f64) -> i64`** — `allow: []`
  > Inserts or updates a 4D vector `(v0, v1, v2, v3)` without CSV parsing overhead.
- **`func vecSearch(col: i64, queryCsv: str, topK: i64, filterKey: str, filterVal: str) -> str`** — `allow: []`
  > Searches the top-K nearest neighbors matching optional metadata filter `filterKey == filterVal`.
- **`func vecBestId(col: i64, queryCsv: str, filterKey: str, filterVal: str) -> str`** — `allow: []`
  > Returns the ID of the nearest vector matching optional metadata predicate `filterKey == filterVal`.
- **`func vecBestScore(col: i64, queryCsv: str, filterKey: str, filterVal: str) -> f64`** — `allow: []`
  > Returns the similarity/distance score of the top-1 matching vector.
- **`func vecDelete(col: i64, id: str) -> i64`** — `allow: []`
  > Removes vector entry `id` from collection `col`.
- **`func vecCount(col: i64) -> i64`** — `allow: []`
  > Returns the number of indexed vectors currently stored in `col`.
- **`func vecGetMeta(col: i64, id: str) -> str`** — `allow: []`
  > Fetches the stored JSON metadata string for vector `id`.
- **`func vecQuantizeI8(vectorCsv: str, dims: i64) -> i64`** — `allow: []`
  > Performs scalar Int8 quantization over `vectorCsv` and returns its verification checksum.
- **`func vecSaveSnapshot(col: i64, path: str) -> i64`** — `allow: [fs]`
  > Persists collection `col` to disk in validated binary `MVEC1` snapshot format (`allow: [fs]`).
- **`func vecLoadSnapshot(col: i64, path: str) -> i64`** — `allow: [fs]`
  > Loads a persisted `MVEC1` snapshot file into collection `col` with bounds/norm validation (`allow: [fs]`).
- **`func vecHttpSearchJson(col: i64, queryCsv: str, topK: i64, filterKey: str, filterVal: str) -> str`** — `allow: []`
  > Formats top-K filtered VectorDB results as a Qdrant-style JSON search response.
- **`func vecClose(col: i64) -> i64`** — `allow: []`
  > Closes collection handle `col`.
- **`func vecIndexKind(col: i64) -> str`** — `allow: []`
  > Returns the active index structure name (`hnsw` / `flat`) for collection `col`.

## Module `std.fmt.bin` (`std/fmt/bin.mlk`)

`std.fmt.bin` — Zero-heap binary wire codecs (MessagePack, CBOR, Protobuf, and `MZCF` zero-copy frames).

**Imports:**
- `import c "std/fmt/bin_rt.h"`

- **`func mpackEncodeMap2Hex(k1: str, v1: str, k2: str, v2: i64) -> str`** — `allow: []`
  > Encodes a two-entry map `(k1 -> v1, k2 -> v2)` into MessagePack hex format.
- **`func mpackGetStrHex(hex: str, key: str) -> str`** — `allow: []`
  > Reads a string value for `key` from a hex-encoded MessagePack map.
- **`func mpackGetI64Hex(hex: str, key: str, defVal: i64) -> i64`** — `allow: []`
  > Reads an integer value for `key` from a hex-encoded MessagePack map, returning `defVal` if absent.
- **`func cborEncodeMap2Hex(k1: str, v1: str, k2: str, v2: i64) -> str`** — `allow: []`
  > Encodes a two-entry deterministic RFC 8949 CBOR map into hex format.
- **`func cborGetStrHex(hex: str, key: str) -> str`** — `allow: []`
  > Reads a string value for `key` from a hex-encoded CBOR map.
- **`func cborGetI64Hex(hex: str, key: str, defVal: i64) -> i64`** — `allow: []`
  > Reads an integer value for `key` from a hex-encoded CBOR map, returning `defVal` if absent.
- **`func pbEncodeMsg3Hex(f1Str: str, f2Int: i64, f3Str: str) -> str`** — `allow: []`
  > Encodes a 3-field Protobuf wire message `(field1=str, field2=varint/ZigZag i64, field3=str)` as hex.
- **`func pbReadStrHex(hex: str, fieldNum: i64) -> str`** — `allow: []`
  > Decodes string field `fieldNum` from hex-encoded Protobuf wire bytes.
- **`func pbReadI64Hex(hex: str, fieldNum: i64, defVal: i64) -> i64`** — `allow: []`
  > Decodes integer field `fieldNum` from hex-encoded Protobuf wire bytes, or returns `defVal`.
- **`func zcPackHex(slot0: i64, slot1: i64, valF64: f64, str0: str, str1: str) -> str`** — `allow: []`
  > Packs scalars and two strings into a fixed-offset `MZCF` zero-copy little-endian binary frame as hex.
- **`func zcReadI64Hex(hex: str, slot: i64) -> i64`** — `allow: []`
  > Reads integer field at `slot` directly by fixed offset from an `MZCF` frame hex string.
- **`func zcReadF64Hex(hex: str) -> f64`** — `allow: []`
  > Reads the IEEE-754 `f64` scalar field from an `MZCF` frame hex string.
- **`func zcReadStrHex(hex: str, slot: i64) -> str`** — `allow: []`
  > Reads string field at `slot` by offset from an `MZCF` frame hex string.

## Module `std.fmt.columnar` (`std/fmt/columnar.mlk`)

`std.fmt.columnar` — Zero-heap HuggingFace `safetensors` weight packing & Arrow IPC (`ARROW1`) analytics.

**Imports:**
- `import c "std/fmt/columnar_rt.h"`

- **`func stPackF32Weights4Hex(tensorName: str, w0: f64, w1: f64, w2: f64, w3: f64, rows: i64, cols: i64) -> str`** — `allow: []`
  > Packs four `f32` tensor weights into a HuggingFace `safetensors` binary frame hex string.
- **`func stReadHeaderJsonHex(hex: str) -> str`** — `allow: []`
  > Extracts the JSON metadata header from a hex-encoded `safetensors` payload.
- **`func stReadF32AtHex(hex: str, elemIdx: i64) -> f64`** — `allow: []`
  > Reads IEEE-754 `f32` weight element `elemIdx` from a hex-encoded `safetensors` buffer.
- **`func stDotF32Hex(hexA: str, hexB: str, count: i64) -> f64`** — `allow: []`
  > Computes the dot product of `count` `f32` weights across two hex-encoded `safetensors` buffers.
- **`func colOpen(name: str, ncols: i64) -> i64`** — `allow: []`
  > Opens a named zero-heap in-memory columnar table with `ncols` numeric columns.
- **`func colAppendCsv(tbl: i64, csv: str, hasHeader: i64) -> i64`** — `allow: []`
  > Appends CSV rows into columnar table `tbl` (`hasHeader != 0` skips header row), returning added count.
- **`func colRowCount(tbl: i64) -> i64`** — `allow: []`
  > Returns total row count stored in columnar table `tbl`.
- **`func colSumF64(tbl: i64, colIdx: i64) -> f64`** — `allow: []`
  > Computes columnar sum over zero-based column `colIdx`.
- **`func colDotF64(tbl: i64, colA: i64, colB: i64) -> f64`** — `allow: []`
  > Computes columnar inner dot product across columns `colA` and `colB`.
- **`func colExportArrowIpcHex(tbl: i64) -> str`** — `allow: []`
  > Serializes columnar table `tbl` into Apache Arrow IPC (`ARROW1`) wire format as hex.
- **`func colVerifyArrowIpcHex(hex: str) -> i64`** — `allow: []`
  > Validates a hex-encoded Arrow IPC `ARROW1` stream and returns its row count (`< 0` on invalid).
- **`func colClose(tbl: i64) -> i64`** — `allow: []`
  > Closes columnar table handle `tbl`.

## Module `std.fmt.markdown` (`std/fmt/markdown.mlk`)

`std.fmt.markdown` — Zero-heap GitHub-Flavored Markdown parser, heading/snippet extractor, and XSS-safe HTML5 preview renderer.

**Imports:**
- `import c "std/fmt/markdown_rt.h"`

- **`func mdToHtml(md: str) -> str`** — `allow: []`
  > Converts GitHub-Flavored Markdown (`md`) into an XSS-safe HTML fragment (`h1`–`h6`, `pre/code`, lists, task lists, tables, blockquotes, links, bold/italic).
- **`func mdToDocumentHtml(title: str, md: str) -> str`** — `allow: []`
  > Renders `md` into a standalone responsive HTML5 preview document with built-in light/dark theme styling.
- **`func mdExtractHeadingsJson(md: str) -> str`** — `allow: []`
  > Extracts all Markdown headings outside code fences as a JSON array (`level`, `line`, `text`, `slug`).
- **`func mdExtractCodeBlocksJson(md: str, langFilter: str) -> str`** — `allow: []`
  > Extracts fenced code blocks (`lang`, `line`, `code`) as JSON, filtered by `langFilter` (or `""` for all).
- **`func mdCountWords(md: str) -> i64`** — `allow: []`
  > Counts alphanumeric prose words in `md` outside fenced code blocks.

## Module `std.fmt.text` (`std/fmt/text.mlk`)

`std.fmt.text` — Zero-heap parsers & converters for JSON (RFC 8259), JSONC, NDJSON, TOML v1.0, YAML 1.2, CSV/TSV, XML & INI.

**Imports:**
- `import c "std/fmt/text_rt.h"`

- **`func jsonValidate(json: str) -> i64`** — `allow: []`
  > Returns `1` when `json` is syntactically valid RFC 8259 JSON, `0` otherwise.
- **`func jsonStripComments(jsonc: str) -> str`** — `allow: []`
  > Strips `//` and `/* */` comments plus trailing commas from JSONC/JSON5 into strict JSON.
- **`func jsonGetStr(json: str, path: str) -> str`** — `allow: []`
  > Extracts string or literal at nested dot/array `path` inside `json` (returns `""` for JSON `null`).
- **`func jsonIsNull(json: str, path: str) -> bool`** — `allow: []`
  > Returns `true` when the resolved JSON value at `path` is literal `null`.
- **`func jsonGetI64(json: str, path: str, defVal: i64) -> i64`** — `allow: []`
  > Extracts integer at nested JSON `path`, returning `defVal` when absent or non-numeric.
- **`func jsonGetF64(json: str, path: str, defVal: f64) -> f64`** — `allow: []`
  > Extracts float at nested JSON `path`, returning `defVal` when absent or non-numeric.
- **`func jsonGetBool(json: str, path: str, defVal: i64) -> i64`** — `allow: []`
  > Extracts boolean (`1` = true, `0` = false) at JSON `path`, or `defVal` if absent.
- **`func jsonMinify(json: str) -> str`** — `allow: []`
  > Compacts `json` by removing insignificant whitespace outside string literals.
- **`func ndjsonCount(ndjson: str) -> i64`** — `allow: []`
  > Counts non-empty newline-delimited JSON records in `ndjson`.
- **`func ndjsonAt(ndjson: str, idx: i64) -> str`** — `allow: []`
  > Returns the JSON record at zero-based line index `idx` inside `ndjson`.
- **`func tomlGetStr(toml: str, keyPath: str) -> str`** — `allow: []`
  > Reads a string value at `keyPath` (e.g., `"section.key"`) from TOML v1.0 text.
- **`func tomlGetI64(toml: str, keyPath: str, defVal: i64) -> i64`** — `allow: []`
  > Reads a 64-bit integer at `keyPath` from TOML v1.0 text, or returns `defVal`.
- **`func tomlGetBool(toml: str, keyPath: str, defVal: i64) -> i64`** — `allow: []`
  > Reads a boolean (`1`/`0`) at `keyPath` from TOML v1.0 text, or returns `defVal`.
- **`func tomlToJson(toml: str) -> str`** — `allow: []`
  > Converts a TOML v1.0 document cleanly to structured RFC 8259 JSON.
- **`func yamlGetStr(yaml: str, keyPath: str) -> str`** — `allow: []`
  > Reads a scalar string at indented YAML 1.2 `keyPath`.
- **`func yamlGetI64(yaml: str, keyPath: str, defVal: i64) -> i64`** — `allow: []`
  > Reads a 64-bit integer at YAML 1.2 `keyPath`, or returns `defVal`.
- **`func yamlGetBool(yaml: str, keyPath: str, defVal: i64) -> i64`** — `allow: []`
  > Reads a boolean (`1`/`0`) at YAML 1.2 `keyPath`, or returns `defVal`.
- **`func yamlToJson(yaml: str) -> str`** — `allow: []`
  > Converts an indented YAML 1.2 hierarchy into JSON.
- **`func csvRowCount(csv: str, hasHeader: i64) -> i64`** — `allow: []`
  > Returns total record count in CSV/TSV `csv` (excluding header row when `hasHeader != 0`).
- **`func csvColCount(csv: str, delim: str) -> i64`** — `allow: []`
  > Returns column count on the first row of `csv` separated by `delim`.
- **`func csvCell(csv: str, rowIdx: i64, colIdx: i64, delim: str) -> str`** — `allow: []`
  > Reads cell `(rowIdx, colIdx)` from RFC 4180 CSV/TSV text, handling quoted fields cleanly.
- **`func csvCellByCol(csv: str, dataRowIdx: i64, colName: str, delim: str) -> str`** — `allow: []`
  > Reads cell in data row `dataRowIdx` matching column header `colName`.
- **`func csvSumColF64(csv: str, colName: str, delim: str) -> f64`** — `allow: []`
  > Sums all numeric values in column `colName` across all CSV data rows.
- **`func xmlGetText(xml: str, tagPath: str) -> str`** — `allow: []`
  > Extracts inner text content of element `tagPath` from XML text.
- **`func xmlGetAttr(xml: str, tagName: str, attrName: str) -> str`** — `allow: []`
  > Extracts attribute `attrName` from element `tagName` in XML text.
- **`func iniGetStr(ini: str, section: str, key: str) -> str`** — `allow: []`
  > Reads string value for `key` under `[section]` in INI config text.
- **`func iniGetI64(ini: str, section: str, key: str, defVal: i64) -> i64`** — `allow: []`
  > Reads integer value for `key` under `[section]` in INI config text, returning `defVal` if absent.

## Module `std.fs.file` (`std/fs/file.mlk`)

`std.fs.file` — Bounded zero-heap file and directory operations (`allow: [fs]`).

**Imports:**
- `import c "std/fs/fs_rt.h"`
- `import hal.{fs}`

- **`func fileExists(path: str) -> bool`** — `allow: [fs]`
  > Returns `true` if `path` exists on the filesystem.
- **`func fileSize(path: str) -> i64`** — `allow: [fs]`
  > Returns the byte length of file at `path`, or `-1` on error.
- **`func readFileStr(path: str) -> str`** — `allow: [fs]`
  > Reads file contents at `path` into a bounded stack string.
- **`func writeFileStr(path: str, content: str) -> i64`** — `allow: [fs]`
  > Writes `content` to `path` (creating or truncating), returning bytes written or `-1`.
- **`func appendFileStr(path: str, content: str) -> i64`** — `allow: [fs]`
  > Appends `content` to `path`, returning bytes written or `-1`.
- **`func deleteFile(path: str) -> bool`** — `allow: [fs]`
  > Deletes the file at `path`, returning `true` on success.
- **`func fsMkdirAll(path: str) -> i64`** — `allow: [fs]`
  > Creates directory hierarchy `path` recursively (`mkdir -p`), returning `0` on success.
- **`func fsRename(srcPath: str, dstPath: str) -> i64`** — `allow: [fs]`
  > Renames or moves `srcPath` to `dstPath`, returning `0` on success.
- **`func fsListDir(path: str) -> str`** — `allow: [fs]`
  > Lists newline-separated directory entry names at `path`.
- **`func isDir(path: str) -> bool`** — `allow: [fs]`
  > Returns `true` if `path` exists and is a directory.
- **`func readFileChunk(path: str, offset: i64) -> str`** — `allow: [fs]`
  > Reads up to 64 KiB starting at byte `offset` from `path` (returns `""` at EOF).
- **`func writeFileHexBytes(path: str, hexBytes: str) -> i64`** — `allow: [fs]`
  > Decodes even-length hex `hexBytes` and writes raw binary bytes to `path`; returns byte count or `-1`.

## Module `std.id` (`std/id/id.mlk`)

`std.id` — Zero-heap Post-Quantum `MUID-256 PQ` and UUIDv7-compatible `MUID-128s` identifiers.

Uses monotonic nanosecond timestamps, Crockford Base32 encoding, CRC-16-CCITT typo checks,
phantom entity typing (`Muid<Record>`), and keyed cryptographic blinding (`muidMask`).

**Imports:**
- `import c "std/id/muid_rt.h"`
- `import hal.{clock}`

- **`func muidNew() -> str`** — `allow: [clock]`
  > Generates a new 256-bit monotonic `MUID-256 PQ` identifier string (`allow: [clock]`).
- **`func muidNewTyped(prefix: str) -> str`** — `allow: [clock]`
  > Generates a 256-bit monotonic `MUID-256 PQ` prefixed with `<prefix>_`.
- **`func muidNewUuidV7() -> str`** — `allow: [clock]`
  > Generates a compact 128-bit UUIDv7-compatible monotonic `MUID-128s` string.
- **`func muidFrom(ns: str, payload: str) -> str`** — `allow: []`
  > Computes a deterministic SHA-256 content-addressed `MUID-256 PQ` (`cid_...`) from `ns` and `payload`.
- **`func muidMask(id: str, secret key: str) -> str`** — `allow: []`
  > Blinds timestamp and internal node bits of `id` under `secret key` for public API export (`@declassifies`).
  >
  > **Security**
  > `@declassifies`: the returned masked ID is public and may leave the program; the key never does.
  > Anyone holding the key can unmask IDs with `muidUnmask`, so rotate it like any other secret.
- **`func muidUnmask(maskedId: str, secret key: str, prefix: str) -> str`** — `allow: []`
  > Unmasks a blinded MUID back into its canonical `<prefix>_...` form using `secret key`.
  >
  > **Security**
  > The unmasked ID reveals the timestamp and node bits that `muidMask` hid.
  > The result stays `secret` (this function is not `@declassifies`), so the compiler rejects
  > sending it to a console, file or network sink (`E0510`).
- **`func muidIsValid(id: str) -> bool`** — `allow: []`
  > Validates Crockford Base32 structure and CRC-16-CCITT checksum of `id`.
- **`func muidTimestampMs(id: str) -> i64`** — `allow: []`
  > Extracts the embedded creation timestamp in Unix epoch milliseconds from `id`.
- **`func muidSeedDeterministic(seed: i64) -> i64`** — `allow: []`
  > Seeds deterministic ID generation for reproducible offline tests.

## Module `std.math` (`std/math/math.mlk`)

`std.math` — Pure zero-heap scalar math, trigonometry, and bounding primitives.

Safe inside `memory: noHeap` and hard real-time (`every:`) control tasks with `allow: []`.

**Imports:**
- `import c "std/math/math_rt.h"`

- **`func abs(x: f64) -> f64`** — `allow: []`
  > Returns the floating-point absolute value `|x|`.
- **`func absI64(x: i64) -> i64`** — `allow: []`
  > Returns the signed 64-bit integer absolute value `|x|`.
- **`func min(a: f64, b: f64) -> f64`** — `allow: []`
  > Returns the smaller of floating-point values `a` and `b`.
- **`func max(a: f64, b: f64) -> f64`** — `allow: []`
  > Returns the larger of floating-point values `a` and `b`.
- **`func minI64(a: i64, b: i64) -> i64`** — `allow: []`
  > Returns the smaller of integers `a` and `b`.
- **`func maxI64(a: i64, b: i64) -> i64`** — `allow: []`
  > Returns the larger of integers `a` and `b`.
- **`func clamp(x: f64, lo: f64, hi: f64) -> f64`** — `allow: []`
  > Clamps `x` inclusively into `[lo, hi]`.
- **`func clampI64(x: i64, lo: i64, hi: i64) -> i64`** — `allow: []`
  > Clamps signed 64-bit integer `x` inclusively into `[lo, hi]`.
- **`func sqrt(x: f64) -> f64`** — `allow: []`
  > Returns the principal square root of `x`.
- **`func sin(x: f64) -> f64`** — `allow: []`
  > Returns the sine of angle `x` (in radians).
- **`func cos(x: f64) -> f64`** — `allow: []`
  > Returns the cosine of angle `x` (in radians).
- **`func atan2(y: f64, x: f64) -> f64`** — `allow: []`
  > Returns the four-quadrant inverse tangent `atan2(y, x)` in radians.
- **`func pow(base: f64, ex: f64) -> f64`** — `allow: []`
  > Computes `base` raised to the power `ex`.
- **`func exp(x: f64) -> f64`** — `allow: []`
  > Computes the natural exponential `e^x`.
- **`func log(x: f64) -> f64`** — `allow: []`
  > Computes the natural logarithm `ln(x)`.

## Module `std.net.agent` (`std/net/agent.mlk`)

`std.net.agent` — Zero-trust structured AI agent tool dispatch (`allow: [npu0]`).

**Imports:**
- `import c "std/net/http3_uring_rt.h"`
- `import hal.{npu0}`

- **`func dispatchAgentTool(toolName: str, argCount: i64) -> i64`** — `allow: [npu0]`
  > Dispatches an authorized agent tool call named `toolName` with `argCount` parameters.

## Module `std.net.auth` (`std/net/auth.mlk`)

`std.net.auth` — Constant-time RFC 7519 JWT (HS256) and asymmetric OIDC RS256/ES256 JWKS verification.

Signature verification against inline keys or JWKS JSON is pure (`allow: []`);
remote JWKS fetching requires `allow: [net]`.

**Imports:**
- `import c "std/net/http3_uring_rt.h"`
- `import c "std/net/jwks_rt.h"`
- `import hal.{net}`

- **`func verifyBearerToken(token: str, secret key: str) -> i64`** — `allow: []`
  > Verifies an HS256 bearer JWT `token` against `secret key` in constant time (`1` = valid, `0` = invalid).
  >
  > **Parameters**
  > - `token`: the compact JWT (`header.payload.signature`) from the request.
  > - `key`: the shared HS256 signing key.
  >
  > **Returns**
  > `1` when the signature is valid for `key`, otherwise `0` (including malformed tokens).
  >
  > **Security**
  > The signature comparison runs in constant time. Only the signature is checked: validate `exp`,
  > `iss` and `aud` claims yourself, or use `verifyJwtRsaJwk` for asymmetric tokens.
  > The result stays `secret` (this function is not `@declassifies`), so the compiler rejects
  > sending it to a console, file or network sink (`E0510`).
  >
  > **Example**
  > ```mulk
  > module demo.auth
  >
  > import std.net.auth
  >
  > test "rejects a token signed with another key"
  >     allow: []
  > {
  >     let tok = signJwtHs256("{\"alg\":\"HS256\"}", "{\"sub\":\"node-1\"}", "key-a")
  >     assertEq(verifyBearerToken(tok, "key-a"), 1)
  >     assertEq(verifyBearerToken(tok, "key-b"), 0)
  > }
  > ```
- **`func signJwtHs256(headerJson: str, payloadJson: str, secret key: str) -> str`** — `allow: []`
  > Signs an RFC 7519 HS256 JWT from JSON header and payload strings using `secret key`.
  >
  > **Returns**
  > The compact token `base64url(header).base64url(payload).base64url(signature)`.
  >
  > **Security**
  > The result stays `secret` (this function is not `@declassifies`), so the compiler rejects
  > sending it to a console, file or network sink (`E0510`).
  >
  > **Example**
  > ```mulk
  > module demo.sign
  >
  > import std.net.auth
  >
  > test "signed tokens verify"
  >     allow: []
  > {
  >     let tok = signJwtHs256("{\"alg\":\"HS256\"}", "{\"sub\":\"node-1\"}", "key-a")
  >     assertEq(verifyBearerToken(tok, "key-a"), 1)
  > }
  > ```
- **`func verifyJwtRsaJwk(token: str, nB64Url: str, eB64Url: str, expectedIss: str, expectedAud: str) -> i64`** — `allow: []`
  > Verifies an asymmetric RS256 JWT against Base64URL RSA `(nB64Url, eB64Url)` JWK and `iss`/`aud` claims.
- **`func verifyJwtEcP256Jwk(token: str, xB64Url: str, yB64Url: str, expectedIss: str, expectedAud: str) -> i64`** — `allow: []`
  > Verifies an asymmetric ES256 (P-256) JWT against `(xB64Url, yB64Url)` EC JWK coordinates and `iss`/`aud`.
- **`func verifyOidcWithJwksJson(token: str, jwksJson: str, expectedIss: str, expectedAud: str) -> i64`** — `allow: []`
  > Verifies an OIDC JWT against a pre-fetched JWKS JSON document matching `kid`, `iss`, and `aud`.
- **`func verifyOidcFromJwksUrl(token: str, jwksUrl: str, expectedIss: str, expectedAud: str) -> i64`** — `allow: [net]`
  > Fetches an OIDC provider JWKS document from `jwksUrl` (`allow: [net]`) and verifies `token`.

## Module `std.net.http` (`std/net/http.mlk`)

`std.net.http` — Cloud-agnostic HTTP/HTTPS client, chunked/SSE stream reader & local HTTP/3/TCP server helpers.

**TLS Policy (`P1-39`):** OpenSSL/LibreSSL enforces **TLS 1.3 minimum by default** and fails
closed on custom `MULK_TLS_CA` parse errors. TLS 1.2 is strictly opt-in via
`MULK_TLS_MIN_VERSION=1.2` or `MULK_TLS_ALLOW_TLS12=1`. On macOS hosts falling back to
`Security.framework` SecureTransport (which does not support TLS 1.3), connections fail closed
unless `MULK_TLS_ALLOW_TLS12=1` or `MULK_TLS_MIN_VERSION=1.2` is set.

**Imports:**
- `import c "std/net/http3_uring_rt.h"`
- `import c "std/net/http_client_rt.h"`
- `import hal.{net}`

- **`record Http3Route`** — `{ status: i64, method: str, path: str }`
  > Route descriptor for HTTP/3 route registration.
  - `status: i64` — HTTP response status code (e.g., `200`).
  - `method: str` — HTTP method (`GET`, `POST`, etc.).
  - `path: str` — Normalized route path (e.g., `"/v1/health"`).
- **`func submitHttp3Get(path: str, reqId: i64) -> i64`** — `allow: [net]`
  > Submits an HTTP/3 GET framing operation for `path` with stream request ID `reqId`.
- **`func httpListenLocal(port: i64) -> i64`** — `allow: [net]`
  > Binds a non-blocking TCP listener on loopback `127.0.0.1:<port>` (`0` selects an ephemeral port).
- **`func httpBoundPort(fd: i64) -> i64`** — `allow: [net]`
  > Returns the local TCP port bound to socket descriptor `fd`.
- **`func httpServeOnce(fd: i64, status: i64, body: str, timeoutMs: i64) -> i64`** — `allow: [net]`
  > Accepts and serves one HTTP/1.1 response `(status, body)` on listener `fd` within `timeoutMs`.
- **`func httpGetLocal(port: i64, path: str) -> str`** — `allow: [net]`
  > Performs a synchronous HTTP/1.1 GET request against `127.0.0.1:<port><path>`.
- **`func httpClose(fd: i64) -> i64`** — `allow: [net]`
  > Closes a bound HTTP TCP listener or socket descriptor `fd`.
- **`func httpRequest(method: str, url: str, extraHeaders: str, body: str) -> str`** — `allow: [net]`
  > Executes an HTTP/HTTPS TLS 1.3 request (`method`, `url`, CRLF `extraHeaders`, `body`), returning body.
  > Set `MULK_TLS_MIN_VERSION=1.2` to opt into TLS 1.2 or `MULK_TLS_CA` to pin a PEM CA bundle (fails closed on invalid/untrusted CAs).
- **`func httpGet(url: str) -> str`** — `allow: [net]`
  > Performs an HTTP/HTTPS TLS 1.3 `GET` request to `url`.
- **`func httpPost(url: str, contentType: str, body: str) -> str`** — `allow: [net]`
  > Performs an HTTP/HTTPS TLS 1.3 `POST` request with `contentType` and `body` to `url`.
- **`func httpLastStatus() -> i64`** — `allow: [net]`
  > Returns the HTTP response status code from the most recent client request (`-1` on error).
- **`func httpStreamOpen(method: str, url: str, extraHeaders: str, body: str) -> i64`** — `allow: [net]`
  > Opens a streaming HTTP/HTTPS request for chunked responses or Server-Sent Events (`SSE`).
- **`func httpStreamRead(streamId: i64, maxBytes: i64) -> str`** — `allow: [net]`
  > Reads up to `maxBytes` from open streaming HTTP handle `streamId`.
- **`func httpSseNextEvent(streamId: i64) -> str`** — `allow: [net]`
  > Reads the next parsed SSE `data:` event frame from streaming handle `streamId`.
- **`func httpStreamClose(streamId: i64) -> i64`** — `allow: [net]`
  > Closes open streaming HTTP handle `streamId`.

## Module `std.net.otel` (`std/net/otel.mlk`)

`std.net.otel` — Vendor-neutral OpenTelemetry OTLP/HTTP JSON trace span and metrics exporter.

**Imports:**
- `import c "std/net/otel_rt.h"`
- `import hal.{net}`

- **`func otelExportSpan(endpoint: str, service: str, spanName: str, traceId: str, durationNs: i64, rtOverruns: i64) -> i64`** — `allow: [net]`
  > Exports a single OpenTelemetry trace span (`traceId`, `durationNs`, `rtOverruns`) to OTLP `endpoint`.
- **`func otelExportMetrics(endpoint: str, service: str, rtOverruns: i64, p99Us: i64, dbPoolActive: i64) -> i64`** — `allow: [net]`
  > Exports real-time task overrun, tail-latency P99, and DB pool metrics to OTLP `endpoint`.

## Module `std.net.quic` (`std/net/quic.mlk`)

`std.net.quic` — Zero-heap encrypted QUIC frame headers and non-blocking POSIX UDP transport (`allow: [net]`).

**Imports:**
- `import c "std/net/quic_rt.h"`
- `import hal.{net}`

- **`record QuicFrameHeader`** — `{ streamId: u64, payloadLen: u32, encrypted: bool }`
  > Minimal QUIC stream frame header descriptor.
  - `streamId: u64` — Bidirectional/unidirectional QUIC stream ID.
  - `payloadLen: u32` — Payload byte count.
  - `encrypted: bool` — Whether AEAD payload encryption is active.
- **`func sendEncryptedTelemetry(sealedFrame: u64)`** — `allow: [net]`
  > Sends an encrypted scalar telemetry `sealedFrame` over the `net` capability sink.
- **`func udpBindLocal(port: i64) -> i64`** — `allow: [net]`
  > Binds a non-blocking UDP socket on `127.0.0.1:<port>` (`0` selects an ephemeral port).
- **`func udpBoundPort(fd: i64) -> i64`** — `allow: [net]`
  > Returns the local UDP port bound to socket descriptor `fd`.
- **`func udpSendLocal(fd: i64, port: i64, msg: str) -> i64`** — `allow: [net]`
  > Sends UDP datagram `msg` to `127.0.0.1:<port>` via bound socket `fd`.
- **`func udpRecvLocal(fd: i64, timeoutMs: i64) -> str`** — `allow: [net]`
  > Receives a UDP datagram from `fd`, waiting up to `timeoutMs` milliseconds.
- **`func udpClose(fd: i64) -> i64`** — `allow: [net]`
  > Closes UDP socket descriptor `fd`, returning `0`.

## Module `std.net.reactor` (`std/net/reactor.mlk`)

`std.net.reactor` — OS-adaptive non-blocking event loop (`kqueue` on macOS, `io_uring` / `epoll` on Linux).

**Imports:**
- `import c "std/net/reactor_rt.h"`
- `import hal.{net}`

- **`func reactorOpen() -> i64`** — `allow: [net]`
  > Opens an OS kernel event reactor instance, returning its handle.
- **`func reactorPollTimerMs(handle: i64, timeoutMs: i64) -> i64`** — `allow: [net]`
  > Polls timer and readiness events on `handle` for up to `timeoutMs` milliseconds.
- **`func reactorBackendName(handle: i64) -> str`** — `allow: [net]`
  > Returns the active OS event-loop backend string (`kqueue`, `io_uring`, or `epoll`).
- **`func reactorClose(handle: i64) -> i64`** — `allow: [net]`
  > Closes OS kernel reactor `handle`.

## Module `std.net.socket` (`std/net/socket.mlk`)

`std.net.socket` — General-purpose TCP and TLS 1.3 SNI client sockets (`allow: [net]`).

Enforces TLS 1.3 minimum on OpenSSL/LibreSSL unless `MULK_TLS_MIN_VERSION=1.2` or
`MULK_TLS_ALLOW_TLS12=1` is explicitly set; custom `MULK_TLS_CA` paths fail closed if invalid.
macOS `Security.framework` SecureTransport lacks TLS 1.3 and only works with `MULK_TLS_ALLOW_TLS12=1` / `MULK_TLS_MIN_VERSION=1.2`.

**Imports:**
- `import c "std/net/socket_rt.h"`
- `import hal.{net}`

- **`func tcpConnect(host: str, port: i64) -> i64`** — `allow: [net]`
  > Establishes a plaintext TCP connection to `(host, port)`, returning a socket handle (`< 0` on error).
- **`func tlsConnect(host: str, port: i64, verifyPeer: bool) -> i64`** — `allow: [net]`
  > Establishes a TLS 1.3 connection to `(host, port)` with SNI; `verifyPeer` enables CA certificate validation.
- **`func sockSend(conn: i64, data: str) -> i64`** — `allow: [net]`
  > Sends string bytes `data` over open socket `conn`, returning bytes sent or `-1`.
- **`func sockRecv(conn: i64, maxBytes: i64) -> str`** — `allow: [net]`
  > Receives up to `maxBytes` from socket `conn` as a string.
- **`func sockClose(conn: i64) -> i64`** — `allow: [net]`
  > Closes TCP/TLS socket handle `conn`.

## Module `std.net.websearch` (`std/net/websearch.mlk`)

`std.net.websearch` — Zero-heap HTTP/HTTPS fetcher, RFC 9309 `robots.txt` evaluator, HTML extractor & Okapi BM25 search engine.

**Imports:**
- `import c "std/net/websearch_rt.h"`
- `import hal.{net}`

- **`func webFetch(url: str) -> str`** — `allow: [net]`
  > Fetches a web document from `url` over POSIX HTTP or `libcurl` HTTPS (`allow: [net]`).
- **`func webFetchWithProto(url: str, proto: str) -> str`** — `allow: [net]`
  > Fetches `url` negotiating a specific HTTP protocol (`"1.0"`, `"1.1"`, `"1.2"`, `"1.3"`, `"h2c"`, `"h2"`, `"h3"`).
- **`func webFetchStatus() -> i64`** — `allow: [net]`
  > Returns the HTTP status code recorded by the most recent `webFetch*` call.
- **`func webBuildLocalUrl(port: i64, path: str) -> str`** — `allow: []`
  > Constructs a local `http://127.0.0.1:<port><path>` URL cleanly.
- **`func webServeHtmlOnce(listenFd: i64, htmlBody: str, timeoutMs: i64) -> i64`** — `allow: [net]`
  > Accepts one connection on `listenFd` and responds with HTML `htmlBody`.
- **`func webUrlEncode(raw: str) -> str`** — `allow: []`
  > Applies RFC 3986 percent-encoding to raw query/path text `raw`.
- **`func webExtractTitle(html: str) -> str`** — `allow: []`
  > Extracts `<title>` text from raw HTML bytes without heap allocation.
- **`func webHtmlToText(html: str) -> str`** — `allow: []`
  > Strips HTML tags, scripts, and styles and decodes entities into clean body text.
- **`func webExtractLinks(html: str) -> str`** — `allow: []`
  > Extracts newline-separated `<a href="...">` targets from HTML.
- **`func searchIndexOpen(name: str) -> i64`** — `allow: []`
  > Opens a zero-heap in-memory Okapi BM25 inverted search index named `name`.
- **`func searchIndexAdd(idx: i64, docId: str, url: str, title: str, cleanText: str) -> i64`** — `allow: []`
  > Indexes a crawled document `(docId, url, title, cleanText)` into BM25 index `idx`.
- **`func searchQueryBM25(idx: i64, query: str, topK: i64) -> str`** — `allow: []`
  > Executes an Okapi BM25 query returning top-K formatted hits.
- **`func searchBestUrl(idx: i64, query: str) -> str`** — `allow: []`
  > Returns the top-scoring document URL for `query` inside index `idx`.
- **`func searchBestTitle(idx: i64, query: str) -> str`** — `allow: []`
  > Returns the top-scoring document title for `query` inside index `idx`.
- **`func searchIndexCount(idx: i64) -> i64`** — `allow: []`
  > Returns total document count indexed inside `idx`.
- **`func searchIndexClose(idx: i64) -> i64`** — `allow: []`
  > Closes Okapi BM25 search index handle `idx`.
- **`func webRobotsAllowed(robotsTxt: str, userAgent: str, path: str) -> i64`** — `allow: []`
  > Evaluates RFC 9309 `robots.txt` Allow/Disallow rules (`1` = allowed, `0` = disallowed).
- **`func webResolveUrl(baseUrl: str, href: str) -> str`** — `allow: []`
  > Resolves relative or root-relative `href` against canonical `baseUrl`.
- **`func webSearchSnippet(cleanText: str, query: str, maxLen: i64) -> str`** — `allow: []`
  > Extracts a query-centered context snippet up to `maxLen` bytes around matching terms.
- **`func webOriginReset() -> i64`** — `allow: []`
  > Resets the local test-origin route registry.
- **`func webOriginRoute(path: str, contentType: str, body: str) -> i64`** — `allow: []`
  > Registers a response `(contentType, body)` at `path` on the local loopback origin server.
- **`func webOriginServeN(listenFd: i64, maxReqs: i64, timeoutMs: i64) -> i64`** — `allow: [net]`
  > Serves up to `maxReqs` requests on `listenFd` across HTTP/1.0..1.3, `Upgrade: h2c`, and binary `h2`.
- **`func searchQueryJson(idx: i64, query: str, topK: i64) -> str`** — `allow: []`
  > Runs an Okapi BM25 query and formats results + snippets as structured JSON.
- **`func webFetchGatewayJson(url: str, proto: str) -> str`** — `allow: [net]`
  > Fetches `url` over `proto` and emits a JSON summary containing HTTP status, extracted title, and snippet.

## Module `std.os.os` (`std/os/os.mlk`)

`std.os.os` — CLI arguments, working directory, hostname, PID, OS/arch metadata, and process control.

Environment and filesystem inspection require explicit `allow: [env]` / `allow: [fs]`.

**Imports:**
- `import c "std/os/os_rt.h"`
- `import hal.{console, env, fs}`

- **`func osArgsCount() -> i64`** — `allow: [env]`
  > Returns total command-line argument count (`argc`).
- **`func osArg(index: i64) -> str`** — `allow: [env]`
  > Returns CLI argument at zero-based `index`, or `""` when out of bounds.
- **`func osCwd() -> str`** — `allow: [fs]`
  > Returns the current working directory path (`allow: [fs]`).
- **`func osHostname() -> str`** — `allow: [env]`
  > Returns the machine network hostname (`allow: [env]`).
- **`func osPid() -> i64`** — `allow: [env]`
  > Returns the current OS process identifier (`PID`).
- **`func osPlatform() -> str`** — `allow: []`
  > Returns normalized host OS string (`macos`, `linux`, `windows`).
- **`func osArch() -> str`** — `allow: []`
  > Returns normalized host CPU architecture (`arm64`, `x86_64`, etc.).
- **`func osSetEnv(key: str, value: str) -> i64`** — `allow: [env]`
  > Sets process environment variable `key = value` (`0` on success, `allow: [env]`).
- **`func osExecStatus(command: str) -> i64`** — `allow: [env, fs]`
  > Executes shell `command` synchronously and returns exit code (`allow: [env, fs]`).
- **`func osExecReplace(exePath: str) -> i64`** — `allow: [env, fs]`
  > Replaces the current process with `exePath` on Unix (`exec`) or runs synchronously on Windows (`allow: [env, fs]`).
- **`func osExit(code: i64) -> i64`** — `allow: [env]`
  > Terminates the process immediately with exit status `code`.
- **`func readLineStdin() -> str`** — `allow: [console]`
  > Reads a single line from standard input (`stdin`), stripping trailing `\r\n` or returning `""` on EOF.

## Module `std.robot` (`std/robot/bus.mlk`)

`std.robot` — Zero-heap actuator command records, fault states, and bounded CAN torque dispatch.

**Imports:**
- `import hal.{canBus}`

- **`record JointCommand`** — `{ jointId: u8, torqueNm: f64, timestampUs: u64 }`
  > Single joint torque command sent over the robot fieldbus.
  - `jointId: u8` — Hardware actuator ID on the bus (`0..255`).
  - `torqueNm: f64` — Target joint torque in Newton-meters.
  - `timestampUs: u64` — Monotonic microsecond dispatch timestamp.
- **`enum SupervisorState`** — `{ Nominal | SafeHold | Fault }`
  > Actuator supervisor operational health state.
  - `Nominal` — Normal closed-loop control active.
  - `SafeHold` — Safe zero-velocity damping pose active.
  - `Fault` — Latching fault condition with diagnostic code.
- **`func dispatchTorque(torque: f64)`** — `allow: [canBus]`
  > Clamps scalar `torque` to safe range `[-40.0, 40.0]` and transmits it on `canBus`.

## Module `std.robot.fieldbus` (`std/robot/fieldbus.mlk`)

`std.robot.fieldbus` — Zero-heap SocketCAN-FD (64B BRS) & EtherCAT PDO cyclic fieldbus drivers.

Host machines without live CAN interfaces automatically fall back to deterministic loopback
simulation (`stderr` notice printed cleanly).

**Imports:**
- `import c "std/robot/canfd_ecat_rt.h"`
- `import hal.{canBus}`

- **`record CanFdFrame`** — `{ canId: i64, len: i64, torqueMnm: i64 }`
  > 64-byte CAN-FD BRS frame descriptor with compile-time DLC bounds (`0..64`).
  - `canId: i64` — Arbitration CAN identifier.
  - `len: i64` — Validated payload byte length (`0..64`).
  - `torqueMnm: i64` — Commanded torque in milli-Newton-meters (`mNm`).
- **`record EcatPdo`** — `{ slaveIdx: i64, cmdMnm: i64 }`
  > EtherCAT Process Data Object (PDO) exchange command for slave index `0..65535`.
  - `slaveIdx: i64` — Zero-based EtherCAT slave station index.
  - `cmdMnm: i64` — Commanded torque in milli-Newton-meters (`mNm`).
- **`func sendCanFdTorque(canId: i64, torqueMnm: i64) -> i64`** — `allow: [canBus]`
  > Opens `can0`, transmits one `torqueMnm` CAN-FD frame to `canId`, and closes the bus.
- **`func openCanFd(iface: str) -> i64`** — `allow: [canBus]`
  > Opens a SocketCAN-FD interface handle (e.g., `"can0"` or `"vcan0"`).
- **`func sendCanFdOn(bus: i64, canId: i64, torqueMnm: i64) -> i64`** — `allow: [canBus]`
  > Transmits a torque command (`mNm`) over an already opened SocketCAN-FD `bus` handle.
- **`func closeCanFd(bus: i64) -> i64`** — `allow: [canBus]`
  > Closes an opened SocketCAN-FD `bus` handle cleanly.
- **`func exchangeEcatPdo(slaveIdx: i64, cmdMnm: i64) -> i64`** — `allow: [canBus]`
  > Performs synchronous cyclic EtherCAT PDO exchange for `slaveIdx`, returning feedback status.
- **`func rxCanFdTorque(bus: i64, canId: i64, timeoutMs: i64) -> i64`** — `allow: [canBus]`
  > Receives a torque telemetry frame (mNm) from an opened SocketCAN-FD `bus` handle.
  >
  > **Parameters**
  > - `bus`: Opened CAN-FD handle from `openCanFd`.
  > - `canId`: Expected arbitration ID (or `-1` to accept any).
  > - `timeoutMs`: Poll timeout in milliseconds (`0` for non-blocking).
  >
  > **Returns**
  > Decoded torque (`mNm`), `-11` (`-EAGAIN`) on timeout/mismatch, or `-19` (`-ENODEV`) in strict mode.
- **`func sendCanOpenTorque(bus: i64, nodeId: i64, controlWord: i64, torqueMnm: i64) -> i64`** — `allow: [canBus]`
  > Sends a CiA 402 CANopen RPDO1 frame (`0x200 + nodeId`) with `controlWord` and torque (`mNm`).
  >
  > **Parameters**
  > - `bus`: Opened CAN-FD handle from `openCanFd`.
  > - `nodeId`: CANopen node identifier (`1..127`).
  > - `controlWord`: CiA 402 16-bit controlword (e.g., `15` for Enable Operation).
  > - `torqueMnm`: Target torque in milli-Newton-meters.
  >
  > **Returns**
  > Transmitted CANopen COB-ID (`0x200 + nodeId`), `-22` on invalid `nodeId`, or `-19` in strict mode.
- **`func scaleDbcSignal(raw: i64, factorNum: i64, factorDen: i64, offset: i64) -> i64`** — `allow: []`
  > Applies integer DBC linear signal scaling: `(raw * factorNum) / factorDen + offset`.
- **`func exchangeEcatPdoOn(iface: str, slaveIdx: i64, cmdMnm: i64) -> i64`** — `allow: [canBus]`
  > Performs IEEE 802.3 raw EtherCAT (`0x88A4`) PDO exchange bound to `iface` (returns `-19` in strict mode without NIC).

## Module `std.robot.realtime` (`std/robot/realtime.mlk`)

`std.robot.realtime` — Deterministic memory locking (`mlockall`), `SCHED_FIFO` priority, and CPU affinity.

Designed for hard real-time control loops running on Linux `PREEMPT_RT`, macOS, and Windows.

**Imports:**
- `import c "std/robot/realtime_rt.h"`

- **`func lockMemory() -> i64`** — `allow: []`
  > Locks process memory pages into RAM and prefaults the active stack to prevent page faults.
  >
  > **Returns**
  > - **Linux**: `0` when `mlockall(MCL_CURRENT | MCL_FUTURE)` succeeds, or `-errno` (`-1` / `-EPERM` if unprivileged, `-12` / `-ENOMEM` if `RLIMIT_MEMLOCK` is exceeded).
  > - **Windows**: `0` when `SetProcessWorkingSetSize` and `VirtualLock` both pin the real-time page region, or `-ENOTSUP` (`-95`/`-10045`) on quota rejection.
  > - **macOS**: Always returns `-ENOTSUP` (`-45`); XNU does not support `mlockall`.
  >
  > **Security**
  > Does not allocate heap memory and touches only a bounded stack guard.
  >
  > **Example**
  > ```mlk
  > module rt_lock_ex
  > import std.robot.realtime.{lockMemory, unlockMemory}
  >
  > task main
  >     allow: []
  > {
  >     let rc = lockMemory()
  >     let _ = unlockMemory()
  >     assert(rc <= 0)
  > }
  > ```
- **`func unlockMemory() -> i64`** — `allow: []`
  > Releases process memory page locks acquired by `lockMemory`.
  >
  > **Returns**
  > - **Linux**: `0` when `munlockall()` succeeds, or `-errno`.
  > - **Windows**: `0` when `VirtualUnlock` succeeds, or `-ENOTSUP`.
  > - **macOS**: Always returns `-ENOTSUP` (`-45`).
- **`func setFifoPriority(prio: i64) -> i64`** — `allow: []`
  > Elevates the calling thread to hard real-time scheduling.
  >
  > **Parameters**
  > - `prio`: Requested real-time priority (`1..99`, mapped to platform scheduling tiers).
  >
  > **Returns**
  > - **Linux**: `0` when `SCHED_FIFO` is active (`pthread_setschedparam`), `-22` (`-EINVAL`) if out of range, or `-1` (`-EPERM`) without `CAP_SYS_NICE`.
  > - **macOS**: `0` only when `THREAD_TIME_CONSTRAINT_POLICY` is granted by XNU, `-22` if out of range, or `-ENOTSUP` (`-45`) on rejection.
  > - **Windows**: `0` when `THREAD_PRIORITY_TIME_CRITICAL` succeeds (note: Windows does not implement POSIX `SCHED_FIFO`), `-22` if out of range, or `-ENOTSUP`.
- **`func pinCpu(cpu: i64) -> i64`** — `allow: []`
  > Pins the calling real-time thread to a specific CPU core or affinity domain (`0..63`).
  >
  > **Parameters**
  > - `cpu`: Zero-based CPU index (`0..63`).
  >
  > **Returns**
  > - **Linux**: `0` when `pthread_setaffinity_np` binds the core, `-22` (`-EINVAL`) on invalid index, or `-errno`.
  > - **macOS**: `0` only on Intel Macs when `THREAD_AFFINITY_POLICY` succeeds; always returns `-ENOTSUP` (`-45`) on Apple Silicon where XNU forbids core pinning.
  > - **Windows**: `0` when `SetThreadAffinityMask` succeeds, `-22` on invalid index, or `-ENOTSUP`.

## Module `std.robot.supervisor` (`std/robot/supervisor.mlk`)

`std.robot.supervisor` — Fault-isolation policy helpers and POSIX child worker supervision.

**Imports:**
- `import c "std/robot/supervisor_rt.h"`

- **`enum RestartPolicy`** — `{ HoldSafePose | RestartChild | EscalateFault }`
  > Escalation action chosen by a real-time supervisor after missed heartbeats.
  - `HoldSafePose` — Keep current safe pose without restarting child process.
  - `RestartChild` — Restart child worker up to configured restart limit.
  - `EscalateFault` — Escalate immediately to fault handler.
- **`record ChildHealth`** — `{ missedDeadlines: u32, maxMissed: u32, lastHeartbeatUs: u64 }`
  > Child task heartbeat & deadline miss counters.
  - `missedDeadlines: u32` — Consecutive missed deadlines observed.
  - `maxMissed: u32` — Maximum tolerated deadline misses before fault escalation.
  - `lastHeartbeatUs: u64` — Timestamp of last healthy heartbeat in microseconds.
- **`func decideSupervisorAction(missed: u32, maxAllowed: u32) -> u8`** — `allow: []`
  > Computes supervisor action code (`0` nominal, `1` restart, `2` escalate) from deadline misses.
- **`func safeTorqueFallback(currentVel: f64, dampingGain: f64) -> f64`** — `allow: []`
  > Computes bounded active damping torque `-currentVel * dampingGain` clamped to `[-15.0, 15.0]`.
- **`func superviseIsolatedWorker(failFirstN: i64, maxRestarts: i64) -> i64`** — `allow: []`
  > Spawns an isolated POSIX child worker that recovers across `failFirstN` faults within `maxRestarts`.

## Module `std.sync` (`std/sync/ring.mlk`)

`std.sync` — Lock-free C11 `_Atomic` Single-Producer / Single-Consumer (SPSC) ring buffer.

Designed for wait-free, zero-allocation telemetry handoff between real-time control
tasks and background threads.

**Imports:**
- `import c "std/sync/ring_rt.h"`

- **`record SpscHeader`** — `{ head: u64, tail: u64, capacity: u64 }`
  > Ring buffer index header (`head`, `tail`, `capacity`).
  - `head: u64` — Producer write cursor.
  - `tail: u64` — Consumer read cursor.
  - `capacity: u64` — Fixed power-of-two/bounded slot count.
- **`func ringNextIndex(index: u64, capacity: u64) -> u64`** — `allow: []`
  > Computes the wrapped next slot index modulo `capacity`.
- **`func ringOpen() -> i64`** — `allow: []`
  > Allocates/opens an SPSC ring buffer handle (`> 0` on success).
- **`func ringPush(handle: i64, val: i64) -> bool`** — `allow: []`
  > Pushes scalar `val` without blocking; returns `false` if the ring is full.
- **`func ringPop(handle: i64, fallback: i64) -> i64`** — `allow: []`
  > Pops the oldest scalar from `handle`, returning `fallback` immediately if empty.
- **`func ringLen(handle: i64) -> i64`** — `allow: []`
  > Returns the current queued item count in `handle`.
- **`func ringClose(handle: i64) -> i64`** — `allow: []`
  > Releases SPSC ring buffer `handle`, returning `0`.

## Module `std.tensor` (`std/tensor/tensor.mlk`)

`std.tensor` — Compile-time shape-checked `Tensor` math, BF16/INT8/INT4 quantization & accelerator dispatch.

Shape mismatches in `matmul` are caught statically at compile time (`[E0312]`).

**Imports:**
- `import c "std/tensor/tensor_rt.h"`

- **`func mlpForward(read weights: Tensor<[4, 16], f16>, read input: Tensor<[16, 1], f16>, read bias: Tensor<[4, 1], f16>) -> Tensor<[4, 1], f16>`** — `allow: []`
  > Executes a fixed-shape `[4, 16] x [16, 1] + [4, 1]` MLP affine layer in `f16` precision (`[E0312]` checked).
- **`func quantizeBf16Bits(val: f64) -> u64`** — `allow: []`
  > Truncates IEEE-754 float `val` to packed 16-bit BrainFloat (`bfloat16`) bits.
- **`func dequantizeBf16(bits: u64) -> f64`** — `allow: []`
  > Converts packed 16-bit `bfloat16` bits back to IEEE-754 `f64`.
- **`func dotInt8Quad(a0: i64, a1: i64, a2: i64, a3: i64, b0: i64, b1: i64, b2: i64, b3: i64) -> i64`** — `allow: []`
  > Computes a 4-lane quantized INT8 dot product `sum(a_i * b_i)`.
- **`func dotInt4Packed(aPacked: u64, bPacked: u64) -> i64`** — `allow: []`
  > Computes a packed INT4 nibble dot product across `aPacked` and `bPacked`.
- **`func launchAcceleratorMatmul(deviceId: i64, m: i64, k: i64, n: i64) -> i64`** — `allow: []`
  > Dispatches `[m, k] x [k, n]` matrix multiplication to accelerator `deviceId` (or host SIMD fallback).
- **`func simdBackend() -> str`** — `allow: []`
  > Returns active host SIMD instruction set name (`neon`, `avx2`, `scalar`, etc.).
- **`func gpuBackend() -> str`** — `allow: []`
  > Returns active GPU/accelerator backend name detected at runtime.
- **`func onnxRuntimeAvailable() -> i64`** — `allow: []`
  > Returns `1` if ONNX Runtime shared library is available on host, `0` otherwise.

## Module `std.time.clock` (`std/time/clock.mlk`)

`std.time.clock` — Monotonic nanosecond clock, epoch timestamps, and sleep helpers.

Requires explicit `allow: [clock]` so ambient wall-clock reads stay visible.

**Imports:**
- `import c "std/time/clock_rt.h"`
- `import hal.{clock}`

- **`func monotonicNs() -> i64`** — `allow: [clock]`
  > Reads the OS monotonic clock in nanoseconds (`CLOCK_MONOTONIC` / `QueryPerformanceCounter`).
- **`func unixMs() -> i64`** — `allow: [clock]`
  > Reads the current Unix UTC timestamp in milliseconds since 1970-01-01T00:00:00Z.
- **`func sleepMs(ms: i64) -> i64`** — `allow: [clock]`
  > Suspends execution for approximately `ms` milliseconds, returning `0` on success.

## Module `std.units` (`std/units/units.mlk`)

`std.units` — SI physical unit wrappers and bounded PD actuator helpers.

The compiler also provides built-in dimensional (`Meters`, `Radians`, `NewtonMeters`,
`NmPerRad`, `Seconds`, `Microseconds`, etc.) and affine (`TempC`, `TempF`, `DeltaC`) types (`[E0310]`–`[E0311]`).

- **`record Radians`** — `{ value: f64 }`
  > Angular displacement wrapper in radians.
  - `value: f64` — Raw floating-point value in radians.
- **`record NewtonMeters`** — `{ value: f64 }`
  > Mechanical torque wrapper in Newton-meters (`kg*m^2/s^2`).
  - `value: f64` — Raw floating-point value in Newton-meters.
- **`record NmPerRad`** — `{ value: f64 }`
  > Rotational proportional gain wrapper in `Nm/rad`.
  - `value: f64` — Stiffness constant in Newton-meters per radian.
- **`record Microseconds`** — `{ value: u64 }`
  > Unsigned time duration wrapper in microseconds (`10^-6 s`).
  - `value: u64` — Raw integer microsecond count.
- **`func pdControlTorque(target: f64, measured: f64, kp: f64, maxTorque: f64) -> f64`** — `allow: []`
  > Computes bounded proportional torque `(target - measured) * kp` clamped to `[-maxTorque, maxTorque]`.

## Module `mulk.web` (`std/web/web.mlk`)

`mulk.web` — Zero-GC 7-layer HTTP/1.0..HTTP/3, WebSocket (RFC 6455), SSE, ALPN, Reactor, Durable Actor & MOQT runtime.

**Imports:**
- `import c "std/web/web_rt.h"`
- `import c "std/web/ws_sse_rt.h"`
- `import c "std/web/http_multi_rt.h"`
- `import hal.{net}`

- **`func webArenaReset() -> i64`** — `allow: []`
  > Resets the per-request zero-GC scratch arena, returning `0`.
- **`func webArenaAlloc(bytes: i64) -> i64`** — `allow: []`
  > Allocates `bytes` from the current per-request scratch arena (`0` on success/offset).
- **`func webArenaRemaining() -> i64`** — `allow: []`
  > Returns remaining free bytes in the per-request scratch arena.
- **`func webCorsAllowOrigin(origin: str) -> i64`** — `allow: []`
  > Registers an explicit CORS allowed origin (`origin`).
- **`func webCorsCheckOrigin(origin: str) -> i64`** — `allow: []`
  > Checks whether request `origin` matches the registered CORS policy (`1` allowed, `0` rejected).
- **`func webRegisterRoute(method: str, pattern: str, status: i64, body: str) -> i64`** — `allow: [net]`
  > Registers an in-process HTTP route `(method, pattern, status, body)` (`allow: [net]`).
- **`func webValidateHttp1(rawReq: str) -> i64`** — `allow: []`
  > Validates a raw HTTP/1.1 request against smuggling, bare CR, and malformed length rules (`>= 0` valid).
- **`func webCheckHttp2Headers(headerCount: i64, decompressedBytes: i64) -> i64`** — `allow: []`
  > Enforces HTTP/2 HPACK header count and decompressed byte bounds (`1` ok, `< 0` rejected).
- **`func webTestRequest(rawHttp1: str) -> str`** — `allow: [net]`
  > Dispatches an in-process raw HTTP/1.1 request string through `mulk.web` security headers and routing.
- **`func webScittReceipt(endpointName: str, payload: str) -> str`** — `allow: []`
  > Emits a SHA-256 SCITT transparency receipt for `endpointName` and `payload`.
- **`func webVerifyAgentRfc9421(method: str, path: str, sigHex: str, secret key: str) -> i64`** — `allow: []`
  > Verifies an RFC 9421 agent HTTP message signature over `(method, path)` using `secret key`.
  >
  > **Security**
  > The result stays `secret` (this function is not `@declassifies`), so the compiler rejects
  > sending it to a console, file or network sink (`E0510`).
- **`func webMoqPublish(trackName: str, seq: i64, payload: str) -> str`** — `allow: [net]`
  > Publishes a Media over QUIC Transport (`MOQT`) object frame for `(trackName, seq, payload)`.
- **`func webDurableStep(stepName: str, val: str) -> i64`** — `allow: []`
  > Records an idempotent durable execution WAL step `(stepName, val)`.
- **`func webActorSend(actorKey: str, delta: i64, tag: str) -> i64`** — `allow: []`
  > Delivers serialized state update `(delta, tag)` to virtual actor `actorKey`.
- **`func webWsAcceptKey(clientKey: str) -> str`** — `allow: []`
  > Computes RFC 6455 `Sec-WebSocket-Accept` from `clientKey` using SHA-1 + Base64.
- **`func webWsHandshake(rawHttpReq: str) -> str`** — `allow: []`
  > Validates an HTTP WebSocket Upgrade request and generates the `101 Switching Protocols` response.
- **`func webWsVerifyHandshake(clientKey: str, rawResp: str) -> i64`** — `allow: []`
  > Verifies a server `101` WebSocket handshake response against the client nonce `clientKey`.
- **`func webWsEncodeFrameHex(opcode: i64, fin: i64, maskKey: i64, payload: str) -> str`** — `allow: []`
  > Encodes an RFC 6455 WebSocket binary frame (`opcode`, `fin`, `maskKey`, `payload`) as hex.
- **`func webWsBuildCloseHex(code: i64, reason: str, maskKey: i64) -> str`** — `allow: []`
  > Encodes an RFC 6455 WebSocket Close (`0x8`) frame with status `code` and `reason` as hex.
- **`func webWsDecodeFrameHex(frameHex: str) -> str`** — `allow: []`
  > Decodes and unmasks a hex-encoded RFC 6455 WebSocket frame into `ok|opcode|fin|masked|payload`.
- **`func webWsChannelOpen(routePath: str) -> i64`** — `allow: []`
  > Opens an in-memory WebSocket loopback channel bound to `routePath`.
- **`func webWsSendText(channel: i64, text: str) -> i64`** — `allow: []`
  > Sends an RFC 6455 text frame on WebSocket `channel`.
- **`func webWsRecvText(channel: i64) -> str`** — `allow: []`
  > Receives and unmasks the next text frame on `channel` (auto-replying Pong to Pings).
- **`func webWsPing(channel: i64, nonce: str) -> i64`** — `allow: []`
  > Sends an RFC 6455 Ping (`0x9`) control frame with `nonce` on `channel`.
- **`func webWsPongCount(channel: i64) -> i64`** — `allow: []`
  > Returns total Pong responses observed on WebSocket `channel`.
- **`func webWsClose(channel: i64, code: i64) -> i64`** — `allow: []`
  > Sends a Close (`0x8`) frame with `code` and closes WebSocket `channel`.
- **`func webWsListenLocal(port: i64) -> i64`** — `allow: [net]`
  > Binds a non-blocking TCP WebSocket listener on `127.0.0.1:<port>` (`0` selects an ephemeral port).
- **`func webWsBoundPort(listenFd: i64) -> i64`** — `allow: [net]`
  > Returns the local TCP port bound to WebSocket listener `listenFd`.
- **`func webWsAcceptClient(listenFd: i64, timeoutMs: i64) -> i64`** — `allow: [net]`
  > Accepts a TCP WebSocket client on `listenFd`, verifies Upgrade handshake, and returns channel handle.
- **`func webWsConnectLocal(port: i64, path: str, clientKey: str) -> i64`** — `allow: [net]`
  > Connects to local WebSocket server `127.0.0.1:<port><path>`, verifies `101`, and returns channel handle.
- **`func webWsCloseListener(listenFd: i64) -> i64`** — `allow: [net]`
  > Closes TCP WebSocket listener `listenFd`, returning `0`.
- **`func webSseHeaders(corsOrigin: str) -> str`** — `allow: []`
  > Formats `200 OK` HTTP headers for `text/event-stream` Server-Sent Events (`SSE`) with `corsOrigin`.
- **`func webSseFormatEvent(id: i64, eventName: str, data: str, retryMs: i64) -> str`** — `allow: []`
  > Formats a complete SSE event block (`id:`, `event:`, `retry:`, multiline `data:`).
- **`func webSseStreamOpen(topic: str) -> i64`** — `allow: []`
  > Opens a ring-buffered SSE stream supporting `Last-Event-ID` replay for `topic`.
- **`func webSsePublish(streamId: i64, eventName: str, data: str, retryMs: i64) -> i64`** — `allow: []`
  > Publishes a monotonic SSE event into `streamId` and returns its assigned sequence ID.
- **`func webSseStreamCount(streamId: i64) -> i64`** — `allow: []`
  > Returns total published event count on SSE `streamId`.
- **`func webSsePollSince(streamId: i64, lastEventId: i64) -> str`** — `allow: []`
  > Renders buffered SSE events with ID greater than `lastEventId`.
- **`func webSseServeOnce(listenFd: i64, streamId: i64, timeoutMs: i64) -> i64`** — `allow: [net]`
  > Serves one live SSE client connection on `listenFd`, honoring `Last-Event-ID` replay.
- **`func webSseFetchLocal(port: i64, path: str, lastEventId: i64) -> str`** — `allow: [net]`
  > Fetches SSE wire frames over TCP from `127.0.0.1:<port><path>` starting after `lastEventId`.
- **`func webSseStreamClose(streamId: i64) -> i64`** — `allow: []`
  > Closes SSE replay stream `streamId`.
- **`func webAlpnSelect(offers: str) -> str`** — `allow: []`
  > Negotiates TLS 1.3 ALPN protocol token from comma-separated `offers`.
- **`func webTlsHandshake(sni: str, offers: str, zeroRtt: i64, routeIdempotent: i64) -> str`** — `allow: []`
  > Validates TLS 1.3 SNI, ALPN selection, and 0-RTT idempotency posture (`routeIdempotent != 0`).
- **`func webReactorOpen() -> i64`** — `allow: [net]`
  > Opens the built-in `mulk.web` OS kernel event reactor.
- **`func webReactorPoll(timeoutMs: i64) -> i64`** — `allow: [net]`
  > Polls readiness/timers on the built-in `mulk.web` reactor up to `timeoutMs`.
- **`func webReactorBackend() -> str`** — `allow: [net]`
  > Returns active backend name (`kqueue`, `io_uring`, or `epoll`) for the `mulk.web` reactor.
- **`func webReactorClose() -> i64`** — `allow: [net]`
  > Closes the built-in `mulk.web` OS reactor.
- **`func webServeLive(port: i64, maxConns: i64) -> i64`** — `allow: [net]`
  > Starts the live HTTP/1.1 keep-alive, HTTP/2, WS, SSE & TLS 1.3 server on `port` up to `maxConns` (`0` = unbounded).
- **`func webProtoRegister(alpn: str, label: str, major: i64, minor: i64) -> i64`** — `allow: []`
  > Registers an extensible HTTP protocol version (`alpn`, `label`, `major`, `minor`) into ALPN dispatch.
- **`func webProtoNegotiate(offers: str) -> str`** — `allow: []`
  > Negotiates the highest-supported HTTP protocol across client `offers`.
- **`func webHttpDetectVersion(rawPacket: str) -> str`** — `allow: []`
  > Detects HTTP wire version (`HTTP/1.0`..`HTTP/4.0`) from raw packet bytes.
- **`func webH2EncodeFrameHex(frameType: i64, flags: i64, streamId: i64, payload: str) -> str`** — `allow: []`
  > Encodes an RFC 9113 HTTP/2 binary 9-byte header + payload frame as hex.
- **`func webH2DecodeFrameHex(frameHex: str) -> str`** — `allow: []`
  > Decodes a hex-encoded RFC 9113 HTTP/2 binary frame into `ok|type|flags|stream|len|payload`.
- **`func webH3EncodeHeadersHex(method: str, path: str, authority: str) -> str`** — `allow: []`
  > Encodes RFC 9114 HTTP/3 QUIC varint HEADERS + QPACK fields as hex.
- **`func webH3DecodeFrameHex(frameHex: str) -> str`** — `allow: []`
  > Decodes a hex-encoded RFC 9114 HTTP/3 QUIC varint frame.
- **`func webDispatchVersioned(protoOffers: str, method: str, path: str, authority: str) -> str`** — `allow: []`
  > Dispatches a version-agnostic request across HTTP/1.x, HTTP/2, HTTP/3, or registered custom ALPN protocols.
- **`func webReqPath() -> str`** — `allow: []`
  > Reads the normalized request path inside an active `mulk.web` route handler.
- **`func webReqQueryParam(key: str) -> str`** — `allow: []`
  > Reads URL-decoded query parameter `key` inside an active `mulk.web` route handler.
- **`func webReqBody() -> str`** — `allow: []`
  > Reads the raw HTTP request payload body inside an active `mulk.web` route handler.
- **`func webReqHeader(name: str) -> str`** — `allow: []`
  > Reads an HTTP request header `name` (case-insensitive) inside an active `mulk.web` route handler.
- **`func webSetRespStatus(status: i64) -> i64`** — `allow: []`
  > Sets the per-request HTTP response status code (`100..599`) for the current `mulk.web` handler thread.
- **`func webSetRespHeader(name: str, value: str) -> i64`** — `allow: []`
  > Sets a sanitized HTTP response header (`name: value`, overriding `Content-Type` or adding custom headers; returns `-1` on CRLF injection).
- **`func webStreamWrite(chunk: str) -> i64`** — `allow: []`
  > Streams a live HTTP/1.1 chunk (`Transfer-Encoding: chunked`) or SSE frame immediately over the active client socket.
- **`func webIsUnsafeUrlTarget(targetUrl: str) -> bool`** — `allow: []`
  > Checks whether URL `targetUrl` resolves to loopback, private RFC 1918/ULA, cloud IMDS, or a restricted scheme (`true` unsafe).
- **`func webContainsNormalized(text: str, needle: str) -> bool`** — `allow: []`
  > Case-insensitively scans `text` after collapsing ASCII whitespace, decoding `%XX`, and flattening `/*...*/` SQL comments.

