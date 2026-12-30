start = 2026-09-11T17:37:11.899+02:00
stop  = 2026-09-11T17:38:11.902+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "gps" and r._field == "fw_ts_us")
  |> group(columns: ["stage"])
  |> count()
  |> group()
  |> pivot(rowKey: [], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ received: r.received, delivered: r.tampered, dropped: r.received - r.tampered }))
  |> yield(name: "ubx_dropped_frames")
