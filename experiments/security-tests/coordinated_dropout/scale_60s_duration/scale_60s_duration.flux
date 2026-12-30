t0 = 2026-09-01T09:05:41.179+02:00 // attack start (dispatch log)
t0_end = 2026-09-01T09:06:41.179+02:00 // t0 + 60 s (duration)

from(bucket: "interceptors")
  |> range(start: t0, stop: t0_end)
  |> filter(fn: (r) => r._measurement == "rpm" and r._field == "m1"
                       and (r.stage == "received" or r.stage == "tampered"))
  |> group(columns: ["stage"])
  |> aggregateWindow(every: 5s, fn: mean, column: "_value", createEmpty: false)
  |> pivot(rowKey: ["_time"], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ r with ratio: r.tampered / r.received }))
