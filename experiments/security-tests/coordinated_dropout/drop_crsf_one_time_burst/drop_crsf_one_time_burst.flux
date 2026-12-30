start = 2026-09-01T09:05:41.175+02:00
stop = 2026-09-01T09:06:41.179+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and r._field == "fw_ts_us"
                       and (r.stage == "received" or r.stage == "tampered"))
  |> group(columns: ["stage"])
  |> aggregateWindow(every: 1s, fn: count, column: "_value", createEmpty: false)
  |> pivot(rowKey: ["_time"], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ r with excess: r.received - r.tampered }))
