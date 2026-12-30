t0     = 2026-09-01T13:44:43.547+02:00
t0_end = 2026-09-01T13:45:43.547+02:00

scale = from(bucket: "interceptors")
  |> range(start: t0, stop: t0_end)
  |> filter(fn: (r) => r._measurement == "rpm" and r.stage == "tampered" and r._field == "m1")
  |> group()

failsafe = from(bucket: "interceptors")
  |> range(start: t0, stop: t0_end)
  |> filter(fn: (r) => r._measurement == "flightmode" and r._field == "mode" and r._value == "!FS!")
  |> group()

union(tables: [
  scale    |> sort(columns: ["_time"]) |> first() |> map(fn: (r) => ({ what: "scale(P1)",    edge: "first", t: r._time })),
  scale    |> sort(columns: ["_time"]) |> last()  |> map(fn: (r) => ({ what: "scale(P1)",    edge: "last",  t: r._time })),
  failsafe |> sort(columns: ["_time"]) |> first() |> map(fn: (r) => ({ what: "failsafe(P2)", edge: "first", t: r._time })),
  failsafe |> sort(columns: ["_time"]) |> last()  |> map(fn: (r) => ({ what: "failsafe(P2)", edge: "last",  t: r._time })),
])
