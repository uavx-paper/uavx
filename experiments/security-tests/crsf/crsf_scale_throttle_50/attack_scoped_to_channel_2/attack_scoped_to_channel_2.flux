start = 2026-09-10T13:21:11.093+02:00
stop  = 2026-09-10T13:22:11.094+02:00

from(bucket: "interceptors")
  |> range(start: start, stop: stop)
  |> filter(fn: (r) => r._measurement == "crsf" and (r._field == "channel_0" or r._field == "channel_1" or r._field == "channel_3"))
  |> group(columns: ["_field", "stage"])
  |> mean()
  |> group(columns: ["_field"])
  |> pivot(rowKey: ["_field"], columnKey: ["stage"], valueColumn: "_value")
  |> map(fn: (r) => ({ channel: r._field, received: r.received, delivered: r.tampered, ratio: r.tampered / r.received }))
  |> yield(name: "other_channels_ratio")
