start = 2026-09-11T17:55:40.513+02:00
stop  = 2026-09-11T17:56:40.514+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "gps" and (r._field == "longitude" or r._field == "height_mm" or r._field == "ground_speed_mm_s" or r._field == "num_sv"))
  |> pivot(rowKey: ["seq", "_field"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered)
  |> map(fn: (r) => ({ seq: r.seq, field: r._field, received: r.received, delivered: r.tampered, delta: r.tampered - r.received }))
  |> yield(name: "other_fields_delta_expect_0")
