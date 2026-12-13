#!/usr/bin/env python

from __future__ import print_function

import asyncio
import logging
import threading
import time

import google.protobuf.empty_pb2
import grpc
import server_pb2 as server_pb2
import server_pb2_grpc as server_pb2_grpc
from influxdb_client import Point, WritePrecision
from influxdb_client.client.influxdb_client_async import InfluxDBClientAsync

GRPC_OPTIONS = [
    # Send keepalive ping every 30 seconds
    ("grpc.keepalive_time_ms", 30000),
    # Wait 10 seconds for ping ack before considering the connection dead
    (
        "grpc.keepalive_timeout_ms",
        10000,
    ),
    # Allow keepalive pings even when there are no calls
    (
        "grpc.keepalive_permit_without_calls",
        True,
    ),
    # Minimum allowed time between pings
    (
        "grpc.http2.min_time_between_pings_ms",
        30000,
    ),
    # Minimum allowed time between pings with no data
    (
        "grpc.http2.min_ping_interval_without_data_ms",
        30000,
    ),
]


def get_scaled_value(x, invert=False):
    scaled = ((x + 32768) / 65536) * 100
    return 100 - scaled if invert else scaled


async def listen_to_stream_and_write_to_influxdb(channel):
    async with InfluxDBClientAsync.from_config_file("config.toml") as influxdb_client:
        write_api = influxdb_client.write_api()
        stub = server_pb2_grpc.JoystickControlStub(channel)
        empty_request = google.protobuf.empty_pb2.Empty()
        point_buffer = []
        try:
            get_gamepads_result = await stub.getGamepads(empty_request)
            if get_gamepads_result is None:
                print("Error: No gamepad connected")
                return

            gamepad_stream = stub.getGamepadStream(get_gamepads_result)

            print("Receiving gamepad data...")

            last_flush = time.time()
            flush_interval = 1  # seconds
            # Flush sooner if we collect this many
            max_points = 1000

            # Iterate through the stream
            async for input in gamepad_stream:
                for state in input.inputs_states:
                    # We want to skip buttons
                    if state.type == server_pb2.GamepadInputType.BUTTON:
                        continue

                    name = None
                    invert = False
                    if state.index == 1:
                        name = "throttle"
                        invert = True
                    elif state.index == 0:
                        name = "yaw"
                    elif state.index == 4:
                        name = "pitch"
                    elif state.index == 3:
                        name = "roll"

                    if name:
                        value = get_scaled_value(state.value, invert)
                        # print(f"{name.capitalize()}: {value:0.2f}")
                        p = (
                            Point("gamepad")
                            .field(name, value)
                            .time(time.time_ns(), WritePrecision.NS)
                        )
                        point_buffer.append(p)

                # Flush if interval or buffer limit reached
                now = time.time()
                if (now - last_flush > flush_interval) or (
                    len(point_buffer) >= max_points
                ):
                    if point_buffer:
                        try:
                            await write_api.write(
                                bucket="groundtruth", record=point_buffer
                            )
                        except Exception as e:
                            print(f"[WARN] Failed to write to InfluxDB: {e}")
                        point_buffer.clear()
                        last_flush = now

        except grpc.aio.AioRpcError as e:
            print(f"gRPC error: {e.code()} - {e.details()}")
        except Exception as e:
            print(f"Unhandled exception: {e}")
        finally:
            if point_buffer:
                try:
                    await write_api.write(bucket="groundtruth", record=point_buffer)
                except Exception as e:
                    print(f"[WARN] Failed to write final batch to InfluxDB: {e}")


async def main():
    async with grpc.aio.insecure_channel("localhost:10000", GRPC_OPTIONS) as channel:
        await listen_to_stream_and_write_to_influxdb(
            channel,
        )


if __name__ == "__main__":
    logging.basicConfig(level=logging.INFO)
    asyncio.run(main())
