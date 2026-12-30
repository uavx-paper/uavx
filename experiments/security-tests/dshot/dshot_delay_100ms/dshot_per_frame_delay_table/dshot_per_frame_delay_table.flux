start = 2026-08-24T16:14:00+02:00
stop  = 2026-08-24T16:16:00+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "rpm_frame" and r._field == "fw_ts_us")
  |> pivot(rowKey: ["port", "seq"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered and r.port == "0")
  |> map(fn: (r) => ({ port: r.port, seq: r.seq, delay_ms: float(v: r.tampered - r.received) / 1000.0 }))
  |> sort(columns: ["delay_ms"])
