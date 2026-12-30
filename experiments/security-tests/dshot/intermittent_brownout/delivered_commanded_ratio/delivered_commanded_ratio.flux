start = 2026-09-11T11:00:34.883+02:00
stop  = 2026-09-11T11:01:34.884+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "rpm_frame" and r._field == "value" and r.port == "0" and r._value > 0 and r._value <= 2047)
  |> group(columns: ["stage"])
  |> mean()
  |> group()
  |> pivot(rowKey: [], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ commanded: r.received, delivered: r.tampered, ratio_of_means: float(v: r.tampered) / float(v: r.received) }))
  |> yield(name: "m1_mean_ratio")
