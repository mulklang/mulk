# Chapter 3: Hard Real-Time WCET, Structured Concurrency & Fieldbus

## 7-Rule Real-Time Verifier (`every:` & `memory: noHeap`)

Periodic robotics and embedded tasks declare explicit memory & cycle constraints:

```mlk
task balanceRobot
    every: 500.us
    memory: noHeap
    allow: [canBus, npu0, radio]
{
    // Verified zero malloc/free ([E0401]), bounded loops ([E0402]),
    // zero recursion ([E0403]), zero blocking locks ([E0404]),
    // and target-calibrated WCET <= 500.us ([E0407]).
}
```

Use `--target=thumbv8m` or `--target=riscv64` with `mulk check` / `mulk bench` to calibrate WCET estimates for microcontroller vs host CPUs.

## Colorless Structured Concurrency

Mulk avoids `async`/`await` coloring. Concurrent blocks execute on native POSIX `pthread` workers (`parallel`, `race`, `supervise`) with stack-captured contexts and thread-safe mutex-guarded `Channel<T, limit: N>` queues, while `within: <duration>` tracks elapsed monotonic execution time:

```mlk
let ch: Channel<i64, 8> = channel(8)
within: 50.ms {
    parallel {
        ch.send(10)
        ch.send(20)
    }
}
```

## Fieldbus & Robotics (`std.robot`)

- **Lock-free shared memory SPSC ring:** `std/robot/shm_ring.h` + `std.sync` (`ringOpen`, `ringPush`, `ringPop`, `ringLen`).
- **Linux SocketCAN & CAN-FD:** `std.robot.fieldbus` (`openCanFd`, `sendCanFdOn`, `closeCanFd`) + `mulk sim` closed-loop execution and `mulk monitor` / `mulk flash`.
