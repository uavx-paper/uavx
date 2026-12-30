start = 2026-09-10T12:54:58.928+02:00
stop  = 2026-09-10T12:55:58.931+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and r._field == "channel_2")
  |> group(columns: ["stage"])
  |> count()
  |> group()
  |> pivot(rowKey: [], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ received: r.received, delivered: r.tampered, dropped: r.received - r.tampered }))
  |> yield(name: "dropped_frames")
