start = 2026-09-10T13:48:42.198+02:00
stop  = 2026-09-10T13:49:42.199+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "rpm" and r._field == "m1")
  |> aggregateWindow(every: 1s, fn: mean, createEmpty: false)
  |> pivot(rowKey: ["_time"], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ _time: r._time, commanded: r.received, delivered: r.tampered, delta: r.tampered - r.received }))
  |> yield(name: "m1_delta_1s")
