# Mulk Docker & Cloud Container Guide (Ubuntu 24.04 / AWS / Azure)

Mulk supports containerized Linux development and multi-stage Ubuntu 24.04 production deployments across `linux/amd64` (x86_64) and `linux/arm64` (AWS Graviton / Azure Cobalt).

## 1. Repository Images (`Dockerfile`)

Build the Ubuntu 24.04 toolchain image (includes `mulk`, `mulk-lsp`, `clang`, `lld`, and `std/`):

```bash
docker build --target toolchain -t mulk-toolchain:latest .
```

Build the minimal non-root runtime image:

```bash
docker build --target runtime -t mulk-runtime:latest .
```

Multi-arch buildx for AWS Graviton (`arm64`) + x86_64 (`amd64`):

```bash
docker buildx build --platform linux/amd64,linux/arm64 \
  --target toolchain -t ghcr.io/<org>/mulk-toolchain:latest --push .
```

## 2. Generate App Containers with `mulk docker`

Inside any Mulk service directory or entrypoint file:

```bash
mulk docker app.mlk --port=8080 --compose
```

Options:
- `-o <dir>` / `--out-dir=<dir>`: Output directory (defaults to `.`)
- `--port=8080`: Container `EXPOSE`, `MULK_HTTP_PORT`, and `HEALTHCHECK` port
- `--base=ubuntu:24.04`: Override runtime base image
- `--builder=mulk-toolchain:latest`: Override builder image containing `mulk`
- `--cuda`: Use `nvidia/cuda:12.6.0-runtime-ubuntu24.04` and add NVIDIA GPU reservations in `compose.yml`
- `--compose`: Generate `compose.yml` with `pgvector/pgvector:pg16` + `redis:7-alpine`
- `--diag=json`: Emit `mulk.docker.v1` JSON manifest

## 3. Container Networking & Graceful Shutdown

- `mulk serve <app.mlk> --host=0.0.0.0 --port=8080` (or `MULK_HTTP_HOST=0.0.0.0`) binds all interfaces inside Docker, ECS, EKS, AKS, and Azure Container Apps. Loopback (`127.0.0.1`) remains the safe local default when `MULK_HTTP_HOST` is unset.
- Compiled `mulk serve` services handle `SIGTERM` and `SIGINT` gracefully for zero-drop Kubernetes/ECS rolling deploys (`STOPSIGNAL SIGTERM`).

## 4. Local Ubuntu Stack via Docker Compose

```bash
docker compose -f docker/compose.yml up -d postgres redis
docker compose -f docker/compose.yml run --rm dev mulk doctor
docker compose -f docker/compose.yml run --rm dev mulk serve examples/orm_web_fullstack.mlk --host=0.0.0.0 --port=8080
```
