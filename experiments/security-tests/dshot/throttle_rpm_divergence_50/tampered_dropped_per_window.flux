start = 2026-08-25T13:30:00+02:00
stop  = 2026-08-25T13:33:00+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "rpm_frame" and r._field == "value")
  |> group(columns: ["stage"])
  |> aggregateWindow(every: 2s, fn: count, createEmpty: true)
  |> pivot(rowKey: ["_time"], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ _time: r._time, received: r.received, tampered: r.tampered,
                       dropped: r.received - r.tampered }))
