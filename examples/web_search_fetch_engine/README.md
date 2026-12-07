# Real Web Search & Fetch Engine (`examples/web_search_fetch_engine`)

Full end-to-end zero-heap **Web Crawler, Multi-Version Fetcher & Hybrid BM25 + Vector Search Engine** in Mulk (`.mlk`), structured across three modular files:

- **[crawler.mlk](file:///Users/mac/Desktop/mulk/examples/web_search_fetch_engine/crawler.mlk)** — RFC 9309 `robots.txt` prefix evaluator (`webRobotsAllowed`), canonical URL resolver (`webResolveUrl`), `<title>` / `href` link extraction, `<script>`/`<style>` stripping (`webHtmlToText`), RFC 3986 percent encoding (`webUrlEncode`), and SHA-256 `cid_...` fingerprinting (`muidFrom`).
- **[indexer.mlk](file:///Users/mac/Desktop/mulk/examples/web_search_fetch_engine/indexer.mlk)** — Polyglot storage & retrieval combining **DynamoDB** URL crawl-frontier conditional claims (`attribute_not_exists`) + AWS SigV4 signing, **MongoDB** crawled document persistence, **Okapi BM25** inverted full-text search, **VectorDB** cosine similarity search (`std.db.vector`), and query-centered text snippet extraction (`webSearchSnippet`).
- **[main.mlk](file:///Users/mac/Desktop/mulk/examples/web_search_fetch_engine/main.mlk)** — Full runnable multi-page origin crawl over live TCP sockets (`http/1.1` `/robots.txt`, `http/1.0` `/`, `Upgrade: h2c` `/docs/robotics`, `http/1.1` `/docs/vectordb`, binary `h2` prior-knowledge `/docs/http3`), HTTP/3 QPACK framing & custom ALPN dispatch (`webProtoRegister`, `webDispatchVersioned`), interactive HTML5 **Search & External HTTPS Gateway Web UI** (`GET /`), dynamic query endpoints (`GET /v1/search?q=...`, `GET/POST /v1/fetch?url=...&proto=...`, `POST /v1/crawl/run`), and live streams (`SSE /v1/crawl/events`, `WS /v1/search/ws`).

## Commands

```bash
# Run crawler & hybrid indexer unit tests
./mulk test examples/web_search_fetch_engine

# Execute full end-to-end multi-page crawl, frontier dedup, BM25 + Vector search workflow
./mulk run examples/web_search_fetch_engine/main.mlk

# Project OpenAPI 3.1 / MCP tools and launch live multi-version server + interactive Browser UI
./mulk web mcp examples/web_search_fetch_engine/main.mlk
./mulk serve examples/web_search_fetch_engine/main.mlk --port=8085
# Open http://127.0.0.1:8085/ in your browser, or test via curl:
curl -s "http://127.0.0.1:8085/v1/search?q=QPACK"
curl -s "http://127.0.0.1:8085/v1/fetch?url=https://mulklang.org&proto=h2"
```
