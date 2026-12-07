# AI Gateway & Vector RAG Service (`examples/ai_gateway_rag_service`)

Real-world zero-heap Generative AI RAG backend & MCP/A2A agent gateway written in Mulk (`.mlk`), demonstrating:

- **AI Agent Protocols (`mulk.web`):** Declarative `POST /v1/rag/query` projected automatically as **OpenAPI 3.1**, **MCP Tool**, and **A2A Agent** (`expose: [.http, .mcpTool, .a2a]`), secured by **RFC 9421** signatures and **SCITT** receipts (`@receipt(.scitt)`).
- **Vector Similarity & Arrow Analytics (`mulk.db`):** Semantic chunk storage in SQLite (`table record KnowledgeChunk`), zero-heap cosine distance ranking (`dbVectorCosineDist`), and Apache Arrow C Data Interface batch dot products (`dbArrowDotF64`).
- **Token-by-Token SSE Streaming (`Last-Event-ID`):** Real Server-Sent Events (`text/event-stream`) token stream supporting reliable client resumption on disconnect.
- **Cache & Async Queue (`std.data`):** Zero-heap Redis/Valkey vector cache lookup plus BullMQ async re-indexing queue.

## Commands

```bash
./stage0/target/debug/mulk test examples/ai_gateway_rag_service
./stage0/target/debug/mulk run examples/ai_gateway_rag_service/main.mlk
./stage0/target/debug/mulk web mcp examples/ai_gateway_rag_service/main.mlk
./stage0/target/debug/mulk web a2a examples/ai_gateway_rag_service/main.mlk
./stage0/target/debug/mulk serve examples/ai_gateway_rag_service/main.mlk --port=8083
```
