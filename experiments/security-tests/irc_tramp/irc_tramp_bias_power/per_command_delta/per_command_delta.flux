start = 2026-09-11T13:32:58.517+02:00
stop  = 2026-09-11T13:33:58.518+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "vtx" and (r._field == "power_mw" or r._field == "frequency_mhz"))
  |> pivot(rowKey: ["seq", "_field"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered and r.received > 0)
  |> map(fn: (r) => ({ seq: r.seq, field: r._field, received: r.received, delivered: r.tampered, delta: r.tampered - r.received }))
  |> yield(name: "vtx_command_bias_delta")
