# Power Control

Service that switches the ToE's power supply by driving a designated BCM GPIO pin on the Raspberry Pi (e.g., to a solid-state relay). 
It lets the operator power-cycle the UAV remotely.

The service exposes a Unix domain socket.
Clients connect, send a single JSON command, and receive a single JSON response. 
Multiple clients may connect concurrently; access to the GPIO pin is serialized internally.

## Behavior
- On startup, any stale socket file at `SOCKET_PATH` is removed and a fresh Unix domain socket is bound in its place.
- The configured BCM GPIO pin is initialised with retries (`INIT_GPIO_MAX_RETRIES`, `INIT_GPIO_RETRY_DELAY_SECS`) and then driven **high** (the drone is powered on by default).
- The service then accepts client connections in a loop. Each connection handles exactly one request/response pair before closing:
  - `SetPower { state: On }` — drives the pin high and returns the new state.
  - `SetPower { state: Off }` — drives the pin low and returns the new state.
  - `Status` — returns the current pin state without changing it.
- Requests and responses are newline-terminated JSON.
The exact `Command` and `Response` shapes are defined in the `power_control_shared` crate.

## Configuration

All configuration is done through environment variables; all four are required.
The service does not load a `.env` file itself, so export the variables before starting it (e.g., `set -a; . ./.env; set +a`, or `EnvironmentFile=` in a systemd unit). Example `.env`:

```sh
# BCM pin number for drone power control
RPI_POWER_BCM_GPIO_NR=17

# Path to the Unix domain socket used for IPC
SOCKET_PATH=/tmp/drone-power.sock

# How many times to retry GPIO initialization before giving up
INIT_GPIO_MAX_RETRIES=3

# Seconds to wait between each retry
INIT_GPIO_RETRY_DELAY_SECS=2
```

## Build

```sh
cd power-control
cargo build --release
```

The shared `Command`/`Response` types are in [`power-control-shared/`](power-control-shared).

## Example

Turn the power off:

```sh
$ echo "{\"cmd\": \"set_power\", \"state\": \"off\"}" | socat - UNIX-CONNECT:/tmp/drone-power.sock
```

Turn the power on:

```sh
$ echo "{\"cmd\": \"set_power\", \"state\": \"on\"}" | socat - UNIX-CONNECT:/tmp/drone-power.sock
```

Retrieve the power status:

```sh
$ echo "{\"cmd\": \"status\"}" | socat - UNIX-CONNECT:/tmp/drone-power.sock
```

Responses are a single JSON line, e.g.:

```json
{"status":"state","state":"off"}
{"status":"error","message":"..."}
```
