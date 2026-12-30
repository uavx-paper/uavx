start = 2026-09-11T18:15:02.101+02:00
stop  = 2026-09-11T18:16:02.102+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "gps" and r._field == "ground_speed_mm_s")
  |> group(columns: ["stage"])
  |> mean()
  |> group()
  |> pivot(rowKey: [], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ mean_commanded: r.received, mean_delivered: r.tampered, ratio_of_means: float(v: r.tampered) / float(v: r.received) }))
  |> yield(name: "gspeed_scale_ratio")
