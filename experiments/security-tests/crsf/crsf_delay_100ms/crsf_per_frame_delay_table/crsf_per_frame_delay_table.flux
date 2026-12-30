start = 2026-08-20T17:45:00+02:00
stop  = 2026-08-20T17:48:00+02:00


from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and r._field == "fw_ts_us")
  |> pivot(rowKey: ["seq"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered)
  |> map(fn: (r) => ({ seq: r.seq, delay_ms: float(v: r.tampered - r.received) / 1000.0 }))
  |> sort(columns: ["delay_ms"])
