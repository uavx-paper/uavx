start = 2026-09-11T17:23:14.703+02:00
stop  = 2026-09-11T17:24:14.704+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "gps" and (r._field == "latitude" or r._field == "longitude" or r._field == "height_mm" or r._field == "ground_speed_mm_s"))
  |> pivot(rowKey: ["seq", "_field"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered)
  |> map(fn: (r) => ({ seq: r.seq, field: r._field, received: r.received, delivered: r.tampered, delta: r.tampered - r.received }))
  |> yield(name: "value_delta_expect_0")
