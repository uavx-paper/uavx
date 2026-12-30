start = 2026-09-01T09:05:41.177+02:00
stop  = 2026-09-01T09:06:41+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and r._field == "fw_ts_us"
                       and (r.stage == "received" or r.stage == "tampered"))
  |> map(fn: (r) => ({ r with s: int(v: r.seq) }))
  |> group(columns: ["stage"])
  |> min(column: "s")
  |> group()
  |> keep(columns: ["stage", "s"])
  |> map(fn: (r) => ({ r with k: 1 }))
  |> pivot(rowKey: ["k"], columnKey: ["stage"], valueColumn: "s")
  |> map(fn: (r) => ({ drop_count: r.tampered - r.received }))
