t0     = 2026-09-01T17:47:18.103+02:00
t0_end = 2026-09-01T17:48:18.106+02:00

from(bucket: "interceptors")
  |> range(start: 2026-09-01T15:47:26Z, stop: 2026-09-01T15:47:36Z)
  |> filter(fn: (r) => r._measurement == "rpm" and r._field == "m1" and (r.stage == "received" or r.stage == "tampered"))
  |> pivot(rowKey: ["seq"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered and r.received > 0.0)
  |> map(fn: (r) => ({ r with ratio: r.tampered / r.received }))
  |> group() |> mean(column: "ratio")
