start = 2026-09-11T10:37:36.488+02:00
stop  = 2026-09-11T10:38:36.488+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "rpm_frame" and r._field == "value" and r.port == "0")
  |> group(columns: ["stage"])
  |> count()
  |> yield(name: "rpm_frame_counts_by_stage")
