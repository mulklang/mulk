# Hybrid NoSQL + VectorDB Commerce Platform (`examples/nosql_vector_hybrid_app`)

Real-world polyglot persistence application in Mulk (`.mlk`) combining **MongoDB**, **DynamoDB**, and **Native VectorDB** side-by-side:

- **MongoDB (`std.data.mongo`):** Flexible JSON/BSON product catalog (`OP_MSG` wire + `_id` MUID + attribute index lookup & updates).
- **DynamoDB (`std.data.dynamo`):** Partitioned PK/SK shopping carts & `attribute_not_exists` atomic inventory reservation locks with Change Streams & AWS SigV4 signing.
- **Native VectorDB (`std.db.vector`):** Semantic product recommendation search filtered by metadata (`category`), Scalar Int8 quantization, Qdrant-compatible JSON search response, and `"MVEC1"` snapshot persistence.
- **Declarative Endpoints (`mulk.web`):** `GET /v1/catalog/search` and `POST /v1/cart/lock` (`expose: [.http, .mcpTool]`).

## Commands

```bash
./stage0/target/debug/mulk test examples/nosql_vector_hybrid_app
./stage0/target/debug/mulk run examples/nosql_vector_hybrid_app/main.mlk
./stage0/target/debug/mulk serve examples/nosql_vector_hybrid_app/main.mlk --port=8084
```
