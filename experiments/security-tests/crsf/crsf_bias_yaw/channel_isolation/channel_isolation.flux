start = 2026-09-02T17:54:45.985+02:00
stop  = 2026-09-02T17:55:45.986+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and r._field =~ /^channel_[0-3]$/)
  |> group(columns: ["stage", "_field"])
  |> mean()
