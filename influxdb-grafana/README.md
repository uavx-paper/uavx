# InfluxDB & Grafana

Docker Compose stack for UAVx's data storage and dashboards:

- **InfluxDB 2** stores all measurements: interceptor telemetry from the orchestrator ([`uavx`](../uavx)), external ground truth ([`rpm-power-telemetry`](../rpm-power-telemetry)), the FC's own telemetry ([`mavlink`](../mavlink)), and operator stick input ([`gamepad`](../gamepad)).
- **Grafana** visualises them live during experiments.

The stack runs on **both compute nodes**, each storing the data of the services running there:

| Node | Services writing to it | Exported as |
|---|---|---|
| ToE compute node | [`uavx`](../uavx), [`rpm-power-telemetry`](../rpm-power-telemetry), [`mavlink`](../mavlink) | `toe_interceptors.csv`, `toe_groundtruth.csv` |
| Operator compute node | [`gamepad`](../gamepad) | `operator_groundtruth.csv` |

The experiment CSVs under [`experiments/`](../experiments) are exports from these databases. Every service connects to `http://localhost:8086`, so no network configuration between the nodes is needed.

## Setup

1. **Create the admin secrets.** `compose.yaml` reads three Docker secrets from files next to it. They are git-ignored (`.env.*`):

   ```sh
   echo -n 'admin'                  > .env.influxdb2-admin-username
   echo -n '<choose-a-password>'    > .env.influxdb2-admin-password
   echo -n "$(openssl rand -hex 32)" > .env.influxdb2-admin-token
   ```

2. **Start the stack:**

   ```sh
   docker compose up -d
   ```

On first start, InfluxDB initialises itself with the admin user, the organisation `uavx` (the orchestrator's default `INFLUX_ORG`), and all buckets below. To use a different organisation, change `DOCKER_INFLUXDB_INIT_ORG` in `compose.yaml` before the first start, and pass the same name to every service.

## Buckets

Both buckets are created on first start: `groundtruth` by `DOCKER_INFLUXDB_INIT_BUCKET`, and `interceptors` by [`influxdb2-init/create-buckets.sh`](influxdb2-init/create-buckets.sh). They must stay separate, because `uavx` and `rpm-power-telemetry` both write a measurement named `rpm`.

| Bucket | Written by |
|---|---|
| `interceptors` | [`uavx`](../uavx) (CRSF, DShot, UBX, IRC Tramp telemetry) |
| `groundtruth` | [`rpm-power-telemetry`](../rpm-power-telemetry) (RPM, power; pass `--bucket groundtruth`), [`gamepad`](../gamepad) (stick input), [`mavlink`](../mavlink) (FC telemetry) |

## Connecting Clients

| Service | URL |
|---|---|
| InfluxDB | <http://localhost:8086> |
| Grafana | <http://localhost:4000> (Grafana's default login on first start: `admin` / `admin`) |

The UAVx services authenticate with the admin token: put it into each service's `.env` as `authToken=<token>` (see the [`uavx`](../uavx/README.md#influxdb) and [`rpm-power-telemetry`](../rpm-power-telemetry/README.md) READMEs; [`gamepad`](../gamepad) reads it from `config.toml`).

In Grafana, add InfluxDB as a data source with URL `http://influxdb2:8086` (the service name inside the Compose network), query language **Flux**, your organisation, and the token.

## Data

| Volume | Contents |
|---|---|
| `influxdb2-data` | the database |
| `influxdb2-config` | bound to [`influxdb2-config/`](influxdb2-config): the InfluxDB CLI configuration (`influx-configs`), written by the first start. It contains the admin token and is git-ignored |
| `grafana-data` | Grafana dashboards and settings |

`docker compose down` keeps the data; `docker compose down -v` deletes it. Initialisation (users, org, buckets) runs only when the database is empty, so after changing the org or buckets, delete the data volume and `influxdb2-config/influx-configs` before starting again.
