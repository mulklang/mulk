# Chapter 2: Ownership, SI Units, Spatial Frames & `mulk.schema`

## Ownership Modes (`read`, `edit`, `take`)

Parameters declare explicit data-flow intent without lifetime annotations:
- `read x: T`: shared immutable borrow (`&T` equivalent).
- `edit x: T`: exclusive mutable borrow; aliasing two `edit` borrows of the same binding in a call triggers `[E0303]`.
- `take x: T`: ownership move; reading or borrowing after `take` triggers `[E0301]`.

## Compile-Time SI Physical Units (`std.units`)

Mulk tracks 6D physical dimensions at compile time (`[E0310]`):

```mulk
let angle = 0.25.rad
let torque = angle * 42.0.NmPerRad   // -> NewtonMeters
```

Adding incompatible dimensions (`1.0.m + 2.0.rad`) is rejected before C code generation.

## Spatial Coordinate Frames (`[E0313]`)

`LidarFrame`, `BodyFrame`, `WorldFrame`, `JointSpace`, and `SensorFrame` prevent mixing sensor coordinate frames without explicit conversion:

```mlk
let bodyPos = transform(lidarReading, from: LidarFrame, to: BodyFrame)
```

## Zero-Heap `mulk.schema` Boundary Validation

Records support semantic field types (`Uuid`, `Email`, `Url`, `Ipv4`, `Hostname`, `Slug`, `MacAddress`, `IsoDate`, `SemVer`, `Port`), integer/string length ranges (`limit lo..hi`), and `@allowUnknownFields`:
- `check(Record, json: src)` / `parse(Record, json: src)`
- `check(Record, form: src)` / `check(Record, env: src)` / `check(Record, wire: "MWIR:...")`
- `toJsonSchema(Record)` (JSON Schema 2020-12) and `toOpenApiSchema(Record)` (OpenAPI 3.1).
