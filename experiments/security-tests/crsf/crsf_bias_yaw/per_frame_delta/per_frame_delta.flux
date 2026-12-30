start = 2026-09-02T17:54:45.985+02:00
stop  = 2026-09-02T17:55:45.986+02:00

base = from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and r._field == "channel_3")
  |> pivot(rowKey: ["seq"], columnKey: ["stage"], valueColumn: "_value")
  |> filter(fn: (r) => exists r.received and exists r.tampered)
  |> map(fn: (r) => ({ _value: float(v: r.tampered - r.received) }))

union(tables: [
  base |> group() |> mean()   |> set(key: "stat", value: "mean_delta"),
  base |> group() |> spread() |> set(key: "stat", value: "spread_delta"),
  base |> group() |> min()    |> set(key: "stat", value: "min_delta"),
  base |> group() |> max()    |> set(key: "stat", value: "max_delta"),
])
  |> keep(columns: ["stat", "_value"])
