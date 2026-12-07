# Autonomous Drone Fleet Controller (`examples/autonomous_drone_fleet`)

Real-world Physical AI / Robotics edge flight control and telemetry stack written in Mulk (`.mlk`), demonstrating:

- **Hard Real-Time 2 kHz Control (`every: 500.us`, `memory: noHeap`):** Zero heap allocations, bounded loops (`[E0402]`), static WCET verification (`[E0407]`), and crash-isolated POSIX worker supervision (`superviseIsolatedWorker`).
- **SI Physical Units & Spatial Frame Safety:** Compile-time unit arithmetic (`Meters`, `Radians`, `NewtonMeters`, `NmPerRad` — `[E0310]`) and coordinate frame transforms (`LidarFrame` → `BodyFrame` — `[E0313]`).
- **Edge AI & Fieldbus Drivers:** Fixed `Tensor<[2, 4], f16>` obstacle scoring + `bf16` quantization (`std.tensor`), SocketCAN-FD 64-byte BRS torque frames + EtherCAT PDO cyclic feedback (`std.robot.fieldbus`), and SPSC wait-free ring buffers (`std.sync`).
- **Offline-First Edge WAL & Live Ground Station Stream:** Local SQLite `@outbox` checkpointing (`mulk.db`) plus live `route WS "/v1/uav/rc"` and `route SSE "/v1/uav/telemetry"` (`mulk.web`).

## Commands

```bash
./stage0/target/debug/mulk test examples/autonomous_drone_fleet
./stage0/target/debug/mulk run examples/autonomous_drone_fleet/main.mlk
./stage0/target/debug/mulk serve examples/autonomous_drone_fleet/main.mlk --port=8082
```
