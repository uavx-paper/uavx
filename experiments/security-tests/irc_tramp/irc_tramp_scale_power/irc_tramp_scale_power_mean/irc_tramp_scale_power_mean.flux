start = 2026-09-02T12:07:46+02:00
stop = 2026-09-02T12:08:46+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "vtx" and r._field == "power_mw")
  |> group(columns: ["stage"])
  |> mean()
