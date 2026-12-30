start = 2026-09-10T13:21:11.093+02:00
stop  = 2026-09-10T13:22:11.094+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and r._field == "channel_2")
  |> aggregateWindow(every: 1s, fn: mean, createEmpty: false)
  |> pivot(rowKey: ["_time"], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ _time: r._time, received: r.received, delivered: r.tampered, ratio: r.tampered / r.received }))
  |> yield(name: "throttle_ratio_1s")
