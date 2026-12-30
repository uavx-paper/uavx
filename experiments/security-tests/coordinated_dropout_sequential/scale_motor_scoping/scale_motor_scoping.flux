t0 = 2026-09-01T13:44:43.547+02:00         // attack start
p1_end = 2026-09-01T13:45:03.547+02:00     // t0 + 20 s   (scale ends / drop begins)
p2_end = 2026-09-01T13:45:23.547+02:00     // t0 + 40 s   (drop ends)
t0_end = 2026-09-01T13:45:43.547+02:00     // t0 + 60 s   (attack ends)

from(bucket: "interceptors")
  |> range(start: t0, stop: p1_end)
  |> filter(fn: (r) => r._measurement == "rpm" and (r.stage == "received" or r.stage == "tampered")
                       and (r._field == "m1" or r._field == "m2" or r._field == "m3" or r._field == "m4"))
  |> pivot(rowKey: ["seq", "_field"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered and r.received > 0.0)
  |> map(fn: (r) => ({ r with ratio: r.tampered / r.received }))
  |> group(columns: ["_field"])
  |> mean(column: "ratio")
