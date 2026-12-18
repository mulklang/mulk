use std::collections::HashSet;

use mulk_ast::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencySpec {
    pub name: String,
    pub from: String,
    pub version: String,
    pub allow: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub package_name: String,
    pub edition: String,
    pub allow_build_scripts: bool,
    pub require_signed_packages: bool,
    pub strict_wcet: bool,
    pub forbid_heap_alloc: bool,
    pub dependencies: Vec<DependencySpec>,
}

pub const SUPPORTED_EDITIONS: &[&str] = &["2027", "2028"];

pub fn is_supported_edition(edition: &str) -> bool {
    if SUPPORTED_EDITIONS.contains(&edition) {
        return true;
    }
    edition.len() == 4
        && edition.chars().all(|c| c.is_ascii_digit())
        && edition >= "2027"
}

pub fn parse_manifest(src: &str) -> Result<Manifest, String> {
    let mut section = String::new();
    let mut package_name = String::new();
    let mut edition = "2027".to_string();
    let mut allow_build_scripts = false;
    let mut require_signed_packages = true;
    let mut strict_wcet = false;
    let mut forbid_heap_alloc = false;
    let mut dependencies = Vec::new();

    for (line_idx, raw_line) in src.lines().enumerate() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(format!("Mulk.toml:{}: expected `key = value`", line_idx + 1));
        };
        let key = k.trim();
        let val = v.trim();

        match section.as_str() {
            "package" => match key {
                "name" => package_name = strip_quotes(val),
                "edition" => {
                    let ed = strip_quotes(val);
                    if !is_supported_edition(&ed) {
                        return Err(format!(
                            "Mulk.toml:{}: unsupported edition `{}` (supported editions: 2027 onward, e.g. {})",
                            line_idx + 1,
                            ed,
                            SUPPORTED_EDITIONS.join(", ")
                        ));
                    }
                    edition = ed;
                }
                _ => {}
            },
            "security" => match key {
                "allowBuildScripts" => allow_build_scripts = val == "true",
                "requireSignedPackages" => require_signed_packages = val == "true",
                _ => {}
            },
            "realtime" => match key {
                "strictWcet" => strict_wcet = val == "true",
                "forbidHeapAlloc" => forbid_heap_alloc = val == "true",
                _ => {}
            },
            "dependencies" => {
                let dep = parse_dep_inline(key, val)
                    .map_err(|e| format!("Mulk.toml:{}: {}", line_idx + 1, e))?;
                dependencies.push(dep);
            }
            _ => {}
        }
    }

    Ok(Manifest {
        package_name,
        edition,
        allow_build_scripts,
        require_signed_packages,
        strict_wcet,
        forbid_heap_alloc,
        dependencies,
    })
}

fn parse_dep_inline(name: &str, val: &str) -> Result<DependencySpec, String> {
    let trimmed = val.trim();
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return Ok(DependencySpec {
            name: name.to_string(),
            from: String::new(),
            version: strip_quotes(trimmed),
            allow: Vec::new(), // pure by default
        });
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let mut from = String::new();
    let mut version = String::new();
    let mut allow = Vec::new();

    // Split top-level commas (not inside `[...]`)
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in inner.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(inner[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start < inner.len() {
        parts.push(inner[start..].trim());
    }

    for part in parts {
        if part.is_empty() {
            continue;
        }
        let Some((k, v)) = part.split_once('=') else {
            return Err(format!("invalid dependency field `{}`", part));
        };
        match k.trim() {
            "from" => from = strip_quotes(v.trim()),
            "version" => version = strip_quotes(v.trim()),
            "allow" => allow = parse_string_list(v.trim())?,
            _ => {}
        }
    }

    Ok(DependencySpec {
        name: name.to_string(),
        from,
        version,
        allow,
    })
}

fn parse_string_list(val: &str) -> Result<Vec<String>, String> {
    let t = val.trim();
    if !t.starts_with('[') || !t.ends_with(']') {
        return Err(format!("expected `[...]` list for `allow`, found `{}`", val));
    }
    let inner = t[1..t.len() - 1].trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    Ok(inner
        .split(',')
        .map(|item| strip_quotes(item.trim()))
        .filter(|s| !s.is_empty())
        .collect())
}

fn strip_quotes(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')) {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

/// Enforces that a dependency module only requests capabilities within `dep.allow`.
pub fn check_dependency_policy(dep: &DependencySpec, module: &Module, diags: &mut Vec<Diagnostic>) {
    let allowed: HashSet<&str> = dep.allow.iter().map(|s| s.as_str()).collect();
    let mut check_item = |kind: &str, name: &str, item_allow: &[String], span: mulk_ast::Span| {
        for cap in item_allow {
            if !allowed.contains(cap.as_str()) {
                diags.push(
                    Diagnostic::error(
                        "E0502",
                        format!(
                            "dependency `{}` ({} `{}`) requests capability `{}` not granted by `Mulk.toml` (`allow = [{}]`)",
                            dep.name,
                            kind,
                            name,
                            cap,
                            dep.allow.join(", ")
                        ),
                        span,
                    )
                    .with_hint(format!(
                        "keep `{}` pure (`allow = []`) or explicitly grant `{}` in `Mulk.toml`",
                        dep.name, cap
                    )),
                );
            }
        }
    };
    for item in &module.items {
        match item {
            Item::Task(t) => {
                check_item("task", t.name.as_str(), t.allow.as_deref().unwrap_or(&[]), t.span);
            }
            Item::Func(f) => {
                check_item("func", f.name.as_str(), f.allow.as_deref().unwrap_or(&[]), f.span);
            }
            Item::Impl(im) => {
                for m in &im.methods {
                    let full_name = format!("{}.{}", im.target.name, m.name);
                    check_item("method", &full_name, m.allow.as_deref().unwrap_or(&[]), m.span);
                }
            }
            Item::Route(rt) => {
                check_item("route", rt.path.as_str(), rt.allow.as_deref().unwrap_or(&[]), rt.span);
            }
            Item::Test(t) => {
                check_item("test", t.name.as_str(), t.allow.as_deref().unwrap_or(&[]), t.span);
            }
            _ => {}
        }
    }
}

/// Computes canonical lowercase hex SHA-256 (FIPS 180-4).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{:08x}", word));
    }
    hex
}

pub fn dep_policy_sha256(dep: &DependencySpec) -> String {
    let canonical = format!(
        "name={};from={};version={};allow=[{}]",
        dep.name,
        dep.from,
        dep.version,
        dep.allow.join(",")
    );
    sha256_hex(canonical.as_bytes())
}

pub fn render_lockfile(manifest_src: &str, mf: &Manifest) -> String {
    let mut out = String::new();
    out.push_str("# Generated by `mulk approve --lock` — Zero-Trust Lockfile\n");
    out.push_str("version = 1\n");
    out.push_str(&format!(
        "manifest_sha256 = \"{}\"\n",
        sha256_hex(manifest_src.as_bytes())
    ));
    for dep in &mf.dependencies {
        out.push('\n');
        out.push_str("[[package]]\n");
        out.push_str(&format!("name = \"{}\"\n", dep.name));
        out.push_str(&format!("from = \"{}\"\n", dep.from));
        out.push_str(&format!("version = \"{}\"\n", dep.version));
        let allow_list = dep
            .allow
            .iter()
            .map(|c| format!("\"{}\"", c))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("allow = [{}]\n", allow_list));
        out.push_str(&format!("policy_sha256 = \"{}\"\n", dep_policy_sha256(dep)));
    }
    out
}

pub fn verify_lockfile(manifest_src: &str, mf: &Manifest, lock_src: &str) -> Result<(), String> {
    let expected = render_lockfile(manifest_src, mf);
    if lock_src.trim() == expected.trim() {
        Ok(())
    } else {
        Err("E0503: `Mulk.lock` is out of date or failed SHA-256 verification; run `mulk approve --lock` after reviewing `Mulk.toml`".to_string())
    }
}

pub fn render_release_provenance(
    binary_bytes: &[u8],
    sbom_bytes: &[u8],
    audit_bytes: &[u8],
) -> String {
    render_signed_release_provenance(binary_bytes, sbom_bytes, audit_bytes, None)
}

pub fn render_signed_release_provenance(
    binary_bytes: &[u8],
    sbom_bytes: &[u8],
    audit_bytes: &[u8],
    signing_seed: Option<&[u8; 32]>,
) -> String {
    let bin_hash = sha256_hex(binary_bytes);
    let sbom_hash = sha256_hex(sbom_bytes);
    let audit_hash = sha256_hex(audit_bytes);
    let bundle_digest = sha256_hex(format!("{}:{}:{}", bin_hash, sbom_hash, audit_hash).as_bytes());

    if let Some(seed) = signing_seed {
        let pk = crate::ed25519::public_key_from_seed(seed);
        let sig = crate::ed25519::sign(seed, bundle_digest.as_bytes());
        format!(
            r#"{{
  "format": "mulk-provenance-v1",
  "algorithm": "sha256+ed25519",
  "binary_sha256": "{}",
  "sbom_sha256": "{}",
  "audit_sha256": "{}",
  "bundle_sha256": "{}",
  "ed25519_pubkey": "{}",
  "ed25519_sig": "{}"
}}
"#,
            bin_hash,
            sbom_hash,
            audit_hash,
            bundle_digest,
            crate::ed25519::to_hex(&pk),
            crate::ed25519::to_hex(&sig)
        )
    } else {
        format!(
            r#"{{
  "format": "mulk-provenance-v1",
  "algorithm": "sha256",
  "binary_sha256": "{}",
  "sbom_sha256": "{}",
  "audit_sha256": "{}",
  "bundle_sha256": "{}"
}}
"#,
            bin_hash, sbom_hash, audit_hash, bundle_digest
        )
    }
}

pub fn verify_release_provenance(
    binary_bytes: &[u8],
    sbom_bytes: &[u8],
    audit_bytes: &[u8],
    provenance_src: &str,
) -> Result<(), String> {
    verify_release_provenance_with_key(binary_bytes, sbom_bytes, audit_bytes, provenance_src, None)
}

pub fn verify_release_provenance_with_key(
    binary_bytes: &[u8],
    sbom_bytes: &[u8],
    audit_bytes: &[u8],
    provenance_src: &str,
    expected_pubkey: Option<&[u8; 32]>,
) -> Result<(), String> {
    let bin_hash = sha256_hex(binary_bytes);
    let sbom_hash = sha256_hex(sbom_bytes);
    let audit_hash = sha256_hex(audit_bytes);
    let bundle_digest = sha256_hex(format!("{}:{}:{}", bin_hash, sbom_hash, audit_hash).as_bytes());

    let p_bin = extract_json_field(provenance_src, "binary_sha256")
        .ok_or_else(|| "E0504: missing `binary_sha256` in provenance".to_string())?;
    let p_sbom = extract_json_field(provenance_src, "sbom_sha256")
        .ok_or_else(|| "E0504: missing `sbom_sha256` in provenance".to_string())?;
    let p_audit = extract_json_field(provenance_src, "audit_sha256")
        .ok_or_else(|| "E0504: missing `audit_sha256` in provenance".to_string())?;
    let p_bundle = extract_json_field(provenance_src, "bundle_sha256")
        .ok_or_else(|| "E0504: missing `bundle_sha256` in provenance".to_string())?;

    if p_bin != bin_hash || p_sbom != sbom_hash || p_audit != audit_hash || p_bundle != bundle_digest {
        return Err("E0504: release provenance SHA-256 mismatch (binary, SBOM, or audit modified)".to_string());
    }

    if let (Some(pk_hex), Some(sig_hex)) = (
        extract_json_field(provenance_src, "ed25519_pubkey"),
        extract_json_field(provenance_src, "ed25519_sig"),
    ) {
        let pk_vec = crate::ed25519::from_hex(&pk_hex)
            .ok_or_else(|| "E0504: malformed `ed25519_pubkey` hex".to_string())?;
        let sig_vec = crate::ed25519::from_hex(&sig_hex)
            .ok_or_else(|| "E0504: malformed `ed25519_sig` hex".to_string())?;
        let pk: [u8; 32] = pk_vec
            .try_into()
            .map_err(|_| "E0504: invalid Ed25519 public key length".to_string())?;
        let sig: [u8; 64] = sig_vec
            .try_into()
            .map_err(|_| "E0504: invalid Ed25519 signature length".to_string())?;

        if let Some(exp_pk) = expected_pubkey {
            if &pk != exp_pk {
                return Err("E0504: Ed25519 signer public key does not match `--pub-key`".to_string());
            }
        }
        if !crate::ed25519::verify(&pk, bundle_digest.as_bytes(), &sig) {
            return Err("E0504: Ed25519 release signature verification failed".to_string());
        }
    } else if expected_pubkey.is_some() {
        return Err("E0504: `--pub-key` provided, but provenance is unsigned".to_string());
    }

    Ok(())
}

fn extract_json_field(src: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let pos = src.find(&needle)?;
    let rest = src[pos + needle.len()..].trim_start();
    let after_colon = rest.strip_prefix(':')?.trim_start();
    let after_q = after_colon.strip_prefix('"')?;
    let end_q = after_q.find('"')?;
    Some(after_q[..end_q].to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MulkHubPackage {
    pub fq_name: &'static str,
    pub alias: &'static str,
    pub latest_version: &'static str,
    pub signed: bool,
    pub default_allow: &'static [&'static str],
    pub vex_cve: Option<&'static str>,
    pub vex_status: &'static str,
}

const MULKHUB_CATALOG: &[MulkHubPackage] = &[
    MulkHubPackage {
        fq_name: "org.mulk/json_fast",
        alias: "json_fast",
        latest_version: "1.0.0",
        signed: true,
        default_allow: &[],
        vex_cve: None,
        vex_status: "not_affected",
    },
    MulkHubPackage {
        fq_name: "org.mulk/canfd_ecat",
        alias: "canfd_ecat",
        latest_version: "1.2.0",
        signed: true,
        default_allow: &["canBus"],
        vex_cve: None,
        vex_status: "not_affected",
    },
    MulkHubPackage {
        fq_name: "org.mulk/pq_chacha",
        alias: "pq_chacha",
        latest_version: "2.0.1",
        signed: true,
        default_allow: &[],
        vex_cve: None,
        vex_status: "not_affected",
    },
    MulkHubPackage {
        fq_name: "org.mulk/legacy_xml_vuln",
        alias: "legacy_xml_vuln",
        latest_version: "0.9.1",
        signed: false,
        default_allow: &["net", "fs"],
        vex_cve: Some("CVE-2026-9001"),
        vex_status: "affected",
    },
];

pub fn lookup_mulkhub_package(spec: &str) -> Option<&'static MulkHubPackage> {
    MULKHUB_CATALOG
        .iter()
        .find(|p| p.fq_name == spec || p.alias == spec)
}

pub fn check_vex_advisory(pkg: &str, version: &str) -> Result<String, String> {
    if let Some(entry) = lookup_mulkhub_package(pkg) {
        if entry.vex_status == "affected" {
            return Err(format!(
                "E0503: MulkHub VEX policy blocked `{}`@{} ({}): vulnerable `{}`",
                entry.fq_name,
                version,
                entry.vex_status,
                entry.vex_cve.unwrap_or("CVE-UNKNOWN")
            ));
        }
        return Ok(format!("{}:{}", entry.fq_name, entry.vex_status));
    }
    Ok(format!("{}:not_affected", pkg))
}

pub fn emit_cyclonedx_vex(mf: &Manifest) -> String {
    let mut vulns = Vec::new();
    for d in &mf.dependencies {
        if let Some(entry) = lookup_mulkhub_package(&d.from).or_else(|| lookup_mulkhub_package(&d.name)) {
            if let Some(cve) = entry.vex_cve {
                vulns.push(format!(
                    "{{\"id\":\"{}\",\"analysis\":{{\"state\":\"{}\"}},\"affects\":[{{\"ref\":\"{}@{}\"}}]}}",
                    cve, entry.vex_status, entry.fq_name, d.version
                ));
            }
        }
    }
    format!(
        "{{\"bomFormat\":\"CycloneDX\",\"specVersion\":\"1.6\",\"edition\":\"{}\",\"vulnerabilities\":[{}],\"status\":\"{}\"}}",
        mf.edition,
        vulns.join(","),
        if vulns.is_empty() { "vex_clean" } else { "vex_advisory_present" }
    )
}
