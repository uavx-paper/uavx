start = 2026-09-10T13:21:11.093+02:00
stop  = 2026-09-10T13:22:11.094+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and r._field == "channel_2")
  |> group(columns: ["stage"])
  |> mean()
  |> group()
  |> pivot(rowKey: [], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ received: r.received, delivered: r.tampered, ratio: r.tampered / r.received }))
  |> yield(name: "throttle_scale_ratio")
