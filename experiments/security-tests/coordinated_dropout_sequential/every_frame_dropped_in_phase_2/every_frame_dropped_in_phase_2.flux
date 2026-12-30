t0      = 2026-09-01T13:44:43.547+02:00     // attack start
p1_end  = 2026-09-01T13:45:03.547+02:00     // t0 + 20 s   (scale ends / drop begins)
p2_end  = 2026-09-01T13:45:23.547+02:00     // t0 + 40 s   (drop ends)
t0_end  = 2026-09-01T13:45:43.547+02:00     // t0 + 60 s   (attack ends)

from(bucket: "interceptors")
  |> range(start: p1_end, stop: p2_end)                    // Phase 2
  |> filter(fn: (r) => r._measurement == "crsf" and r._field == "fw_ts_us")
  |> group(columns: ["stage"])
  |> count()
