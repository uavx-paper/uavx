#!/bin/bash
# Runs once, on the first start of InfluxDB (DOCKER_INFLUXDB_INIT_MODE=setup), after the initial org, admin user, and the `groundtruth` bucket have been created.
#
# Creates the remaining buckets the UAVx services write to:
#   interceptors  <- uavx orchestrator (default of INFLUX_BUCKET)
#   groundtruth   <- gamepad, rpm-power-telemetry, mavlink (created by DOCKER_INFLUXDB_INIT_BUCKET)
set -euo pipefail

# No --token: the CLI config written during setup already holds the admin token.
# (Compose passes the token only as DOCKER_INFLUXDB_INIT_ADMIN_TOKEN_FILE, so the plain variable is unset here.)
influx bucket create \
    --name interceptors \
    --org "${DOCKER_INFLUXDB_INIT_ORG}"
