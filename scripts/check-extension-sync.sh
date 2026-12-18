#!/usr/bin/env bash
# scripts/check-extension-sync.sh
# Strict IDE Extension Gate (`editors/vscode-mulk/`):
#   1. Validates extension manifest, JSON assets, JS syntax, and walkthrough files.
#   2. Enforces 1:1 parity across activationEvents, contributes.commands, menus,
#      TreeViews, MulkDbg DAP config, and registerCommand/TreeData handlers in extension.js.
#   3. Verifies Mulk toolchain parity (stage0 CLI subcommands, 29 lexer keywords + contextual
#      keywords in TextMate grammar, and LSP custom/protocol capabilities).
#   4. Enforces SemVer bump + `changelogs.md` + README sync when extension files change
#      (`--staged` for pre-commit, `--base <sha> --head <sha>` for CI PRs).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1

MODE="repo"
BASE_SHA=""
HEAD_SHA=""

while [ "$#" -gt 0 ]; do
  case "$1" in
    --staged)
      MODE="staged"
      shift
      ;;
    --base)
      MODE="range"
      BASE_SHA="${2:-}"
      shift 2
      ;;
    --head)
      MODE="range"
      HEAD_SHA="${2:-}"
      shift 2
      ;;
    *)
      echo "usage: $0 [--staged | --base <sha> --head <sha>]" >&2
      exit 2
      ;;
  esac
done

EXT_DIR="$ROOT/editors/vscode-mulk"

if command -v node >/dev/null 2>&1; then
  node --check "$EXT_DIR/extension.js"
fi

python3 - "$ROOT" "$EXT_DIR" "$MODE" "$BASE_SHA" "$HEAD_SHA" <<'PY'
import json
import os
import re
import subprocess
import sys

root, ext_dir, mode, base_sha, head_sha = sys.argv[1:6]
errors = []

def err(msg):
    errors.append(msg)

# 1. Required extension files & JSON validity
required_files = [
    "package.json",
    "changelogs.md",
    "README.md",
    "LICENSE.md",
    "extension.js",
    "icon.png",
    "mulk-activity.svg",
    "language-configuration.json",
    ".vscodeignore",
    "syntaxes/mulk.tmLanguage.json",
    "syntaxes/markdown-mulk.injection.json",
    "snippets/mulk.code-snippets",
]
for rel in required_files:
    p = os.path.join(ext_dir, rel)
    if not os.path.isfile(p) or os.path.getsize(p) == 0:
        err(f"Missing or empty extension file: editors/vscode-mulk/{rel}")

# Validate extension PNG logo & Activity Bar SVG mask compatibility
import struct
icon_path = os.path.join(ext_dir, "icon.png")
if os.path.isfile(icon_path):
    with open(icon_path, "rb") as fh:
        hdr = fh.read(29)
    if hdr[:8] != b"\x89PNG\r\n\x1a\n" or hdr[12:16] != b"IHDR":
        err("editors/vscode-mulk/icon.png is not a valid PNG image")
    else:
        iw, ih, _bd, ctype = struct.unpack(">IIBB", hdr[16:26])
        if iw != ih or iw < 128:
            err(f"editors/vscode-mulk/icon.png must be square >= 128x128 (got {iw}x{ih})")
        if ctype != 6:
            err(f"editors/vscode-mulk/icon.png must be RGBA with transparency (color_type=6, got {ctype})")

act_svg_path = os.path.join(ext_dir, "mulk-activity.svg")
if os.path.isfile(act_svg_path):
    with open(act_svg_path, encoding="utf-8") as fh:
        svg_txt = fh.read()
    if 'stroke="currentColor"' in svg_txt or 'fill="none"' in svg_txt:
        err("editors/vscode-mulk/mulk-activity.svg must use solid filled paths (not fill=\"none\" or stroke=\"currentColor\") for VS Code CSS mask-image rendering")
    if "viewBox=" not in svg_txt or "width=" not in svg_txt or "height=" not in svg_txt:
        err("editors/vscode-mulk/mulk-activity.svg must specify explicit width, height, and viewBox")

for dirpath, _, filenames in os.walk(ext_dir):
    if "node_modules" in dirpath:
        continue
    for fn in filenames:
        if fn.endswith(".json") or fn.endswith(".code-snippets"):
            jp = os.path.join(dirpath, fn)
            try:
                with open(jp, encoding="utf-8") as fh:
                    json.load(fh)
            except Exception as exc:
                err(f"Invalid JSON in {os.path.relpath(jp, root)}: {exc}")

pkg_path = os.path.join(ext_dir, "package.json")
with open(pkg_path, encoding="utf-8") as fh:
    pkg = json.load(fh)

version = pkg.get("version", "")
if not re.fullmatch(r"\d+\.\d+\.\d+", version):
    err(f"editors/vscode-mulk/package.json version `{version}` must be strict SemVer X.Y.Z")

ext_js_path = os.path.join(ext_dir, "extension.js")
with open(ext_js_path, encoding="utf-8") as fh:
    ext_js = fh.read()

# 2. Extension changelog & README version synchronization
cl_path = os.path.join(ext_dir, "changelogs.md")
with open(cl_path, encoding="utf-8") as fh:
    cl_text = fh.read()

sec_pat = re.compile(rf"^## \[{re.escape(version)}\](?:\s+—|\s+-|\s*$)", re.M)
m_sec = sec_pat.search(cl_text)
if not m_sec:
    err(f"editors/vscode-mulk/changelogs.md missing section header `## [{version}]`")
else:
    after = cl_text[m_sec.end():]
    next_h2 = re.search(r"^## \[", after, re.M)
    section_body = after[:next_h2.start()] if next_h2 else after
    bullets = [ln for ln in section_body.splitlines() if ln.strip().startswith("- ")]
    if len(bullets) < 2:
        err(f"editors/vscode-mulk/changelogs.md section `## [{version}]` must document changes thoroughly (>= 2 bullet entries)")

ext_readme_path = os.path.join(ext_dir, "README.md")
with open(ext_readme_path, encoding="utf-8") as fh:
    ext_readme = fh.read()
if f"v{version}" not in ext_readme:
    err(f"editors/vscode-mulk/README.md must reference current extension version `v{version}`")

editors_readme_path = os.path.join(root, "editors/README.md")
with open(editors_readme_path, encoding="utf-8") as fh:
    editors_readme = fh.read()
if f"v{version}" not in editors_readme:
    err(f"editors/README.md must reference current extension version `v{version}`")

root_cl_path = os.path.join(root, "CHANGELOG.md")
with open(root_cl_path, encoding="utf-8") as fh:
    root_cl = fh.read()
if f"`v{version}`" not in root_cl and f"v{version}" not in root_cl:
    err(f"Root CHANGELOG.md must mention extension version `v{version}`")

# 3. 1:1 parity across activationEvents, contributes.commands, menus, views, DAP & extension.js
contributes = pkg.get("contributes", {})
declared_cmds = {c["command"] for c in contributes.get("commands", [])}
activation = set(pkg.get("activationEvents", []))

for lang_ev in ("onLanguage:mulk", "onLanguage:markdown"):
    if lang_ev not in activation:
        err(f"package.json activationEvents missing `{lang_ev}`")

for cmd in sorted(declared_cmds):
    if f"onCommand:{cmd}" not in activation:
        err(f"package.json activationEvents missing `onCommand:{cmd}`")
    if f"registerCommand('{cmd}'" not in ext_js and f'registerCommand("{cmd}"' not in ext_js:
        err(f"Declared command `{cmd}` in package.json is not registered in extension.js")

registered_cmds = set(re.findall(r"registerCommand\(\s*['\"]([^'\"]+)['\"]", ext_js))
internal_helper_cmds = {"mulk.gotoLine", "mulk.mdRunSnippet", "mulk.mdCheckSnippet"}
for cmd in sorted(registered_cmds):
    if cmd not in declared_cmds and cmd not in internal_helper_cmds:
        err(f"extension.js registers `{cmd}` which is neither in package.json contributes.commands nor internal helper allowlist")

for menu_loc, entries in contributes.get("menus", {}).items():
    for entry in entries:
        c = entry.get("command")
        if c and c not in declared_cmds:
            err(f"package.json menu `{menu_loc}` references undeclared command `{c}`")

for kb in contributes.get("keybindings", []):
    c = kb.get("command")
    if c and c not in declared_cmds:
        err(f"package.json keybindings references undeclared command `{c}`")

for container_id, views in contributes.get("views", {}).items():
    for v in views:
        vid = v["id"]
        if f"onView:{vid}" not in activation:
            err(f"package.json activationEvents missing `onView:{vid}`")
        if f"registerTreeDataProvider('{vid}'" not in ext_js and f'registerTreeDataProvider("{vid}"' not in ext_js:
            err(f"View `{vid}` in package.json is not bound via registerTreeDataProvider in extension.js")

for wt in contributes.get("walkthroughs", []):
    for step in wt.get("steps", []):
        media = step.get("media", {})
        md_rel = media.get("markdown") or media.get("image") or media.get("svg")
        if md_rel:
            mp = os.path.join(ext_dir, md_rel)
            if not os.path.isfile(mp) or os.path.getsize(mp) == 0:
                err(f"Missing or empty walkthrough media file: editors/vscode-mulk/{md_rel}")

for dbg in contributes.get("debuggers", []):
    dtype = dbg.get("type")
    if dtype:
        if f"onDebugResolve:{dtype}" not in activation:
            err(f"package.json activationEvents missing `onDebugResolve:{dtype}`")
        if f"registerDebugAdapterDescriptorFactory('{dtype}'" not in ext_js:
            err(f"Debugger `{dtype}` missing registerDebugAdapterDescriptorFactory in extension.js")

declared_props = set(contributes.get("configuration", {}).get("properties", {}).keys())
used_cfg_keys = set(re.findall(r"(?:cfg|getConfiguration\('mulk'\)|getConfiguration\(\"mulk\"\))\.get\(\s*['\"]([A-Za-z0-9_.]+)['\"]", ext_js))
for uk in sorted(used_cfg_keys):
    full_k = f"mulk.{uk}"
    if full_k not in declared_props:
        err(f"extension.js reads undeclared setting `{full_k}` missing from package.json configuration.properties")
for dp in sorted(declared_props):
    short_k = dp[len("mulk."):] if dp.startswith("mulk.") else dp
    if f"'{short_k}'" not in ext_js and f'"{short_k}"' not in ext_js:
        err(f"Declared setting `{dp}` in package.json is never read in extension.js")

ts_hl_path = os.path.join(root, "editors/tree-sitter-mulk/queries/highlights.scm")
with open(ts_hl_path, encoding="utf-8") as fh:
    ts_hl = fh.read()
ts_gr_path = os.path.join(root, "editors/tree-sitter-mulk/grammar.js")
with open(ts_gr_path, encoding="utf-8") as fh:
    ts_gr = fh.read()

# 4. Mulk CLI subcommands, Lexer keywords & LSP custom methods parity
cli_main_path = os.path.join(root, "stage0/cli/src/main.rs")
with open(cli_main_path, encoding="utf-8") as fh:
    cli_src = fh.read()

m_dispatch = re.search(r'match args\[0\]\.as_str\(\)\s*\{(.*?)\n\s*other =>', cli_src, re.S)
if m_dispatch:
    cli_cmds = set(re.findall(r'"([a-z][a-z0-9-]*)"\s*=>', m_dispatch.group(1)))
    # CLI-only admin/setup subcommands that intentionally stay terminal-only
    cli_only_ok = {
        "help", "version", "init", "new", "add", "clean", "uninstall",
        "approve", "verify", "bundle", "keygen", "mcp", "ota", "otel",
    }
    ext_plus_pkg = ext_js + json.dumps(pkg)
    for sc in sorted(cli_cmds - cli_only_ok):
        if not re.search(rf"['\"`\b]{re.escape(sc)}['\"`\b]", ext_plus_pkg):
            err(f"CLI subcommand `{sc}` in stage0/cli/src/main.rs has no integration in editors/vscode-mulk/")

lexer_path = os.path.join(root, "stage0/lexer/src/lib.rs")
with open(lexer_path, encoding="utf-8") as fh:
    lexer_src = fh.read()

m_kw = re.search(r"pub fn as_str\(self\).*?match self \{(.*?)\n\s*\}", lexer_src, re.S)
tm_path = os.path.join(ext_dir, "syntaxes/mulk.tmLanguage.json")
with open(tm_path, encoding="utf-8") as fh:
    tm_raw = fh.read()

if m_kw:
    lexer_keywords = set(re.findall(r'Self::\w+\s*=>\s*"([A-Za-z_]+)"', m_kw.group(1)))
    # Ignore booleans checked under constants
    for kw in sorted(lexer_keywords):
        if not re.search(rf"(?<![A-Za-z0-9_]){re.escape(kw)}(?![A-Za-z0-9_])", tm_raw):
            err(f"Lexer keyword `{kw}` missing from editors/vscode-mulk/syntaxes/mulk.tmLanguage.json")
        if kw in ("true", "false"):
            if "(boolean_literal)" not in ts_hl or f"'{kw}'" not in ts_gr:
                err(f"Lexer boolean `{kw}` missing from editors/tree-sitter-mulk/(grammar.js|queries/highlights.scm)")
        elif not re.search(rf"(?<![A-Za-z0-9_]){re.escape(kw)}(?![A-Za-z0-9_])", ts_hl):
            err(f"Lexer keyword `{kw}` missing from editors/tree-sitter-mulk/queries/highlights.scm")

contextual_kws = (
    "trait", "impl", "throws", "fail", "always", "onFail", "where",
    "while", "parallel", "race", "within", "route", "endpoint", "durable",
    "table", "test", "declassify", "encrypt",
)
for ckw in contextual_kws:
    if not re.search(rf"(?<![A-Za-z0-9_]){re.escape(ckw)}(?![A-Za-z0-9_])", tm_raw):
        err(f"Language construct `{ckw}` missing from editors/vscode-mulk/syntaxes/mulk.tmLanguage.json")
    if not re.search(rf"(?<![A-Za-z0-9_]){re.escape(ckw)}(?![A-Za-z0-9_])", ts_hl):
        err(f"Language construct `{ckw}` missing from editors/tree-sitter-mulk/queries/highlights.scm")

lsp_main_path = os.path.join(root, "stage0/lsp/src/main.rs")
with open(lsp_main_path, encoding="utf-8") as fh:
    lsp_src = fh.read()
custom_lsp_methods = set(re.findall(r'"(mulk/[A-Za-z0-9_]+)"', lsp_src))
for meth in sorted(custom_lsp_methods):
    if meth not in ext_js:
        err(f"Custom LSP method `{meth}` in stage0/lsp/src/main.rs is not wired in editors/vscode-mulk/extension.js")

# 5. Git diff version-bump & changelog-update strict rule
def git_changed_files():
    if mode == "staged":
        out = subprocess.check_output(["git", "diff", "--cached", "--name-only"], cwd=root, text=True)
        return [ln.strip() for ln in out.splitlines() if ln.strip()]
    if mode == "range" and base_sha and head_sha:
        out = subprocess.check_output(["git", "diff", "--name-only", f"{base_sha}..{head_sha}"], cwd=root, text=True)
        return [ln.strip() for ln in out.splitlines() if ln.strip()]
    return []

def git_show_json_version(ref_spec):
    try:
        raw = subprocess.check_output(["git", "show", f"{ref_spec}:editors/vscode-mulk/package.json"], cwd=root, text=True, stderr=subprocess.DEVNULL)
        return json.loads(raw).get("version")
    except Exception:
        return None

def parse_semver(v):
    return tuple(int(x) for x in v.split("."))

changed = git_changed_files()
if changed:
    base_ref = "HEAD" if mode == "staged" else base_sha
    ext_changed = [p for p in changed if p.startswith("editors/vscode-mulk/")]
    functional_ext_changed = [
        p for p in ext_changed
        if p not in ("editors/vscode-mulk/changelogs.md", "editors/vscode-mulk/README.md", "editors/vscode-mulk/.vscodeignore")
    ]
    if functional_ext_changed:
        base_ver = git_show_json_version(base_ref)
        if base_ver and re.fullmatch(r"\d+\.\d+\.\d+", base_ver) and re.fullmatch(r"\d+\.\d+\.\d+", version):
            if os.environ.get("MULK_ALLOW_SAME_EXT_VERSION", "0") != "1" and parse_semver(version) <= parse_semver(base_ver):
                err(
                    f"Extension files changed ({', '.join(functional_ext_changed[:3])}), so editors/vscode-mulk/package.json "
                    f"version MUST increase strictly above `{base_ver}` (currently `{version}`)."
                )
        if "editors/vscode-mulk/changelogs.md" not in ext_changed:
            err("Extension files changed without updating `editors/vscode-mulk/changelogs.md` in the same change set.")

if errors:
    for e in errors:
        print(f"error[ext-policy]: {e}", file=sys.stderr)
    sys.exit(1)

print(f"check-extension-sync: PASS (mulk-lang v{version}, {len(declared_cmds)} cmds, {len(custom_lsp_methods)} custom LSP methods)")
PY
