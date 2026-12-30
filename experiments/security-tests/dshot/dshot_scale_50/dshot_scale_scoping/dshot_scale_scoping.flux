start = 2026-08-24T15:24:00+02:00
stop  = 2026-08-24T15:26:00+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "rpm_frame" and r._field == "value" and r.stage == "received")
  |> group(columns: ["port"])
  |> count()
  |> keep(columns: ["port", "_value"])
  |> group()
