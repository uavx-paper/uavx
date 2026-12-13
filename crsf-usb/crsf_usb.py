#!/usr/bin/env python

import argparse
import atexit
import os
import time
from datetime import datetime, timezone
from operator import contains
from typing import Container

import serial

try:
    from crsf_parser import CRSFParser, PacketValidationStatus
    from crsf_parser.handling import crsf_build_frame
    from crsf_parser.payloads import PacketsTypes
except ModuleNotFoundError:
    CRSFParser = None
    PacketValidationStatus = object
    PacketsTypes = None
    crsf_build_frame = None

# See: https://github.com/tbs-fpv/tbs-crsf-spec/blob/main/crsf.md
# CRSF Broadcast Frame (sync bytes <= 0x27 )
# Offset |        Usage        | CRC | Comment
#   0    |      sync byte      | No  | uint8, e.g. 0xEE -> to TX module, 0xC8 -> to FC, 0xEC -> FC to RX
#   1    |    frame length     | No  | uint8, entire frame size -2 (allowed values: 2-62)
#   2    |         type        | Yes | uint8, e.g. 0x02 -> GPS data
#   3    |       payload       | Yes | payload with length n bytes
#  n+4   |      checksum       | No  | uint8, basic CRC8 using polynomial 0xD5 (-> DVB-S2)

# CRSF Extended Frame (sync bytes >= 0x28 )
# Offset |        Usage        | CRC | Comment
#   0    |      sync byte      | No  | uint8, e.g. 0xEE -> to TX module, 0xC8 -> to FC, 0xEC -> FC to RX
#   1    |    frame length     | No  | uint8, entire frame size -2 (allowed values: 2-62)
#   2    |         type        | Yes | uint8, e.g. 0x02 -> GPS data
#   3    | destination address | Yes | uint8, e.g. 0xC8 -> Flight Controller
#   4    |    origin address   | Yes | uint8, e.g. 0xEA -> Remote Control
#   5    |       payload       | Yes | payload with length n bytes
#  n+6   |      checksum       | No  | uint8, basic CRC8 using polynomial 0xD5 (-> DVB-S2)


def calculate_DVB_S2_checksum(data) -> int:
    checksum = 0x00
    for byte in data:
        checksum ^= byte
        for _ in range(8):
            if checksum & 0x80:
                checksum = (checksum << 1) ^ 0xD5
            else:
                checksum <<= 1
            checksum &= 0xFF
    return checksum


def pack(rcChannelValues: list[int]) -> list[int]:
    packedValues = [0] * 22
    tempValues = [0] * 16 * 11
    if len(rcChannelValues) == 16:
        if min(rcChannelValues) >= 1000 and max(rcChannelValues) <= 2000:
            # Here we encode the 16 channels of 11 bits into 22 bytes of 8 bits
            # More about this here: https://github.com/tbs-fpv/tbs-crsf-spec/blob/main/crsf.md#0x16-rc-channels-packed-payload
            # As a first step, we map all channel values according to the CRSF specification and string them into one large binary array of 16*11 = 176 bits
            # NOTE: PAY ATTENTION TO WHAT MAPPING THE TRANSMITTER USES! More about this topic here: https://www.expresslrs.org/software/switch-config/
            for index, channelValue in enumerate(reversed(rcChannelValues)):
                tempValues[index * 11 : (index + 1) * 11] = (
                    f"{int(round((channelValue - 1500) * 8 / 5 + 992, 0)):011b}"
                )
            tempValues = "".join(tempValues)
            # Then we segment this array into 22 bytes of 8 bits each and transform the binary values into INTs
            for index in range(len(packedValues)):
                packedValues[index] = int(tempValues[index * 8 : (index + 1) * 8], 2)
            packedValues = list(reversed(packedValues))
        else:
            print("There is a channel with invalid value (valid range: 1000-2000)")
    else:
        print("There are not 16 channels in this list")
    return packedValues


def createMessage(syncByte: int, messageType: int, payload: list[int]) -> list[int]:
    message = (len(payload) + 4) * [0]
    message[0] = int(syncByte)
    message[1] = int(len(payload) + 2)
    message[2] = int(messageType)
    message[3:-1] = payload
    message[-1] = calculate_DVB_S2_checksum(message[2:-1])
    return message


# NOTE: The `--flight-throttle` / `--flight-hold` knobs let the flight phase hold a steady throttle for as long as needed.
# For example, to keep a constant, non-zero throttle across a whole attack window while verifying an interceptor.
parser = argparse.ArgumentParser(
    description="Generate CRSF RC frames over USB serial: arm the FC and drive a "
    "scripted throttle profile (pre-arm, arm, ramp up, steady flight hold, ramp "
    "down, disarm)."
)
parser.add_argument(
    "--port",
    default=os.environ.get("ELRS_SERIAL_PORT", "/dev/ttyUSB1"),
    help="serial device of the ELRS TX (default: $ELRS_SERIAL_PORT or /dev/ttyUSB1)",
)
parser.add_argument(
    "--baud",
    type=int,
    default=int(os.environ.get("ELRS_BAUD_RATE", "115200")),
    help="serial baud rate (default: $ELRS_BAUD_RATE or 115200)",
)
parser.add_argument(
    "--flight-throttle",
    type=int,
    default=1600,
    help="steady throttle held during the flight phase, in CRSF us (1000-2000; "
    "default: 1600)",
)
parser.add_argument(
    "--flight-hold",
    type=float,
    default=15.0,
    help="seconds to hold the steady flight throttle; increase to span a longer "
    "attack window (e.g. 60) (default: 15.0)",
)
parser.add_argument(
    "--profile",
    choices=["flight", "golden"],
    default="flight",
    help="post-arm input profile: 'flight' (original: hold a steady throttle for "
    "--flight-hold s) or 'golden' (deterministic golden-run stimulus: a throttle "
    "staircase with interleaved roll/pitch/yaw doublets). Use 'golden' for "
    "reference/attack runs so the input is replayed identically across runs and the "
    "golden-run comparison sees the ToE's response, not pilot variance. Start the "
    "UAVx run so its warmup completes near the staircase start; the deterministic "
    "input also lets the analysis align runs on the recorded channels post hoc "
    "(default: flight).",
)
parser.add_argument(
    "--staircase",
    default="20,40,60,40,20",
    help="golden profile: comma-separated throttle levels in %% (0-100), each held "
    "--step-dur seconds (default: 20,40,60,40,20)",
)
parser.add_argument(
    "--step-dur",
    type=float,
    default=8.0,
    help="golden profile: seconds to hold each throttle staircase level (default: 8.0)",
)
parser.add_argument(
    "--doublet-period",
    type=float,
    default=2.0,
    help="golden profile: seconds between the start of successive attitude doublets, "
    "which rotate roll -> pitch -> yaw (default: 2.0)",
)
parser.add_argument(
    "--doublet-width",
    type=float,
    default=0.4,
    help="golden profile: seconds of EACH half of a doublet (+dev then -dev); the "
    "full doublet lasts 2x this (default: 0.4)",
)
parser.add_argument(
    "--doublet-amp",
    type=float,
    default=20.0,
    help="golden profile: attitude doublet amplitude as %% of full stick deflection "
    "from centre (default: 20.0 -> +/-100 us around 1500)",
)
parser.add_argument(
    "--log-file",
    default=None,
    help="append timestamped phase-transition events to this file (in addition to "
    "printing them); use it to record when each run started/stopped for aligning "
    "with the InfluxDB export (default: stdout only)",
)
args = parser.parse_args()

# Set the serial device
SERIAL_PORT = args.port
# Set the baud rate
BAUD_RATE = args.baud
serialTransmitter = serial.Serial(SERIAL_PORT, BAUD_RATE)

_lasttimeWrite = time.monotonic()
dtWrite = 0.004  # in seconds -> ~250Hz
# dtWrite = 0.1	# in seconds -> ~1Hz
syncByte = 0xC8
frameLength = 22 + 2
messageType = 0x16


def print_frame(frame: Container, status: PacketValidationStatus) -> None:
    print(f"""
    {status}
    {frame}
    """)


crsf_parser = CRSFParser(print_frame) if CRSFParser else None

# Standard AETR (Aileron, Elevator, Throttle, Rudder) channel order: Roll, Pitch, Throttle, Yaw, then AUX1-AUX12
ROLL, PITCH, THROTTLE, YAW, AUX1, AUX2 = 0, 1, 2, 3, 4, 5

CENTER = 1500
THROTTLE_DISARMED = 1000  # motor-stop throttle
ANGLE_MODE_ON = 2000  # AUX1 range on the FC is configured as 1500-2000
ARMED = 2000  # AUX2 range on the FC is configured as 1800-2100
DISARMED = 1000

# The FC requires a stream of valid low-throttle frames before it will accept an arm command (runaway-takeoff / arming safety check).
# It also will not let throttle rise above zero until it has seen the drone armed with throttle-zero for a while  (runaway-takeoff-prevention deactivation delay),
# so the post-arm hold below must stay armed + throttle-zero for several seconds before the ramp-up starts.
PRE_ARM_DURATION = 10.0  # seconds
ARM_HOLD_DURATION = (
    5.0  # seconds to hold armed + throttle-zero before throttle is allowed up
)
THROTTLE_RAMP_UP_DURATION = (
    5.0  # seconds to ramp throttle from disarmed to flight throttle
)
FLIGHT_THROTTLE = args.flight_throttle
FLIGHT_HOLD_DURATION = args.flight_hold  # seconds to hold flight throttle
THROTTLE_RAMP_DOWN_DURATION = 3.0  # seconds to ramp throttle back down before disarming

# ---- Golden-run input profile (deterministic; enabled by --profile golden) ---
# A fixed, replayable stimulus so reference (no-attack) and attack runs share an identical input -> the golden-run comparison sees the ToE's RESPONSE, not pilot variance.
# Throttle walks a staircase (each level held --step-dur s) while attitude doublets rotate through roll -> pitch -> yaw, so all four RC channels move and the DShot mix has structure for a value/timing attack to perturb.
PROFILE = args.profile


def _pct_to_throttle_us(pct: float) -> int:
    # throttle 0..100 % -> 1000..2000 us (20 % -> 1200, 60 % -> 1600)
    return round(THROTTLE_DISARMED + max(0.0, min(pct, 100.0)) / 100.0 * 1000)


STAIRCASE = [
    _pct_to_throttle_us(float(p)) for p in args.staircase.split(",") if p.strip()
]
STEP_DUR = args.step_dur
PROFILE_DURATION = len(STAIRCASE) * STEP_DUR  # total staircase length, seconds
DOUBLET_PERIOD = args.doublet_period  # start-to-start spacing of doublets
DOUBLET_HALF = args.doublet_width  # seconds of each half (+dev, then -dev)
DOUBLET_AMP = round(args.doublet_amp / 100.0 * 500)  # % of full deflection (+/-500 us)
DOUBLET_AXES = [ROLL, PITCH, YAW]  # rotate the doublet through these
# In golden mode, the ramp-up settles at the first staircase level (not the steady FLIGHT_THROTTLE) so the transition into the staircase is smooth.
FIRST_FLIGHT_THROTTLE = (
    STAIRCASE[0] if PROFILE == "golden" and STAIRCASE else FLIGHT_THROTTLE
)

rcChannelValues = [CENTER] * 16
rcChannelValues[THROTTLE] = THROTTLE_DISARMED
rcChannelValues[AUX1] = ANGLE_MODE_ON
rcChannelValues[AUX2] = DISARMED

# ---- Timestamped event log --------------------------------------------------
# Print each phase transition with a wall-clock timestamp so you know exactly when a run (and, in golden mode, the staircase) started and stopped, and can slice/align it in the InfluxDB export.
# UTC is logged first because InfluxDB `_time` is UTC; the local time is shown in parentheses for convenience.
_log_fh = open(args.log_file, "a") if args.log_file else None


def log_event(msg: str) -> None:
    now_utc = datetime.now(timezone.utc)
    now_local = now_utc.astimezone()
    line = (
        f"[{now_utc.strftime('%Y-%m-%dT%H:%M:%S.%f')[:-3]}Z] "
        f"(local {now_local.strftime('%H:%M:%S.%f')[:-3]}) {msg}"
    )
    print(line, flush=True)
    if _log_fh:
        _log_fh.write(line + "\n")
        _log_fh.flush()


log_event(f"crsf_usb START | profile={PROFILE} | port={SERIAL_PORT}@{BAUD_RATE}")
if PROFILE == "golden":
    log_event(
        f"golden profile | staircase(us)={STAIRCASE} step={STEP_DUR}s "
        f"total={PROFILE_DURATION}s | doublet period={DOUBLET_PERIOD}s "
        f"half={DOUBLET_HALF}s amp=+/-{DOUBLET_AMP}us axes=roll,pitch,yaw"
    )

# Log a STOP event whenever the process exits (normal exit or Ctrl-C), so the run's end time is recorded too.
# Runs on unhandled KeyboardInterrupt.
atexit.register(lambda: log_event("crsf_usb STOP"))

phase = "pre_arm"
phaseStart = time.monotonic()
log_event(f"phase -> {phase}")
# Throttle to ramp down FROM when the flight/profile phase ends (the golden staircase ends below FLIGHT_THROTTLE, so capture the actual last value).
ramp_down_start = FLIGHT_THROTTLE

input = bytearray()
while True:
    now = time.monotonic()
    if now - _lasttimeWrite >= dtWrite:
        _lasttimeWrite = now
        elapsed = now - phaseStart
        prev_phase = phase

        if phase == "pre_arm":
            rcChannelValues[THROTTLE] = THROTTLE_DISARMED
            rcChannelValues[AUX2] = DISARMED
            if elapsed >= PRE_ARM_DURATION:
                phase = "arm"
                phaseStart = now

        elif phase == "arm":
            rcChannelValues[THROTTLE] = THROTTLE_DISARMED
            rcChannelValues[AUX2] = ARMED
            if elapsed >= ARM_HOLD_DURATION:
                phase = "throttle_up"
                phaseStart = now

        elif phase == "throttle_up":
            fraction = min(elapsed / THROTTLE_RAMP_UP_DURATION, 1.0)
            rcChannelValues[THROTTLE] = round(
                THROTTLE_DISARMED
                + fraction * (FIRST_FLIGHT_THROTTLE - THROTTLE_DISARMED)
            )
            if fraction >= 1.0:
                phase = "flight"
                phaseStart = now

        elif phase == "flight":
            if PROFILE == "golden":
                # Deterministic golden-run stimulus. Throttle staircase:
                t = elapsed
                step_idx = min(int(t // STEP_DUR), len(STAIRCASE) - 1)
                rcChannelValues[THROTTLE] = STAIRCASE[step_idx]
                # Rotating attitude doublet:
                # Centre every axis, then deflect the currently-active one +dev (first half) / -dev (second half), resting at centre for the remainder of each DOUBLET_PERIOD.
                rcChannelValues[ROLL] = CENTER
                rcChannelValues[PITCH] = CENTER
                rcChannelValues[YAW] = CENTER
                dbl_idx = int(t // DOUBLET_PERIOD)
                dbl_t = t - dbl_idx * DOUBLET_PERIOD
                axis = DOUBLET_AXES[dbl_idx % len(DOUBLET_AXES)]
                if dbl_t < DOUBLET_HALF:
                    rcChannelValues[axis] = CENTER + DOUBLET_AMP
                elif dbl_t < 2 * DOUBLET_HALF:
                    rcChannelValues[axis] = CENTER - DOUBLET_AMP
                hold_done = elapsed >= PROFILE_DURATION
            else:
                rcChannelValues[THROTTLE] = FLIGHT_THROTTLE
                hold_done = elapsed >= FLIGHT_HOLD_DURATION
            if hold_done:
                # Re-centre attitude and ramp down from wherever throttle ended.
                rcChannelValues[ROLL] = CENTER
                rcChannelValues[PITCH] = CENTER
                rcChannelValues[YAW] = CENTER
                ramp_down_start = rcChannelValues[THROTTLE]
                phase = "throttle_down"
                phaseStart = now

        elif phase == "throttle_down":
            fraction = min(elapsed / THROTTLE_RAMP_DOWN_DURATION, 1.0)
            rcChannelValues[THROTTLE] = round(
                ramp_down_start + fraction * (THROTTLE_DISARMED - ramp_down_start)
            )
            if fraction >= 1.0:
                phase = "disarm"
                phaseStart = now

        elif phase == "disarm":
            rcChannelValues[THROTTLE] = THROTTLE_DISARMED
            rcChannelValues[AUX2] = DISARMED

        if phase != prev_phase:
            note = ""
            if PROFILE == "golden" and phase == "flight":
                note = "  <-- GOLDEN STAIRCASE START (alignment anchor)"
            elif PROFILE == "golden" and phase == "throttle_down":
                note = "  <-- golden staircase end"
            log_event(f"phase -> {phase}{note}")

        payload = pack(rcChannelValues)
        message = createMessage(syncByte, messageType, payload)
        serialTransmitter.write(message)

        if crsf_build_frame:
            frame = crsf_build_frame(
                PacketsTypes.HEARTBEAT,
                {"origin_device_address": 0x3C},
            )
            serialTransmitter.write(frame)

    if serialTransmitter.inWaiting() > 0:
        data = serialTransmitter.read(serialTransmitter.inWaiting())
        input.extend(data)
        if crsf_parser:
            crsf_parser.parse_stream(input)
