use mulk_ast::{
    Block, Diagnostic, EnumDecl, FuncDecl, Item, Module, RecordDecl, Severity, SourceFile, Span,
    Stmt, TaskDecl, TraitDecl, TypeExpr, format_module,
};

#[derive(Debug, Clone)]
pub struct DocState {
    pub uri: String,
    pub text: String,
    pub module: Module,
    pub imported: Vec<(String, Module)>,
    pub diags: Vec<Diagnostic>,
}

pub fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn span_to_range_json(s: Span) -> String {
    let l0 = s.line.saturating_sub(1);
    let c0 = s.col.saturating_sub(1);
    let c1 = c0 + s.len.max(1);
    format!(
        "{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}}",
        l0, c0, l0, c1
    )
}

fn format_dim(d: &mulk_ast::DimArg) -> String {
    match d {
        mulk_ast::DimArg::Const(n) => n.to_string(),
        mulk_ast::DimArg::Named(s) => s.clone(),
    }
}

fn format_type(t: &TypeExpr) -> String {
    let mut s = t.name.clone();
    if !t.generics.is_empty() {
        let gs: Vec<String> = t
            .generics
            .iter()
            .map(|g| match g {
                mulk_ast::TypeArg::Type(sub) => format_type(sub),
                mulk_ast::TypeArg::Dim(d) => format_dim(d),
                mulk_ast::TypeArg::Shape(ds) => format!(
                    "[{}]",
                    ds.iter().map(format_dim).collect::<Vec<_>>().join(", ")
                ),
            })
            .collect();
        s.push('<');
        s.push_str(&gs.join(", "));
        s.push('>');
    }
    if t.optional {
        s.push('?');
    }
    s
}

fn line_prefix(text: &str, line0: usize, char0: usize) -> String {
    let Some(line_str) = text.lines().nth(line0) else {
        return String::new();
    };
    line_str.chars().take(char0).collect()
}

pub fn word_at_position(text: &str, line0: usize, char0: usize) -> String {
    let Some(line_str) = text.lines().nth(line0) else {
        return String::new();
    };
    let chars: Vec<char> = line_str.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    let mut idx = char0.min(chars.len().saturating_sub(1));
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '@';
    if !is_word(chars[idx]) && idx > 0 && is_word(chars[idx - 1]) {
        idx -= 1;
    }
    if !is_word(chars[idx]) {
        return String::new();
    }
    let mut start = idx;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    let mut end = idx + 1;
    while end < chars.len() && is_word(chars[end]) {
        end += 1;
    }
    chars[start..end].iter().collect()
}

struct CompItem<'a> {
    label: &'a str,
    kind: u8, // 3=Function, 6=Variable, 7=Class/Record, 14=Keyword, 15=Snippet, 22=Struct, 25=TypeParam/Unit
    detail: &'a str,
    doc: &'a str,
    insert: Option<&'a str>,
    is_snippet: bool,
}

fn push_comp_json(
    out: &mut Vec<String>,
    label: &str,
    kind: u8,
    detail: &str,
    doc: &str,
    insert: Option<&str>,
    is_snippet: bool,
) {
    let ins_fmt = if is_snippet { 2 } else { 1 };
    let ins_text = insert.unwrap_or(label);
    out.push(format!(
        "{{\"label\":\"{}\",\"kind\":{},\"detail\":\"{}\",\"documentation\":{{\"kind\":\"markdown\",\"value\":\"{}\"}},\"insertText\":\"{}\",\"insertTextFormat\":{}}}",
        json_escape(label),
        kind,
        json_escape(detail),
        json_escape(doc),
        json_escape(ins_text),
        ins_fmt
    ));
}

pub fn handle_completion(doc: &DocState, line0: usize, char0: usize) -> String {
    let prefix = line_prefix(&doc.text, line0, char0);
    let trimmed = prefix.trim_start();
    let mut items = Vec::new();

    // 0. `@` Attribute completion
    if let Some(at_tail) = trimmed.rsplit('@').next() {
        if trimmed.ends_with('@') || (!at_tail.contains(' ') && trimmed.contains('@')) {
            let attrs = [
                ("key", "Primary key column in `table record` (`@key id: Muid<T>`)"),
                ("unique", "Unique SQL index constraint (`@unique code: Text`)"),
                ("index", "Secondary / composite / HNSW index (`@index` or `@index(col1, col2)`)"),
                ("foreign", "Referential foreign key (`@foreign(Customer.id, onDelete: .restrict)`)"),
                ("tenantScoped", "Enforce compile-time multi-tenant isolation `[E0602]` (`@tenantScoped(\"orgId\")`)"),
                ("primaryKey", "Composite table primary key (`@primaryKey(orgId, seqId)`)"),
                ("encrypted", "AEAD column encryption + `[E0510]` secret tainting (`@encrypted(.aead)`)"),
                ("version", "Optimistic concurrency revision column (`@version rev: u64 = 1`)"),
                ("outbox", "Edge-to-Cloud local WAL outbox table generation (`@outbox`)"),
                ("systemAdmin", "Exempt cross-tenant query from `[E0602]` `@tenantScoped` requirement"),
                ("idempotent", "Safe retry & 0-RTT QUIC route opt-in (`[E0702]`)"),
                ("receipt", "Cryptographic SCITT route receipt trail (`@receipt(.scitt)`)"),
                ("abi", "Stable C ABI symbol visibility export (`@abi(stable)`)"),
                ("wire", "Packed fixed wire endianness (`@wire(endian: .little)`)"),
                ("aligned", "Cache-line struct alignment (`@aligned(64)`)"),
            ];
            let ins_prefix = if trimmed.ends_with('@') { "" } else { "@" };
            for (name, doc_s) in attrs {
                let lbl = format!("@{}", name);
                let ins = if ins_prefix.is_empty() { name.to_string() } else { lbl.clone() };
                push_comp_json(&mut items, &lbl, 12, "Mulk Attribute", doc_s, Some(&ins), false);
            }
            return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
        }
    }

    // 1. `import ...` completion
    if trimmed.starts_with("import ") && !trimmed.contains("import c") {
        let std_mods = [
            ("std.id", "Post-Quantum MUID-256 PQ & MUID-128s UUIDv7 (`muidNew`, `muidNewFor`, `muidFrom`, `muidMask`)"),
            ("mulk.db", "Compile-time ORM (`dbAutoMigrate`, `dbInsertRecord`, `sql`, `libsqlite3`, PG Wire v3, Arrow, C11 pool)"),
            ("mulk.web", "7-layer zero-heap HTTP engine (`route`, durable steps, virtual actors, OpenAPI 3.1, MOQT)"),
            ("std.net.reactor", "OS-adaptive non-blocking kqueue / io_uring / epoll event reactor"),
            ("std.core.env", "Zero-heap .env loader & env getters (`loadDotEnv`, `envString`, `envInt`)"),
            ("std.data.redis", "Redis / Valkey RESP3 client (`redisConnect`, `redisSet`, `redisGet`, `redisIncr`)"),
            ("std.data.sqlite", "Embedded persistent SQLite3 engine (`sqliteOpen`, `sqliteExec`, `sqliteInsert`)"),
            ("std.data.postgres", "PostgreSQL Wire v3 transactional client (`pgConnect`, `pgInsertLedger`)"),
            ("std.data.bullmq", "BullMQ distributed queue backed by Redis/Valkey (`queueOpen`, `queueAdd`)"),
            ("std.data.drivers", "Enterprise Arrow ADBC, Kafka, RESP3, MQTT5 & PG3 wire framing"),
            ("std.net.http", "io_uring HTTP/3 zero-heap client/server primitives"),
            ("std.net.auth", "Zero-trust OIDC/JWT HS256 bearer verification"),
            ("std.net.agent", "AI Agent structured tool-loop dispatch"),
            ("std.net.quic", "Encrypted QUIC telemetry packet framing"),
            ("std.crypto.pq", "Constant-time ChaCha20 AEAD & FIPS 203/204 ML-KEM/ML-DSA PQ crypto"),
            ("std.crypto.aead", "Authenticated encryption telemetry sealers"),
            ("std.robot.bus", "Zero-heap CAN actuator bus dispatch"),
            ("std.robot.fieldbus", "SocketCAN-FD 64-byte BRS + EtherCAT PDO cyclic frames"),
            ("std.robot.supervisor", "Shared-memory robotics supervision loop"),
            ("std.sync.ring", "Lock-free SPSC wait-free ring buffer"),
            ("std.tensor.tensor", "Compile-time shape-verified Tensor<[R, C], f16> kernels"),
            ("std.units.units", "6D SI dimensional physics types (`Meters`, `Radians`, `NewtonMeters`)"),
            ("mulk.schema", "Zero-GC JSON/Form/Env/@wire boundary validator & OpenAPI 3.1 generator"),
            ("hal", "Hardware & OS capabilities (`console`, `fs`, `env`, `net`, `canBus`, `npu0`, `radio`)"),
        ];
        for (m, d) in std_mods {
            push_comp_json(&mut items, m, 9, "Mulk stdlib module", d, Some(m), false);
        }
        return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
    }

    // 2. Capabilities inside `allow: [...]` or `hal.{...}`
    if (trimmed.contains("allow:") && !trimmed.contains(']'))
        || trimmed.contains("hal.{")
    {
        let caps = [
            ("console", "Console / terminal stdout output capability"),
            ("db", "Database relational ORM capability (`mulk.db`, or narrow via `db.only(tables: [...])`)"),
            ("clock", "Monotonic & wall-clock timing + MUID-256 entropy timestamp capability"),
            ("fs", "Local filesystem read/write capability"),
            ("files", "Project file access capability"),
            ("env", "OS environment / `.env` configuration access capability"),
            ("net", "Networking / sockets / Redis / Postgres / HTTP/3 capability"),
            ("canBus", "Deterministic SocketCAN / CAN-FD actuator bus capability"),
            ("npu0", "Primary Edge NPU hardware accelerator capability"),
            ("npu1", "Secondary Edge NPU hardware accelerator capability"),
            ("gpu0", "GPU PTX / SPIR-V compute capability"),
            ("radio", "Telemetry radio / wireless transmission capability"),
        ];
        for (c, d) in caps {
            push_comp_json(&mut items, c, 12, "HAL Capability", d, None, false);
        }
        return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
    }

    // 3. Dot-triggered completion (unit literals, StaticArena methods, AST record fields)
    if let Some(before_dot) = prefix.strip_suffix('.') {
        let tok: String = before_dot
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if !tok.is_empty() && tok.chars().all(|c| c.is_ascii_digit() || c == '_') {
            let units = [
                ("us", "Microseconds (`every: 500.us`)"),
                ("ms", "Milliseconds (`every: 1.ms`)"),
                ("s", "Seconds (`Seconds`)"),
                ("m", "Meters (`Meters`)"),
                ("mps", "Meters per second (`m/s`)"),
                ("rad", "Radians (`Radians`)"),
                ("Nm", "Newton-meters torque (`NewtonMeters`)"),
                ("NmPerRad", "Rotational stiffness (`Nm/rad`)"),
                ("kg", "Kilograms (`Mass`)"),
                ("Hz", "Hertz frequency"),
            ];
            for (u, d) in units {
                push_comp_json(&mut items, u, 11, "SI Unit Suffix", d, None, false);
            }
            return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
        }

        // Check record fields & arena methods matching variable `tok`
        for item in &doc.module.items {
            if let Item::Record(r) = item {
                for f in &r.fields {
                    push_comp_json(
                        &mut items,
                        &f.name,
                        5,
                        &format!("{}.{}", r.name, f.name),
                        &format!("Record field `{}`: `{}`", f.name, format_type(&f.ty)),
                        None,
                        false,
                    );
                }
            }
        }
        if tok == "db" {
            for (meth, sig, doc_s, ins) in [
                ("only", "db.only(tables: [\"...\"])", "Least-privilege table capability whitelist `[E0603]`", "only(tables: [\"${1:orders}\"])"),
                ("readOnly", "db.readOnly(tables: [\"...\"])", "Read-only table capability whitelist `[E0603]`", "readOnly(tables: [\"${1:orders}\"])"),
                ("scoped", "db.scoped(to: orgId)", "Attach multi-tenant `@tenantScoped` filter `[E0602]`", "scoped(to: ${1:org})"),
                ("from", "db.from(TableRecord)", "Begin typed query builder against `table record`", "from(${1:Orders})"),
            ] {
                push_comp_json(&mut items, meth, 2, sig, doc_s, Some(ins), true);
            }
        }
        for (meth, sig, doc_s) in [
            ("scoped", "scoped(to: tenantId)", "Apply `@tenantScoped` filter to satisfy `[E0602]`"),
            ("from", "from(TableRecord)", "Select primary `table record` target in query chain"),
            ("join", "join(OtherTable)", "Eager FK INNER JOIN (prevents N+1 `[E0605]`)"),
            ("include", "include(RelatedTable)", "Eagerly load relation to prevent N+1 `[E0605]`"),
            ("select", "select(SummaryRecord)", "Project validated columns into stack `SummaryRecord` (`[E0604]`)"),
            ("where", "where(col: str, val)", "Add prepared `?k` equality filter clause"),
            ("whereIf", "whereIf(cond: bool, col: str, val)", "Conditionally append prepared `?k` predicate"),
            ("orderBy", "orderBy(\"col DESC\")", "Sort query results statically checked against schema"),
            ("limit", "limit(n: i64)", "Cap query row count (`LIMIT n`)"),
            ("first", "first() -> Table?", "Execute query with `LIMIT 1` & hydrate `MulkOpt_<Table>`"),
            ("count", "count() -> i64", "Execute `SELECT COUNT(*)` with bound params"),
            ("all", "all() -> i64", "Execute query and stream matching rows"),
            ("delete", "delete() -> i64", "Execute scoped prepared `DELETE` returning changes"),
            ("transaction", "transaction { ... }", "Lexical SQL transaction (`BEGIN`/`COMMIT`)"),
            ("savepoint", "savepoint(\"sp\") { ... }", "Lexical SQL `SAVEPOINT` / `RELEASE` block"),
            ("alloc", "alloc(bytes: i64) -> i64", "Allocate fixed bytes in `StaticArena<N>` (zero heap)"),
            ("remaining", "remaining() -> i64", "Remaining scratchpad bytes in `StaticArena<N>`"),
            ("reset", "reset() -> void", "Reset `StaticArena<N>` cursor"),
            ("send", "send(val: T) -> bool", "Push message onto bounded `Channel<T, limit: N>`"),
            ("recv", "recv() -> T?", "Pop optional message from `Channel<T, limit: N>`"),
        ] {
            push_comp_json(&mut items, meth, 2, sig, doc_s, None, false);
        }
        if trimmed.ends_with('.') || trimmed.ends_with(": .") || trimmed.ends_with(", .") || trimmed.ends_with("[.") {
            for sym in [
                "restrict", "cascade", "setNull", "aead", "http", "mcpTool", "a2aAgent",
                "pqcHybrid", "zeroRtt", "little", "big", "hnsw", "cosine", "int8", "bf16",
            ] {
                push_comp_json(&mut items, sym, 20, "Leading-dot modifier", "Mulk enum/modifier symbol", None, false);
            }
        }
        return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
    }

    // 4. Type position (`: `, `-> `, `throws(`)
    let after_colon_only = trimmed.ends_with(':') || trimmed.ends_with(": ") || trimmed.ends_with("-> ") || trimmed.ends_with("->");
    if after_colon_only && !trimmed.starts_with("allow:") && !trimmed.starts_with("memory:") && !trimmed.starts_with("every:") {
        let builtins = [
            ("i64", "64-bit signed integer"),
            ("i32", "32-bit signed integer"),
            ("u64", "64-bit unsigned integer"),
            ("u32", "32-bit unsigned integer"),
            ("u8", "8-bit unsigned byte"),
            ("f64", "64-bit IEEE-754 float"),
            ("f32", "32-bit IEEE-754 float"),
            ("f16", "16-bit half-precision Edge NPU float"),
            ("bool", "Boolean (`true` / `false`)"),
            ("str", "UTF-8 string slice"),
            ("Text", "UTF-8 relational/schema string type"),
            ("Muid", "Post-Quantum 256-bit sortable Crockford Base32 ID (`std.id`)"),
            ("Muid<Record>", "Phantom entity-typed PQ MUID preventing cross-entity ID mix-ups `[E0308]`"),
            ("Uuid", "Legacy 128-bit RFC 4122 / 9562 UUID validator"),
            ("Decimal", "High-precision decimal column type"),
            ("Money", "Integer minor-unit currency type"),
            ("Timestamp", "ISO/UTC timestamp column type"),
            ("Bytes", "Binary BLOB / payload type"),
            ("bf16", "Brain float 16 NPU quantized scalar"),
            ("int8", "8-bit quantized NPU integer scalar"),
            ("int4", "4-bit packed NPU quantized integer scalar"),
            ("OwnerScope", "Multi-tenant scope proof token for `@tenantScoped` ORM tables"),
            ("Email", "mulk.schema RFC email validator"),
            ("Url", "mulk.schema HTTP/HTTPS URI validator"),
            ("Ipv4", "mulk.schema IPv4 address validator"),
            ("Hostname", "mulk.schema DNS hostname validator"),
            ("Slug", "mulk.schema URL slug validator (`[a-z0-9-]`)"),
            ("MacAddress", "mulk.schema IEEE 802 MAC address validator"),
            ("IsoDate", "mulk.schema ISO-8601 `YYYY-MM-DD` date validator"),
            ("SemVer", "mulk.schema Semantic Version `X.Y.Z` validator"),
            ("Port", "mulk.schema TCP/UDP port (`1..65535`)"),
            ("Meters", "6D SI Length (`m`)"),
            ("Radians", "SI Angle (`rad`)"),
            ("NewtonMeters", "6D SI Torque (`N*m`)"),
            ("NmPerRad", "Rotational spring constant (`Nm/rad`)"),
            ("Tensor<[2, 4], f16>", "Compile-time shape-verified 2D tensor"),
            ("StaticArena<512>", "Zero-heap deterministic scratchpad arena"),
            ("Channel<i64, limit: 16>", "Bounded wait-free channel"),
        ];
        for (t, d) in builtins {
            push_comp_json(&mut items, t, 25, "Mulk Type", d, None, false);
        }
        for item in &doc.module.items {
            match item {
                Item::Record(r) => push_comp_json(&mut items, &r.name, 7, "record", "User-defined record type", None, false),
                Item::Enum(e) => push_comp_json(&mut items, &e.name, 13, "enum", "User-defined enum type", None, false),
                Item::Trait(tr) => push_comp_json(&mut items, &tr.name, 8, "trait", "User-defined trait", None, false),
                _ => {}
            }
        }
        return format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","));
    }

    // 5. General completions: AST declarations + imported module symbols + stdlib + snippets + keywords
    for (_, imp_mod) in &doc.imported {
        let imp_mod_name = imp_mod.path.as_ref().map(|p| p.path.join(".")).unwrap_or_else(|| "imported".to_string());
        for item in &imp_mod.items {
            match item {
                Item::Func(f) => {
                    let ps: Vec<String> = f.params.iter().map(|p| format!("{}: {}", p.name, format_type(&p.ty))).collect();
                    let ret = f.return_type.as_ref().map(format_type).unwrap_or_else(|| "void".to_string());
                    let sig = format!("func {}({}) -> {}", f.name, ps.join(", "), ret);
                    push_comp_json(&mut items, &f.name, 3, &sig, &format!("Imported from `{}`", imp_mod_name), None, false);
                }
                Item::Record(r) => push_comp_json(&mut items, &r.name, 7, "record", &format!("Imported record from `{}`", imp_mod_name), None, false),
                Item::Enum(e) => push_comp_json(&mut items, &e.name, 13, "enum", &format!("Imported enum from `{}`", imp_mod_name), None, false),
                Item::Trait(tr) => push_comp_json(&mut items, &tr.name, 8, "trait", &format!("Imported trait from `{}`", imp_mod_name), None, false),
                _ => {}
            }
        }
    }
    for item in &doc.module.items {
        match item {
            Item::Func(f) => {
                let ps: Vec<String> = f.params.iter().map(|p| format!("{}: {}", p.name, format_type(&p.ty))).collect();
                let sig = format!("func {}({})", f.name, ps.join(", "));
                push_comp_json(&mut items, &f.name, 3, &sig, "Function declared in current module", None, false);
            }
            Item::Task(t) => push_comp_json(&mut items, &t.name, 3, "task", "Task declared in current module", None, false),
            Item::Record(r) => push_comp_json(&mut items, &r.name, 7, "record", "Record schema/struct", None, false),
            Item::Enum(e) => {
                push_comp_json(&mut items, &e.name, 13, "enum", "Algebraic enum", None, false);
                for v in &e.variants {
                    push_comp_json(&mut items, &v.name, 20, &format!("{}.{}", e.name, v.name), "Enum variant", None, false);
                }
            }
            _ => {}
        }
    }

    // Standard library & runtime intrinsics
    let std_fns: &[CompItem<'_>] = &[
        CompItem { label: "loadDotEnv", kind: 3, detail: "loadDotEnv(path: str) -> i64", doc: "Read `.env` file (`allow: [fs, env]`) cleanly with OS env precedence.", insert: Some("loadDotEnv(\"${1:.env}\")"), is_snippet: true },
        CompItem { label: "envString", kind: 3, detail: "envString(key: str, fallback: str) -> str", doc: "Read env/dotenv string (`allow: [env]`).", insert: Some("envString(\"${1:KEY}\", \"${2:default}\")"), is_snippet: true },
        CompItem { label: "redisConnect", kind: 3, detail: "redisConnect(url: str) -> i64", doc: "Connect to Redis/Valkey RESP3 (`redis://`, `valkey://`, or `memory://`).", insert: Some("redisConnect(\"${1:valkey://127.0.0.1:6379}\")"), is_snippet: true },
        CompItem { label: "redisSet", kind: 3, detail: "redisSet(conn: i64, key: str, value: str) -> i64", doc: "Store key/value in Redis/Valkey.", insert: None, is_snippet: false },
        CompItem { label: "redisGet", kind: 3, detail: "redisGet(conn: i64, key: str) -> str", doc: "Fetch string value from Redis/Valkey.", insert: None, is_snippet: false },
        CompItem { label: "redisIncr", kind: 3, detail: "redisIncr(conn: i64, key: str) -> i64", doc: "Atomically increment counter in Redis/Valkey.", insert: None, is_snippet: false },
        CompItem { label: "sqliteOpen", kind: 3, detail: "sqliteOpen(path: str) -> i64", doc: "Open SQLite3-format persistent file or `:memory:`.", insert: Some("sqliteOpen(\"${1::memory:}\")"), is_snippet: true },
        CompItem { label: "sqliteInsert", kind: 3, detail: "sqliteInsert(db: i64, table: str, key: str, value: str, amount: i64) -> i64", doc: "Insert row into embedded SQLite3 DB.", insert: None, is_snippet: false },
        CompItem { label: "muidNew", kind: 3, detail: "muidNew() -> Muid", doc: "Generate 256-bit Post-Quantum monotonic Crockford Base32 MUID with CRC-16 check.", insert: Some("muidNew()"), is_snippet: true },
        CompItem { label: "muidNewFor", kind: 3, detail: "muidNewFor(Record) -> Muid<Record>", doc: "Generate entity-prefixed 256-bit PQ MUID bound statically to `Record` phantom type.", insert: Some("muidNewFor(${1:Customer})"), is_snippet: true },
        CompItem { label: "muidFrom", kind: 3, detail: "muidFrom(ns: str, payload: str) -> Muid", doc: "Compute deterministic SHA-256 content-addressed v8 MUID (`cid_...`).", insert: Some("muidFrom(\"${1:mulk.ota}\", ${2:payload})"), is_snippet: true },
        CompItem { label: "muidMask", kind: 3, detail: "muidMask(id: Muid, secret key: str) -> Muid", doc: "Cryptographically blind internal timestamp & node fingerprint for public API export.", insert: Some("muidMask(${1:id}, secret \"${2:key}\")"), is_snippet: true },
        CompItem { label: "muidUnmask", kind: 3, detail: "muidUnmask(masked: Muid, secret key: str, prefix: str) -> Muid", doc: "Recover original MUID and entity prefix from a blinded public token.", insert: Some("muidUnmask(${1:pubId}, secret \"${2:key}\", \"${3:customer}\")"), is_snippet: true },
        CompItem { label: "muidIsValid", kind: 3, detail: "muidIsValid(id: str) -> bool", doc: "Verify Crockford Base32 encoding and CRC-16-CCITT checksum.", insert: None, is_snippet: false },
        CompItem { label: "dbAutoMigrate", kind: 3, detail: "dbAutoMigrate(conn: i64, TableRecord) -> i64", doc: "Create table, constraints (`CHECK`/`FK`), indexes & `_mulk_outbox` on live SQLite3.", insert: Some("dbAutoMigrate(${1:db}, ${2:Orders})"), is_snippet: true },
        CompItem { label: "dbInsertRecord", kind: 3, detail: "dbInsertRecord(conn: i64, row: TableRecord) -> i64", doc: "Insert typed record via prepared `sqlite3_prepare_v2` / `bind_*`.", insert: Some("dbInsertRecord(${1:db}, ${2:row})"), is_snippet: true },
        CompItem { label: "dbOpenSqlite", kind: 3, detail: "dbOpenSqlite(path: str) -> i64", doc: "Open real embedded SQLite3 DB (`libsqlite3` via POSIX `dlopen`, `\").memory:\"` supported).", insert: Some("dbOpenSqlite(\"${1::memory:}\")"), is_snippet: true },
        CompItem { label: "dbClose", kind: 3, detail: "dbClose(conn: i64) -> i64", doc: "Finalize statements and close `mulk.db` connection.", insert: None, is_snippet: false },
        CompItem { label: "dbSavepoint", kind: 3, detail: "dbSavepoint(conn: i64, name: str) -> i64", doc: "Create nested SQLite/PG `SAVEPOINT`.", insert: Some("dbSavepoint(${1:db}, \"${2:sp0}\")"), is_snippet: true },
        CompItem { label: "dbRollbackTo", kind: 3, detail: "dbRollbackTo(conn: i64, name: str) -> i64", doc: "Roll back to named SQL `SAVEPOINT`.", insert: None, is_snippet: false },
        CompItem { label: "dbOutboxPush", kind: 3, detail: "dbOutboxPush(conn: i64, topic: str, payload: str) -> i64", doc: "Push mutation reliably into local `@outbox` WAL queue.", insert: None, is_snippet: false },
        CompItem { label: "dbPgWireCheck", kind: 3, detail: "dbPgWireCheck(sql: str, orgId: str) -> i64", doc: "Encode & validate PostgreSQL Wire v3 binary `Parse`+`Bind` frame.", insert: None, is_snippet: false },
        CompItem { label: "dbArrowSumI64", kind: 3, detail: "dbArrowSumI64(a0..a3: i64) -> i64", doc: "Zero-copy Apache Arrow C Data Interface i64 columnar reduction.", insert: None, is_snippet: false },
        CompItem { label: "dbArrowDotF64", kind: 3, detail: "dbArrowDotF64(a0, a1, b0, b1: f64) -> f64", doc: "Zero-copy Apache Arrow columnar vector dot product.", insert: None, is_snippet: false },
        CompItem { label: "dbVectorCosineDist", kind: 3, detail: "dbVectorCosineDist(a0..a3, b0..b3) -> f64", doc: "pgvector `<=>` native cosine distance operator.", insert: None, is_snippet: false },
        CompItem { label: "webRegisterRoute", kind: 3, detail: "webRegisterRoute(method: str, path: str, status: i64, body: str) -> i64", doc: "Register `mulk.web` dual-tier HTTP route.", insert: Some("webRegisterRoute(\"${1:GET}\", \"${2:/v1/health}\", 200, \"${3:{\\\"ok\\\":true}}\")"), is_snippet: true },
        CompItem { label: "webTestRequest", kind: 3, detail: "webTestRequest(rawHttp: str) -> str", doc: "Dispatch in-process request through `mulk.web` anti-smuggling + 7 security headers.", insert: None, is_snippet: false },
        CompItem { label: "webDurableStep", kind: 3, detail: "webDurableStep(stepName: str, val: str) -> i64", doc: "Execute idempotent durable workflow WAL step.", insert: None, is_snippet: false },
        CompItem { label: "webActorSend", kind: 3, detail: "webActorSend(actorId: str, delta: i64, state: str) -> i64", doc: "Send serialized state message to `mulk.web` virtual actor.", insert: None, is_snippet: false },
        CompItem { label: "webScittReceipt", kind: 3, detail: "webScittReceipt(action: str, subject: str) -> str", doc: "Generate SHA-256 SCITT audit receipt.", insert: None, is_snippet: false },
        CompItem { label: "webMoqPublish", kind: 3, detail: "webMoqPublish(track: str, seq: i64, payload: str) -> str", doc: "Publish low-latency MOQT media/telemetry frame.", insert: None, is_snippet: false },
        CompItem { label: "webWsAcceptKey", kind: 3, detail: "webWsAcceptKey(clientKey: str) -> str", doc: "Compute RFC 6455 Sec-WebSocket-Accept key (`Base64(SHA-1(key + GUID))`).", insert: None, is_snippet: false },
        CompItem { label: "webWsHandshake", kind: 3, detail: "webWsHandshake(rawHttpReq: str) -> str", doc: "Validate WebSocket Upgrade HTTP request and return `101 Switching Protocols`.", insert: None, is_snippet: false },
        CompItem { label: "webWsEncodeFrameHex", kind: 3, detail: "webWsEncodeFrameHex(opcode: i64, fin: i64, maskKey: i64, payload: str) -> str", doc: "Encode RFC 6455 binary WebSocket frame (7-bit/16-bit length + optional XOR mask) as hex.", insert: None, is_snippet: false },
        CompItem { label: "webWsDecodeFrameHex", kind: 3, detail: "webWsDecodeFrameHex(frameHex: str) -> str", doc: "Decode & unmask RFC 6455 binary WebSocket frame into `ok|opcode|fin|masked|payload`.", insert: None, is_snippet: false },
        CompItem { label: "webWsListenLocal", kind: 3, detail: "webWsListenLocal(port: i64) -> i64", doc: "Bind local TCP WebSocket listener on `127.0.0.1:<port>` (`0` for ephemeral).", insert: Some("webWsListenLocal(${1:0})"), is_snippet: true },
        CompItem { label: "webWsAcceptClient", kind: 3, detail: "webWsAcceptClient(listenFd: i64, timeoutMs: i64) -> i64", doc: "Accept client TCP connection, verify RFC 6455 Upgrade handshake, return WS channel.", insert: None, is_snippet: false },
        CompItem { label: "webWsConnectLocal", kind: 3, detail: "webWsConnectLocal(port: i64, path: str, clientKey: str) -> i64", doc: "Connect TCP WebSocket client, perform RFC 6455 handshake, return WS channel.", insert: None, is_snippet: false },
        CompItem { label: "webWsSendText", kind: 3, detail: "webWsSendText(channel: i64, text: str) -> i64", doc: "Send RFC 6455 text frame over in-memory or POSIX socket WebSocket channel.", insert: None, is_snippet: false },
        CompItem { label: "webWsRecvText", kind: 3, detail: "webWsRecvText(channel: i64) -> str", doc: "Receive & unmask next RFC 6455 message (auto-replies Pong on Ping frames).", insert: None, is_snippet: false },
        CompItem { label: "webWsClose", kind: 3, detail: "webWsClose(channel: i64, code: i64) -> i64", doc: "Send RFC 6455 Close (`0x8`) frame and close WebSocket channel.", insert: None, is_snippet: false },
        CompItem { label: "webSseHeaders", kind: 3, detail: "webSseHeaders(corsOrigin: str) -> str", doc: "Build HTTP/1.1 `Content-Type: text/event-stream` SSE response headers.", insert: None, is_snippet: false },
        CompItem { label: "webSseFormatEvent", kind: 3, detail: "webSseFormatEvent(id: i64, eventName: str, data: str, retryMs: i64) -> str", doc: "Format zero-heap SSE frame (`id:`, `event:`, `retry:`, multiline `data:` + `\\n\\n`).", insert: Some("webSseFormatEvent(${1:1}, \"${2:telemetry}\", ${3:payload}, 3000)"), is_snippet: true },
        CompItem { label: "webSseStreamOpen", kind: 3, detail: "webSseStreamOpen(topic: str) -> i64", doc: "Open zero-heap SSE circular replay stream supporting `Last-Event-ID`.", insert: Some("webSseStreamOpen(\"${1:/v1/events}\")"), is_snippet: true },
        CompItem { label: "webSsePublish", kind: 3, detail: "webSsePublish(streamId: i64, eventName: str, data: str, retryMs: i64) -> i64", doc: "Publish monotonic SSE event into stream ring buffer and return assigned ID.", insert: None, is_snippet: false },
        CompItem { label: "webSsePollSince", kind: 3, detail: "webSsePollSince(streamId: i64, lastEventId: i64) -> str", doc: "Render buffered SSE wire events after `lastEventId` for `Last-Event-ID` reconnects.", insert: None, is_snippet: false },
        CompItem { label: "webSseServeOnce", kind: 3, detail: "webSseServeOnce(listenFd: i64, streamId: i64, timeoutMs: i64) -> i64", doc: "Serve live HTTP `text/event-stream` response honoring client `Last-Event-ID` header.", insert: None, is_snippet: false },
        CompItem { label: "webSseFetchLocal", kind: 3, detail: "webSseFetchLocal(port: i64, path: str, lastEventId: i64) -> str", doc: "Fetch live SSE frames over TCP (`Accept: text/event-stream` + `Last-Event-ID`).", insert: None, is_snippet: false },
        CompItem { label: "route (mulk.web)", kind: 15, detail: "mulk.web HTTP/MCP endpoint template", doc: "Declare capability-checked HTTP/MCP endpoint (`[E0701]`–`[E0702]`).", insert: Some("route ${1:POST} \"${2:/v1/orders}\"\n    expose: [.http, .mcpTool]\n    crypto: .pqcHybrid\n    allow: [${3:db, net, console}]\n    within: ${4:2.s}\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "route WS (WebSocket)", kind: 15, detail: "mulk.web RFC 6455 WebSocket route template", doc: "Declare capability-checked RFC 6455 WebSocket stream endpoint.", insert: Some("route WS \"${1:/v1/ws}\"\n    expose: [.http]\n    allow: [${2:net, console}]\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "route SSE (Server-Sent Events)", kind: 15, detail: "mulk.web SSE text/event-stream route template", doc: "Declare capability-checked Server-Sent Events stream endpoint.", insert: Some("route SSE \"${1:/v1/events}\"\n    expose: [.http]\n    allow: [${2:net, console}]\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "sql", kind: 3, detail: "sql(conn: i64, \"... \\(var) ...\") -> i64", doc: "Compile-time verified parameterized SQL lowered to zero-injection `?1, ?2` binds.", insert: Some("sql(${1:db}, \"SELECT id FROM ${2:orders} WHERE org_id = \\(${3:org})\")"), is_snippet: true },
        CompItem { label: "pgConnect", kind: 3, detail: "pgConnect(url: str) -> i64", doc: "Connect PostgreSQL Wire v3 client (`postgres://...`).", insert: Some("pgConnect(\"${1:postgres://127.0.0.1:5432/db}\")"), is_snippet: true },
        CompItem { label: "queueOpen", kind: 3, detail: "queueOpen(name: str, redisConn: i64) -> i64", doc: "Open BullMQ queue backed by Redis/Valkey.", insert: Some("queueOpen(\"${1:jobs}\", ${2:rConn})"), is_snippet: true },
        CompItem { label: "check", kind: 3, detail: "check(Record, json|form|env|wire: src) -> bool", doc: "Zero-heap boundary validation via `mulk.schema`.", insert: Some("check(${1:Record}, ${2:json}: ${3:payload})"), is_snippet: true },
        CompItem { label: "parse", kind: 3, detail: "parse(Record, json|form|env: src) -> Record", doc: "Zero-heap boundary decode into typed Mulk `record`.", insert: Some("parse(${1:Record}, ${2:json}: ${3:payload})"), is_snippet: true },
        CompItem { label: "toOpenApiSchema", kind: 3, detail: "toOpenApiSchema(Record) -> str", doc: "Compile-time OpenAPI 3.1 schema document generation.", insert: None, is_snippet: false },
        CompItem { label: "toJsonSchema", kind: 3, detail: "toJsonSchema(Record) -> str", doc: "Compile-time JSON Schema Draft 2020-12 string.", insert: None, is_snippet: false },
        CompItem { label: "sealPostQuantum", kind: 3, detail: "sealPostQuantum(secret key: u64, msg: u64, nonce: u64) -> u64", doc: "Constant-time ChaCha20 AEAD + ML-KEM sealing.", insert: None, is_snippet: false },
        CompItem { label: "ctSelect", kind: 3, detail: "ctSelect(cond, a, b) -> i64", doc: "Constant-time branchless `CMOV`/`CSEL` selection allowed on `secret` flags.", insert: None, is_snippet: false },
        CompItem { label: "matmul", kind: 3, detail: "matmul(A, B) -> Tensor<[M, N], T>", doc: "Zero-heap matrix multiply with compile-time `[M, K] * [K, N]` check `[E0312]`.", insert: None, is_snippet: false },
        CompItem { label: "sha256Hex", kind: 3, detail: "sha256Hex(input: str) -> str", doc: "FIPS 180-4 SHA-256 hex digest (`std.crypto`).", insert: None, is_snippet: false },
        CompItem { label: "chachaSealStr", kind: 3, detail: "chachaSealStr(key: str, nonce: str, plaintext: str) -> str", doc: "RFC 8439 ChaCha20-Poly1305 AEAD seal (`std.crypto`).", insert: None, is_snippet: false },
        CompItem { label: "x25519SharedHex", kind: 3, detail: "x25519SharedHex(skHex: str, pkHex: str) -> str", doc: "RFC 7748 Curve25519 ECDH shared secret (`std.crypto`).", insert: None, is_snippet: false },
        CompItem { label: "signJwtHs256", kind: 3, detail: "signJwtHs256(hdr: str, payload: str, secret key: str) -> str", doc: "Sign RFC 7519 JWT with HMAC-SHA256 (`std.net.auth`).", insert: None, is_snippet: false },
        CompItem { label: "verifyBearerToken", kind: 3, detail: "verifyBearerToken(token: str, secret key: str) -> i64", doc: "Verify RFC 7519 JWT HS256 signature in constant time.", insert: None, is_snippet: false },
        CompItem { label: "assertEq", kind: 3, detail: "assertEq(actual, expected)", doc: "Assert equality inside native `test` blocks or tasks.", insert: Some("assertEq(${1:actual}, ${2:expected})"), is_snippet: true },
        CompItem { label: "test (Unit Test)", kind: 15, detail: "test block template", doc: "Declare a native unit test executed by `mulk test`.", insert: Some("test \"${1:test name}\" allow: [] {\n    assertEq(${2:1}, ${3:1})\n}"), is_snippet: true },
        CompItem { label: "task (Zero-Heap)", kind: 15, detail: "task template", doc: "Declare an entrypoint or periodic hard real-time task.", insert: Some("task ${1:main}\n    memory: noHeap\n    allow: [${2:console}]\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "task (Real-Time 500us)", kind: 15, detail: "@realtime task template", doc: "2 kHz WCET-checked task (`every: 500.us`, `memory: noHeap`).", insert: Some("task ${1:controlLoop}\n    every: ${2:500.us}\n    memory: noHeap\n    allow: [${3:canBus, console}]\n{\n    $0\n}"), is_snippet: true },
        CompItem { label: "func", kind: 15, detail: "func template", doc: "Pure-by-default function declaration.", insert: Some("func ${1:name}(${2:x: i64}) -> ${3:i64}\n    memory: noHeap\n    allow: []\n{\n    return ${4:x}\n}"), is_snippet: true },
        CompItem { label: "@abi(stable) func", kind: 15, detail: "Stable C ABI export function", doc: "Export symbol with versioned C ABI (`__attribute__((visibility(\"default\")))`).", insert: Some("@abi(stable)\nfunc ${1:exportedFn}(${2:a: i64}) -> ${3:i64}\n    memory: noHeap\n    allow: []\n{\n    return ${4:a}\n}"), is_snippet: true },
        CompItem { label: "table record", kind: 15, detail: "mulk.db ORM table template", doc: "Define a multi-tenant SQL table backed by `mulk.db` & `Muid<T>`.", insert: Some("@tenantScoped(\"${1:orgId}\")\ntable record ${2:Orders} {\n    @key id: Muid<${2:Orders}>\n    ${1:orgId}: Uuid\n    @version rev: u64 = 1\n}"), is_snippet: true },
        CompItem { label: "@systemAdmin func", kind: 15, detail: "Cross-tenant admin query", doc: "Exempt an explicit admin query from `[E0602]` `@tenantScoped` enforcement.", insert: Some("@systemAdmin\nfunc ${1:auditAll}(conn: i64) -> i64\n    memory: noHeap\n    allow: [db, fs]\n{\n    return conn.from(${2:Orders}).count()\n}"), is_snippet: true },
        CompItem { label: "record", kind: 15, detail: "record schema template", doc: "Define a stack/schema record with limits & secrets.", insert: Some("record ${1:Request} {\n    ${2:id}: ${3:Uuid}\n    ${4:port}: Port\n}"), is_snippet: true },
    ];
    for c in std_fns {
        push_comp_json(&mut items, c.label, c.kind, c.detail, c.doc, c.insert, c.is_snippet);
    }

    for kw in [
        "module", "import", "let", "var", "read", "edit", "take", "secret", "every",
        "memory", "allow", "requires", "ensures", "throws", "or", "fail", "if", "else",
        "match", "for", "in", "while", "break", "continue", "test", "return", "send",
        "to", "table", "trait", "impl", "parallel", "race", "within", "supervise", "encrypt",
        "route", "endpoint", "durable", "Muid", "Uuid", "with", "on", "true", "false",
    ] {
        push_comp_json(&mut items, kw, 14, "keyword", "Mulk language keyword", None, false);
    }

    format!("{{\"isIncomplete\":false,\"items\":[{}]}}", items.join(","))
}

pub fn handle_hover(doc: &DocState, line0: usize, char0: usize) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty() {
        return "null".to_string();
    }

    let md = lookup_ast_hover(&doc.module, &word)
        .or_else(|| {
            doc.imported
                .iter()
                .find_map(|(_, imp)| lookup_ast_hover(imp, &word))
        })
        .or_else(|| builtin_hover_doc(&word).map(str::to_string));
    match md {
        Some(content) => format!(
            "{{\"contents\":{{\"kind\":\"markdown\",\"value\":\"{}\"}}}}",
            json_escape(&content)
        ),
        None => "null".to_string(),
    }
}

fn format_func_doc(f: &FuncDecl) -> String {
    let ps: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            format!(
                "{}{}{}: {}",
                p.mode.map(|m| match m {
                    mulk_ast::OwnershipMode::Read => "read ",
                    mulk_ast::OwnershipMode::Edit => "edit ",
                    mulk_ast::OwnershipMode::Take => "take ",
                }).unwrap_or(""),
                if p.is_secret { "secret " } else { "" },
                p.name,
                format_type(&p.ty)
            )
        })
        .collect();
    let ret = f.return_type.as_ref().map(format_type).unwrap_or_else(|| "void".to_string());
    let caps = f.allow.as_ref().map(|a| a.join(", ")).unwrap_or_else(|| "".to_string());
    format!(
        "```mulk\n{}func {}({}) -> {}\n```\n* **memory:** `{}` · **allow:** `[{}]`",
        if f.abi_stable { "@abi(stable)\n" } else { "" },
        f.name,
        ps.join(", "),
        ret,
        f.memory.as_deref().unwrap_or("default"),
        caps
    )
}

fn format_task_doc(t: &TaskDecl) -> String {
    let caps = t.allow.as_ref().map(|a| a.join(", ")).unwrap_or_else(|| "".to_string());
    format!(
        "```mulk\ntask {}\n```\n* **memory:** `{}` · **allow:** `[{}]` · **realtime:** `{}`",
        t.name,
        t.memory.as_deref().unwrap_or("default"),
        caps,
        t.every.is_some()
    )
}

fn format_record_doc(r: &RecordDecl) -> String {
    let fs: Vec<String> = r
        .fields
        .iter()
        .map(|f| {
            format!(
                "  {}: {}{}",
                f.name,
                if f.is_secret { "secret " } else { "" },
                format_type(&f.ty)
            )
        })
        .collect();
    format!("```mulk\nrecord {} {{\n{}\n}}\n```", r.name, fs.join("\n"))
}

fn format_enum_doc(e: &EnumDecl) -> String {
    let vs: Vec<String> = e.variants.iter().map(|v| format!("  {}", v.name)).collect();
    format!("```mulk\nenum {} {{\n{}\n}}\n```", e.name, vs.join("\n"))
}

fn format_trait_doc(tr: &TraitDecl) -> String {
    let ms: Vec<String> = tr.methods.iter().map(|m| format!("  func {}(...)", m.name)).collect();
    format!("```mulk\ntrait {} {{\n{}\n}}\n```", tr.name, ms.join("\n"))
}

fn find_local_var_doc_in_block(block: &Block, name: &str) -> Option<String> {
    for st in &block.stmts {
        match st {
            Stmt::Let {
                name: vname,
                mutable,
                is_secret,
                ty,
                ..
            } if vname == name => {
                let kind = if *mutable { "var" } else { "let" };
                let sec = if *is_secret { "secret " } else { "" };
                let t = ty.as_ref().map(format_type).unwrap_or_else(|| "inferred".to_string());
                return Some(format!(
                    "```mulk\n{} {}{}: {}\n```\n{}",
                    kind,
                    sec,
                    vname,
                    t,
                    if *is_secret {
                        "**Zero-Trust Secret:** Taint-tracked (`[E0510]`); auto-redacted by `MulkDbg` and `mulk.schema`."
                    } else {
                        "Local stack binding."
                    }
                ));
            }
            Stmt::If { then_block, else_block, .. } | Stmt::IfLet { then_block, else_block, .. } => {
                if let Some(d) = find_local_var_doc_in_block(then_block, name) {
                    return Some(d);
                }
                if let Some(eb) = else_block {
                    if let Some(d) = find_local_var_doc_in_block(eb, name) {
                        return Some(d);
                    }
                }
            }
            Stmt::For { var, body, .. } => {
                if var == name {
                    return Some(format!("```mulk\nfor {} in ...\n```\nBounded loop index variable.", var));
                }
                if let Some(d) = find_local_var_doc_in_block(body, name) {
                    return Some(d);
                }
            }
            Stmt::Structured { body, .. } | Stmt::Block(body) => {
                if let Some(d) = find_local_var_doc_in_block(body, name) {
                    return Some(d);
                }
            }
            _ => {}
        }
    }
    None
}

fn lookup_ast_hover(module: &Module, word: &str) -> Option<String> {
    for item in &module.items {
        match item {
            Item::Func(f) if f.name == word => return Some(format_func_doc(f)),
            Item::Func(f) => {
                for p in &f.params {
                    if p.name == word {
                        return Some(format!(
                            "Parameter `{}`: `{}{}`",
                            p.name,
                            if p.is_secret { "secret " } else { "" },
                            format_type(&p.ty)
                        ));
                    }
                }
                if let Some(d) = find_local_var_doc_in_block(&f.body, word) {
                    return Some(d);
                }
            }
            Item::Task(t) if t.name == word => return Some(format_task_doc(t)),
            Item::Task(t) => {
                if let Some(d) = find_local_var_doc_in_block(&t.body, word) {
                    return Some(d);
                }
            }
            Item::Record(r) if r.name == word => return Some(format_record_doc(r)),
            Item::Enum(e) if e.name == word => return Some(format_enum_doc(e)),
            Item::Trait(tr) if tr.name == word => return Some(format_trait_doc(tr)),
            Item::Test(t) => {
                if t.name == word {
                    return Some(format!("Native test `{}`", t.name));
                }
                if let Some(d) = find_local_var_doc_in_block(&t.body, word) {
                    return Some(d);
                }
            }
            Item::Route(rt) => {
                if let Some(d) = find_local_var_doc_in_block(&rt.body, word) {
                    return Some(d);
                }
            }
            _ => {}
        }
    }
    None
}

fn builtin_hover_doc(word: &str) -> Option<&'static str> {
    match word {
        "allow" => Some("**Zero-Trust Capability Declaration (`[E0501]`)**\n\nExplicitly authorizes a `task` or `func` to access capabilities like `console`, `fs`, `env`, `net`, `canBus`, `npu0`, or `radio`."),
        "noHeap" => Some("**Zero-Heap Memory Policy (`[E0401]`)**\n\nGuarantees zero `malloc`/`calloc`/`free` calls and deterministic O(1) stack/arena allocation."),
        "every" => Some("**Hard Real-Time Periodic Deadline (`[E0401]`–`[E0407]`)**\n\nEnforces bounded loops, zero recursion, zero blocking locks, and compiler-verified worst-case execution time (WCET)."),
        "secret" => Some("**Constant-Time Secret Taint (`[E0510]`)**\n\nPrevents unencrypted output sinks (`send`/`log`) and forbids secret-dependent branches or table lookups unless using constant-time `ctSelect` / `CMOV`."),
        "ctSelect" => Some("**Hardware Constant-Time Selection**\n\nLowers to branchless ARM64 `CSEL` / x86_64 `CMOVNE`; safe for `secret` conditions."),
        "loadDotEnv" => Some("**`std.core.env.loadDotEnv(path: str) -> i64`**\n\nLoads `KEY=VALUE` pairs from `.env` into process environment (existing OS vars take precedence; requires `allow: [fs, env]`)."),
        "check" => Some("**`mulk.schema.check(Record, json|form|env|wire: src) -> bool`**\n\nZero-heap compile-time boundary validator supporting JSON, URL Form, `.env`, and `MWIR:` wire frames."),
        "parse" => Some("**`mulk.schema.parse(Record, json|form|env: src) -> Record`**\n\nZero-allocation boundary parser returning a validated `record` instance."),
        "toOpenApiSchema" => Some("**`mulk.schema.toOpenApiSchema(Record) -> str`**\n\nGenerates a static OpenAPI 3.1 schema document at compile time."),
        "matmul" => Some("**`matmul(A: Tensor<[M,K], T>, B: Tensor<[K,N], T>)`**\n\nZero-heap tensor matrix multiplication verified statically (`[E0312]`)."),
        "StaticArena" => Some("**`StaticArena<N>`**\n\nFixed-byte stack scratchpad allocator with `.alloc(bytes)`, `.remaining()`, and `.reset()`."),
        "@abi" => Some("**`@abi(stable)`**\n\nExports a function using Mulk's versioned stable C ABI with `__attribute__((visibility(\"default\")))`."),
        "Muid" => Some("**Post-Quantum `MUID-256 PQ` (`std.id`)**\n\n256-bit stack-aligned (`_Alignas(32)`), monotonic Crockford Base32 ID (`<prefix>_<52 chars>`) with CRC-16-CCITT typo check & phantom entity isolation `Muid<Record>` (`[E0308]`)."),
        "muidNewFor" => Some("**`muidNewFor(Record) -> Muid<Record>`**\n\nGenerates a 256-bit PQ monotonic MUID prefixed by `<snake_record>_` and phantom-typed to `Record`."),
        "table" => Some("**`table record Name { ... }`**\n\nDeclares a compile-time verified SQL entity in `mulk.db` supporting `@key`, `@foreign`, `@tenantScoped`, `@encrypted(.aead)`, `@version`, `@outbox`, and `dbAutoMigrate`."),
        "@tenantScoped" => Some("**`@tenantScoped(\"col\")`**\n\nEnforces multi-tenant isolation (`[E0602]`): queries must call `.scoped(to: ...)` or filter by the tenant column unless annotated `@systemAdmin`."),
        "@systemAdmin" => Some("**`@systemAdmin`**\n\nExplicitly marks a task or function as authorized for cross-tenant administration without `@tenantScoped` filtering."),
        "test" => Some("**`test \"name\" allow: [...] { ... }`**\n\nNative compile-and-run unit test executed in parallel by `mulk test`."),
        "assert" | "assertEq" => Some("**`assert(cond)` / `assertEq(actual, expected)`**\n\nZero-heap runtime verification assertions inside native `test` suites or tasks."),
        "route" | "endpoint" | "durable" => Some("**`mulk.web` Endpoint Declaration (`[E0701]`–`[E0702]`)**\n\nZero-GC capability-scoped HTTP/3 + MCP + A2A endpoint (`expose:`, `crypto:`, `within:`, `allow:`)."),
        "expose" => Some("**`expose: [.http, .mcpTool, .a2aAgent]`**\n\nProjects a route as OpenAPI 3.1 (`mulk web openapi`), MCP tool schema (`mulk web mcp`), or A2A Agent Card (`mulk web a2a`)."),
        "db" => Some("**`mulk.db` Capability (`db` / `db.only(tables: [...])`)**\n\nAuthorizes compile-time verified SQLite3 (`libsqlite3`), PG Wire v3, and Apache Arrow queries."),
        "sql" => Some("**`sql(conn, \"... \\(var) ...\") -> i64`**\n\nCompile-time verified SQL lowered cleanly to `?1, ?2` binary prepared statement binds (`[E0601]`)."),
        "dbAutoMigrate" => Some("**`dbAutoMigrate(conn, TableRecord) -> i64`**\n\nExecutes `CREATE TABLE IF NOT EXISTS ... CHECK ... FOREIGN KEY` and index DDL cleanly on SQLite3."),
        "dbInsertRecord" => Some("**`dbInsertRecord(conn, row) -> i64`**\n\nExecutes zero-injection prepared `INSERT INTO ... VALUES (?1, ...)` enforcing real FK & CHECK constraints."),
        "scoped" => Some("**`.scoped(to: tenantId)`**\n\nAttaches `@tenantScoped` WHERE isolation (`[E0602]`) to fluent `mulk.db` queries."),
        "from" | "join" | "select" | "whereIf" | "orderBy" | "limit" | "first" | "count" | "all" => Some("**`mulk.db` Fluent Query Builder Method**\n\nZero-heap stack-buffered SQL query builder checked offline (`[E0601]`–`[E0605]`) and lowered to `sqlite3_prepare_v2`."),
        "@key" => Some("**`@key`**\n\nMarks primary key column in `table record` (`PRIMARY KEY`)."),
        "@primaryKey" => Some("**`@primaryKey(col1, col2)`**\n\nDefines a composite primary key constraint on `table record`."),
        "@foreign" => Some("**`@foreign(Parent.id, onDelete: .restrict|.cascade|.setNull)`**\n\nDeclares a compile-time & runtime enforced SQL foreign key (plus phantom `Muid<Parent>` check)."),
        "@encrypted" => Some("**`@encrypted(.aead)`**\n\nEnforces ChaCha20-Poly1305 encrypted column semantics and automatic `[E0510]` secret tainting on reads."),
        "@version" => Some("**`@version rev: u64 = 1`**\n\nOptimistic concurrency revision column (returns `-2` on conflict)."),
        "@outbox" => Some("**`@outbox`**\n\nGenerates local edge WAL `_mulk_outbox` sync table automatically alongside the `table record`."),
        "@idempotent" => Some("**`@idempotent`**\n\nAuthorizes safe mutating requests over QUIC 0-RTT (`[E0702]`) and durable step replay."),
        "muidNew" | "muidNewTyped" | "muidNewUuidV7" | "muidFrom" | "muidMask" | "muidUnmask" | "muidIsValid" | "muidTimestampMs" => Some("**`std.id` Post-Quantum `MUID-256 PQ` / `MUID-128s`**\n\nZero-heap 256-bit ChaCha20 + atomic nanosecond monotonic Crockford Base32 IDs with CRC-16 check, SHA-256 content addressing & keyed blinding."),
        "webRegisterRoute" | "webTestRequest" | "webDurableStep" | "webActorSend" | "webScittReceipt" | "webMoqPublish" => Some("**`mulk.web` 7-Layer Continuum Runtime**\n\nZero-heap 64 KiB arena HTTP parser, H2 bomb shield, 7 strict security headers, durable WAL steps, virtual actors, SCITT receipts & MOQT framing."),
        "webWsAcceptKey" | "webWsHandshake" | "webWsVerifyHandshake" | "webWsEncodeFrameHex" | "webWsBuildCloseHex" | "webWsDecodeFrameHex" | "webWsChannelOpen" | "webWsSendText" | "webWsRecvText" | "webWsPing" | "webWsPongCount" | "webWsClose" | "webWsListenLocal" | "webWsBoundPort" | "webWsAcceptClient" | "webWsConnectLocal" | "webWsCloseListener" => Some("**`mulk.web` Native RFC 6455 WebSocket**\n\nZero-heap FIPS 180-4 SHA-1 `Sec-WebSocket-Accept` handshake, binary frame XOR masking/unmasking (`0x1`/`0x2`/`0x8`/`0x9`/`0xA`), and live POSIX TCP loopback channels."),
        "webSseHeaders" | "webSseFormatEvent" | "webSseStreamOpen" | "webSsePublish" | "webSseStreamCount" | "webSsePollSince" | "webSseServeOnce" | "webSseFetchLocal" | "webSseStreamClose" => Some("**`mulk.web` Native Server-Sent Events (`SSE`)**\n\nZero-heap `text/event-stream` response headers, multiline `data:` framing, monotonic ring replay buffer (`Last-Event-ID`), and live POSIX TCP streaming."),
        _ => None,
    }
}

pub fn handle_definition(doc: &DocState, line0: usize, char0: usize) -> String {
    let word = word_at_position(&doc.text, line0, char0);
    if word.is_empty() {
        return "null".to_string();
    }
    if let Some(span) = find_definition_span(&doc.module, &word) {
        return format!(
            "{{\"uri\":\"{}\",\"range\":{}}}",
            json_escape(&doc.uri),
            span_to_range_json(span)
        );
    }
    for (imp_uri, imp_mod) in &doc.imported {
        if let Some(span) = find_definition_span(imp_mod, &word) {
            return format!(
                "{{\"uri\":\"{}\",\"range\":{}}}",
                json_escape(imp_uri),
                span_to_range_json(span)
            );
        }
    }
    "null".to_string()
}

fn find_var_span_in_block(block: &Block, word: &str) -> Option<Span> {
    for st in &block.stmts {
        match st {
            Stmt::Let { name, span, .. } if name == word => return Some(*span),
            Stmt::If { then_block, else_block, .. } | Stmt::IfLet { then_block, else_block, .. } => {
                if let Some(s) = find_var_span_in_block(then_block, word) {
                    return Some(s);
                }
                if let Some(eb) = else_block {
                    if let Some(s) = find_var_span_in_block(eb, word) {
                        return Some(s);
                    }
                }
            }
            Stmt::For { body, .. } | Stmt::Structured { body, .. } | Stmt::Block(body) => {
                if let Some(s) = find_var_span_in_block(body, word) {
                    return Some(s);
                }
            }
            _ => {}
        }
    }
    None
}

fn find_definition_span(module: &Module, word: &str) -> Option<Span> {
    for item in &module.items {
        match item {
            Item::Func(f) => {
                if f.name == word {
                    return Some(f.span);
                }
                for p in &f.params {
                    if p.name == word {
                        return Some(p.span);
                    }
                }
                if let Some(s) = find_var_span_in_block(&f.body, word) {
                    return Some(s);
                }
            }
            Item::Task(t) => {
                if t.name == word {
                    return Some(t.span);
                }
                if let Some(s) = find_var_span_in_block(&t.body, word) {
                    return Some(s);
                }
            }
            Item::Record(r) if r.name == word => return Some(r.span),
            Item::Enum(e) if e.name == word => return Some(e.span),
            Item::Trait(tr) if tr.name == word => return Some(tr.span),
            Item::Test(t) => {
                if let Some(s) = find_var_span_in_block(&t.body, word) {
                    return Some(s);
                }
            }
            Item::Route(rt) => {
                if let Some(s) = find_var_span_in_block(&rt.body, word) {
                    return Some(s);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn handle_document_symbols(doc: &DocState) -> String {
    let mut syms = Vec::new();
    for item in &doc.module.items {
        match item {
            Item::Task(t) => {
                let r = span_to_range_json(t.span);
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"task ({})\",\"kind\":12,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&t.name),
                    json_escape(t.memory.as_deref().unwrap_or("default")),
                    r,
                    r
                ));
            }
            Item::Func(f) => {
                let r = span_to_range_json(f.span);
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"func\",\"kind\":12,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&f.name),
                    r,
                    r
                ));
            }
            Item::Record(rec) => {
                let r = span_to_range_json(rec.span);
                let children: Vec<String> = rec
                    .fields
                    .iter()
                    .map(|fld| {
                        let fr = span_to_range_json(fld.span);
                        format!(
                            "{{\"name\":\"{}\",\"detail\":\"{}\",\"kind\":8,\"range\":{},\"selectionRange\":{}}}",
                            json_escape(&fld.name),
                            json_escape(&format_type(&fld.ty)),
                            fr,
                            fr
                        )
                    })
                    .collect();
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"record\",\"kind\":23,\"range\":{},\"selectionRange\":{},\"children\":[{}]}}",
                    json_escape(&rec.name),
                    r,
                    r,
                    children.join(",")
                ));
            }
            Item::Enum(e) => {
                let r = span_to_range_json(e.span);
                let children: Vec<String> = e
                    .variants
                    .iter()
                    .map(|v| {
                        let vr = span_to_range_json(v.span);
                        format!(
                            "{{\"name\":\"{}\",\"kind\":22,\"range\":{},\"selectionRange\":{}}}",
                            json_escape(&v.name),
                            vr,
                            vr
                        )
                    })
                    .collect();
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"enum\",\"kind\":10,\"range\":{},\"selectionRange\":{},\"children\":[{}]}}",
                    json_escape(&e.name),
                    r,
                    r,
                    children.join(",")
                ));
            }
            Item::Trait(tr) => {
                let r = span_to_range_json(tr.span);
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"trait\",\"kind\":11,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&tr.name),
                    r,
                    r
                ));
            }
            Item::Impl(im) => {
                let r = span_to_range_json(im.span);
                let name = im
                    .trait_name
                    .as_ref()
                    .map(|tn| format!("{} for {}", tn, format_type(&im.target)))
                    .unwrap_or_else(|| format_type(&im.target));
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"impl\",\"kind\":5,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&name),
                    r,
                    r
                ));
            }
            Item::Test(t) => {
                let r = span_to_range_json(t.span);
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"test\",\"kind\":12,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&t.name),
                    r,
                    r
                ));
            }
            Item::Route(rt) => {
                let r = span_to_range_json(rt.span);
                let label = format!("{} {}", rt.method, rt.path);
                syms.push(format!(
                    "{{\"name\":\"{}\",\"detail\":\"route\",\"kind\":12,\"range\":{},\"selectionRange\":{}}}",
                    json_escape(&label),
                    r,
                    r
                ));
            }
        }
    }
    format!("[{}]", syms.join(","))
}

pub fn handle_formatting(doc: &DocState) -> String {
    let sf = SourceFile::new(0, &doc.uri, &doc.text);
    let formatted = format_module(&sf, &doc.module);
    if formatted == doc.text {
        return "[]".to_string();
    }
    let line_count = doc.text.lines().count();
    let end_line = if doc.text.ends_with('\n') { line_count } else { line_count.saturating_sub(1) };
    let last_col = doc.text.lines().last().map(|l| l.chars().count()).unwrap_or(0);
    format!(
        "[{{\"range\":{{\"start\":{{\"line\":0,\"character\":0}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\"{}\"}}]",
        end_line.max(line_count),
        last_col,
        json_escape(&formatted)
    )
}

pub fn handle_code_actions(doc: &DocState) -> String {
    let mut actions = Vec::new();
    for d in &doc.diags {
        if d.severity == Severity::Error && d.code == "E0501" {
            if let Some(cap_start) = d.message.rfind("undeclared capability `") {
                let rest = &d.message[cap_start + "undeclared capability `".len()..];
                if let Some(cap) = rest.split('`').next() {
                    // Find an `allow: [...]` line in the source to extend cleanly
                    for (line_idx, line) in doc.text.lines().enumerate() {
                        if let Some(bracket_pos) = line.find("allow: [") {
                            let after = &line[bracket_pos + "allow: [".len()..];
                            if let Some(close_rel) = after.find(']') {
                                let insert_col = bracket_pos + "allow: [".len() + close_rel;
                                let existing = after[..close_rel].trim();
                                let new_txt = if existing.is_empty() {
                                    cap.to_string()
                                } else {
                                    format!(", {}", cap)
                                };
                                actions.push(format!(
                                    "{{\"title\":\"Quick Fix: Add `{}` to `allow: [...]`\",\"kind\":\"quickfix\",\"edit\":{{\"changes\":{{\"{}\":[{{\"range\":{{\"start\":{{\"line\":{},\"character\":{}}},\"end\":{{\"line\":{},\"character\":{}}}}},\"newText\":\"{}\"}}]}}}}}}",
                                    json_escape(cap),
                                    json_escape(&doc.uri),
                                    line_idx,
                                    insert_col,
                                    line_idx,
                                    insert_col,
                                    json_escape(&new_txt)
                                ));
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    format!("[{}]", actions.join(","))
}
