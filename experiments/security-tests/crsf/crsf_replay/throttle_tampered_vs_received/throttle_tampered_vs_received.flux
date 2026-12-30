start = 2026-09-02T17:23:13.458+02:00
stop  = 2026-09-02T17:24:13.460+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and r._field == "channel_2")
  |> aggregateWindow(every: 1s, fn: mean, createEmpty: false)
  |> group(columns: ["stage"])
