#!/usr/bin/env python

import asyncio
import sys
import time
from optparse import OptionParser

from influxdb_client import Point
from influxdb_client.client.influxdb_client_async import InfluxDBClientAsync

from pymavlink import mavutil


def handle_heartbeat(msg):
    mode = mavutil.mode_string_v10(msg)
    is_armed = msg.base_mode & mavutil.mavlink.MAV_MODE_FLAG_SAFETY_ARMED
    is_enabled = msg.base_mode & mavutil.mavlink.MAV_MODE_FLAG_GUIDED_ENABLED


def handle_rc_raw(msg):
    channels = (
        msg.chan1_raw,
        msg.chan2_raw,
        msg.chan3_raw,
        msg.chan4_raw,
        msg.chan5_raw,
        msg.chan6_raw,
        msg.chan7_raw,
        msg.chan8_raw,
    )


async def handle_hud(msg, point_buffer):
    # hud_data = (
    #     msg.airspeed,
    #     msg.groundspeed,
    #     msg.heading,
    #     msg.throttle,
    #     msg.alt,
    #     msg.climb,
    # )
    # print("Aspd\tGspd\tHead\tThro\tAlt\tClimb")
    # print("%0.2f\t%0.2f\t%0.2f\t%0.2f\t%0.2f\t%0.2f" % hud_data)
    p = (
        Point("mavlink")
        .field("airspeed", msg.airspeed)
        .field("groundspeed", msg.groundspeed)
        .field("heading", msg.heading)
        .field("throttle", msg.throttle)
        .field("alt", msg.alt)
        .field("climb", msg.climb)
        .tag("target", "speedybee405v4")
    )
    point_buffer.append(p)
    # await influxdb_client.write_api().write(bucket="mavlink", record=p)


async def handle_attitude(msg, point_buffer):
    # attitude_data = (
    #     msg.roll,
    #     msg.pitch,
    #     msg.yaw,
    #     msg.rollspeed,
    #     msg.pitchspeed,
    #     msg.yawspeed,
    # )
    # print("Roll\tPit\tYaw\tRSpd\tPSpd\tYSpd")
    # print("%0.2f\t%0.2f\t%0.2f\t%0.2f\t%0.2f\t%0.2f\t" % attitude_data)
    p = (
        Point("mavlink")
        .field("roll", msg.roll)
        .field("pitch", msg.pitch)
        .field("yaw", msg.yaw)
        .field("rollspeed", msg.rollspeed)
        .field("pitchspeed", msg.pitchspeed)
        .field("yawspeed", msg.yawspeed)
        .tag("target", "speedybee405v4")
    )
    point_buffer.append(p)
    # await influxdb_client.write_api().write(bucket="mavlink", record=p)


async def read_loop(m, influxdb_client, show_messages=False):

    point_buffer = []
    last_flush = time.time()
    flush_interval = 1  # seconds
    # Flush sooner if we collect this many
    max_points = 1000
    write_api = influxdb_client.write_api()
    try:
        while True:
            # Obtain a MAVLink message
            # Offload `recv_match()` to a thread
            msg = await asyncio.to_thread(m.recv_match, blocking=False)
            if msg is None:
                # Don't abuse the CPU by running the loop at maximum speed
                await asyncio.sleep(0.001)
                continue

            # handle the message based on its type
            msg_type = msg.get_type()
            if show_messages and msg_type != "BAD_DATA":
                print(msg)
            if msg_type == "BAD_DATA":
                if mavutil.all_printable(msg.data):
                    # sys.stdout.write(msg.data)
                    # sys.stdout.flush()
                    print(msg.data)
            elif msg_type == "RC_CHANNELS_RAW":
                handle_rc_raw(msg)
            elif msg_type == "HEARTBEAT":
                handle_heartbeat(msg)
            elif msg_type == "VFR_HUD":
                await handle_hud(msg, point_buffer)
            elif msg_type == "ATTITUDE":
                await handle_attitude(msg, point_buffer)

            # Flush if interval or buffer limit reached
            now = time.time()
            if (now - last_flush > flush_interval) or (len(point_buffer) >= max_points):
                if point_buffer:
                    try:
                        await write_api.write(bucket="groundtruth", record=point_buffer)
                    except Exception as e:
                        print(f"[WARN] Failed to write to InfluxDB: {e}")
                    point_buffer.clear()
                    last_flush = now
            # Don't abuse the CPU by running the loop at maximum speed
            await asyncio.sleep(0.001)
    except asyncio.CancelledError:
        pass
    except KeyboardInterrupt:
        print("Shutting down gracefully...")
    finally:
        m.close()
        print("Closed MAVLink connection.")


async def main():

    # read command line options
    parser = OptionParser("mavlink.py [options]")
    parser.add_option(
        "--baudrate",
        dest="baudrate",
        type="int",
        help="master port baud rate",
        default=115200,
    )
    parser.add_option("--device", dest="device", default=None, help="serial device")
    parser.add_option(
        "--rate", dest="rate", default=4, type="int", help="requested stream rate"
    )
    parser.add_option(
        "--source-system",
        dest="SOURCE_SYSTEM",
        type="int",
        default=255,
        help="MAVLink source system for this GCS",
    )
    parser.add_option(
        "--showmessages",
        dest="showmessages",
        action="store_true",
        help="show incoming messages",
        default=False,
    )
    opts, args = parser.parse_args()

    if opts.device is None:
        print("You must specify a serial device")
        sys.exit(1)

    # create a mavlink serial instance
    master = mavutil.mavlink_connection(opts.device, baud=opts.baudrate)

    # wait for the heartbeat msg to find the system ID
    master.wait_heartbeat()

    # request data to be sent at the given rate
    master.mav.request_data_stream_send(
        master.target_system,
        master.target_component,
        mavutil.mavlink.MAV_DATA_STREAM_ALL,
        opts.rate,
        1,
    )

    async with InfluxDBClientAsync.from_config_file("config.toml") as influxdb_client:
        # use the client to access the necessary APIs
        # enter the data loop
        await read_loop(master, influxdb_client, opts.showmessages)


if __name__ == "__main__":
    asyncio.run(main())
