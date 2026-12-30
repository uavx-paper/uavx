start = 2026-09-11T17:55:40.513+02:00
stop  = 2026-09-11T17:56:40.514+02:00

  from(bucket: "interceptors")
    |> range(start: start, stop: stop)
    |> filter(fn: (r) => r._measurement == "gps" and r._field == "latitude")
    |> pivot(rowKey: ["seq"], columnKey: ["stage"], valueColumn: "_value")
    |> filter(fn: (r) => exists r.received and exists r.tampered)
    |> map(fn: (r) => ({ seq: r.seq, received: r.received, delivered: r.tampered, delta: r.tampered - r.received }))
    |> yield(name: "lat_bias_delta")
