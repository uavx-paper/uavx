start = 2026-09-11T11:00:34.883+02:00
stop  = 2026-09-11T11:01:34.884+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "rpm" and (r._field == "m1" or r._field == "m2" or r._field == "m3" or r._field == "m4"))
  |> group(columns: ["_field", "stage"])
  |> mean()
  |> group(columns: ["_field"])
  |> pivot(rowKey: ["_field"], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ motor: r._field, commanded: r.received, delivered: r.tampered, ratio: r.tampered / r.received }))
  |> yield(name: "per_motor_mean_ratio")
