start = 2026-09-02T17:23:13.458+02:00
stop  = 2026-09-02T17:24:13.460+02:00

base = from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and r._field == "channel_2")

union(tables: [
  base |> group(columns: ["stage"]) |> first() |> set(key: "sel", value: "first"),
  base |> group(columns: ["stage"]) |> last()  |> set(key: "sel", value: "last"),
])
  |> keep(columns: ["stage", "sel", "_value"])
