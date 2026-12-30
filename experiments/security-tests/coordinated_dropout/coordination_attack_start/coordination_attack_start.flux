start = 2026-09-01T09:05:41.175+02:00
stop = 2026-09-01T09:06:41.179+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r.stage == "tampered"
                       and ((r._measurement == "crsf" and r._field == "fw_ts_us")
                            or (r._measurement == "rpm_frame" and r._field == "value")))
  |> group(columns: ["_measurement"])
  |> first()
  |> keep(columns: ["_measurement", "_time"])
