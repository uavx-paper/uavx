start = 2026-08-24T15:24:00+02:00
stop  = 2026-08-24T15:26:00+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "rpm_frame" and r._field == "value")
  |> pivot(rowKey: ["port", "seq"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered and r.received > 100)
  |> map(fn: (r) => ({ _value: float(v: r.tampered) / float(v: r.received) }))
  |> mean()
