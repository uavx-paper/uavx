t0     = 2026-09-01T17:47:18.103+02:00
t0_end = 2026-09-01T17:48:18.106+02:00

thr = from(bucket: "interceptors") |> range(start: t0, stop: t0_end)
  |> filter(fn: (r) => r._measurement == "crsf" and r.stage == "received" and r._field == "channel_2")
  |> group() |> aggregateWindow(every: 500ms, fn: mean, column: "_value", createEmpty: true)
  |> map(fn: (r) => ({ _time: r._time, k: "throttle", v: r._value }))
atk = from(bucket: "interceptors") |> range(start: t0, stop: t0_end)
  |> filter(fn: (r) => r._measurement == "rpm" and r.stage == "tampered" and r._field == "m1")
  |> group() |> aggregateWindow(every: 500ms, fn: count, column: "_value", createEmpty: false)
  |> map(fn: (r) => ({ _time: r._time, k: "scale_frames", v: float(v: r._value) }))
union(tables: [thr, atk]) |> pivot(rowKey: ["_time"], columnKey: ["k"], valueColumn: "v")
