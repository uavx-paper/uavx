start = 2026-09-11T13:55:59.743+02:00
stop  = 2026-09-11T13:56:59.744+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "vtx" and r._field == "fw_ts_us")
  |> pivot(rowKey: ["seq"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered)
  |> map(fn: (r) => ({ seq: r.seq, received_us: r.received, tampered_us: r.tampered, delay_ms: float(v: r.tampered - r.received) / 1000.0 }))
  |> yield(name: "tramp_delay_ms")
