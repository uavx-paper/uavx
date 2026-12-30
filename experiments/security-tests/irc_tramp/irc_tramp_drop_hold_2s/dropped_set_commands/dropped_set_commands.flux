start = 2026-09-11T17:02:25.800+02:00
stop = 2026-09-11T17:03:25.801+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "vtx" and (r._field == "power_mw" or r._field == "frequency_mhz"))
  |> pivot(rowKey: ["seq", "_field"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and not exists r.tampered and r.received > 0)
  |> map(fn: (r) => ({ seq: r.seq, field: r.__field, commanded: r.received, note: "received but NOT delivered (dropped)" }))
  |> yield(name: "dropped_set_commands")
