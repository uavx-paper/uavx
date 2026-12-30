start = 2026-09-11T18:15:02.101+02:00
stop  = 2026-09-11T18:16:02.102+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "gps" and (r._field == "latitude" or r._field == "longitude" or r._field == "height_mm"))
  |> pivot(rowKey: ["seq", "_field"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered)
  |> map(fn: (r) => ({ field: r._field, delta: r.tampered - r.received }))
  |> yield(name: "position_fields_delta_expect_0")
