start = 2026-08-25T13:15:00+02:00
stop  = 2026-08-25T13:19:00+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "rpm_frame" and r._field == "value")
  |> group(columns: ["stage"])
  |> aggregateWindow(every: 2s, fn: mean, createEmpty: false)
  |> pivot(rowKey: ["_time"], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ _time: r._time, ratio: r.tampered / r.received }))
