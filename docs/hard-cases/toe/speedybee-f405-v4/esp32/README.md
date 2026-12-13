# SpeedyBee ESP32-C3: Firmware Extraction & Flashing

Notes on gaining UART access to the on-board **ESP32-C3** of a SpeedyBee flight controller, forcing it into serial download mode, and dumping its 4 MB flash.

> [!WARNING]
> The ESP32-C3 is **not 5 V tolerant**.
> Set your USB-UART adapter to **3.3 V** logic before connecting anything, or you may damage the chip.
> Power the board for this procedure via the **USB cable only and never a battery.**

## Prerequisites

**Hardware**
- SpeedyBee flight controller (target)
- USB-UART (FTDI) breakout, jumpered to **3.3 V** logic
- Soldering iron and thin (e.g. 30 AWG) wire
- USB cable for board power

**Software**
- [`esptool`](https://github.com/espressif/esptool) ≥ 4.7
- A serial terminal: `screen`, `minicom`, or PuTTY
- [Ghidra](https://ghidra-sre.org/)
- *(optional)* the DroneBridge web flasher, if you intend to reflash

## 1. Wiring

Solder leads to `UART TX`, `UART RX`, `GPIO9`, and `GND`, then connect to the FTDI breakout.
Mind the **TX<->RX crossover** and the **common ground**:

| ESP32-C3 (SpeedyBee) | FTDI breakout |
| -------------------- | ------------- |
| `UART TX`            | `RX`          |
| `UART RX`            | `TX`          |
| `GND`                | `GND`         |
| `GPIO9`              | -> `GND` (momentary, see step 2) |

See this [thread](https://discuss.ardupilot.org/t/kakuteh7v2-esp32-c3-reflash/93836/11) and [image](https://discuss.ardupilot.org/uploads/default/optimized/3X/3/d/3dde490926c2b7d49fd94da49e981dbce8bd24b9_2_500x500.jpeg) for additional guidance.

## 2. Enter serial download mode

`GPIO9` is a **strapping pin**: the ESP32-C3 samples it at reset.
Holding it **low** during power-on forces the ROM into UART download mode instead of booting the application.

1. Open a serial terminal at **115200 baud** on the correct port:
   ```sh
   screen /dev/ttyUSB1 115200
   ```
2. Momentarily connect `GPIO9` to `GND`.
3. Apply power via the USB cable.
4. The terminal should show boot/ROM messages from the ESP chip (confirmation that wiring and levels are correct).
5. Release `GPIO9` and leave it floating.
6. Close the terminal so the serial port is free, then run `esptool` (below) or the DroneBridge web flasher.

## 3. Confirm the chip and flash size

```sh
$ esptool --port /dev/ttyUSB1 flash_id
esptool.py v4.7.0
Serial port /dev/ttyUSB1
Connecting....
Detecting chip type... ESP32-C3
Chip is ESP32-C3 (QFN32) (revision v0.4)
Features: WiFi, BLE, Embedded Flash 4MB (XMC)
Crystal is 40MHz
MAC: 28:37:2f:6b:3a:c0
Uploading stub...
Running stub...
Stub running...
Manufacturer: 20
Device: 4016
Detected flash size: 4MB
Hard resetting via RTS pin...
```

The reported **4 MB** is the read range used in the next step (`0x400000`).

## 4. Dump the firmware

```sh
$ esptool -p /dev/ttyUSB1 -b 115200 read_flash 0 0x400000 speedybee_f405_v4_esp32_firmware.bin
esptool.py v4.7.0
Serial port /dev/ttyUSB1
Connecting...
Detecting chip type... ESP32-C3
Chip is ESP32-C3 (QFN32) (revision v0.4)
Features: WiFi, BLE, Embedded Flash 4MB (XMC)
Crystal is 40MHz
MAC: 28:37:2f:6b:3a:c0
Stub is already running. No upload is necessary.
4194304 (100 %)
4194304 (100 %)
Read 4194304 bytes at 0x00000000 in 388.1 seconds (86.5 kbit/s)...
Hard resetting via RTS pin...
```

## 5. Inspect the image

```sh
$ esptool image_info speedybee_f405_v4_esp32_firmware.bin
esptool.py v4.7.0
File size: 4194304 (bytes)
Detected image type: ESP32-C3
Image version: 1
Entry point: 403ce000
3 segments

Segment 1: len 0x0038c load 0x3fcd6100 file_offs 0x00000018 [DRAM,BYTE_ACCESSIBLE]
Segment 2: len 0x00690 load 0x403ce000 file_offs 0x000003ac [IRAM]
Segment 3: len 0x02354 load 0x403d0000 file_offs 0x00000a44 [IRAM]
Checksum: 67 (valid)
Validation Hash: 0046f4c27f67fcad3c70ca4a0e388ab781e9e8cf04d30a62ec1fd1e5a81dbbd6 (valid)
```

Note the **entry point** (`0x403ce000`) and the **per-segment load addresses**.

## 6. Extract the app partition

The application starts at the default factory offset `0x10000`:

```sh
dd if=speedybee_f405_v4_esp32_firmware.bin of=speedybee_f405_v4_esp32_firmware_app_partition.bin bs=64K skip=1
```

## 7. Load into Ghidra for Reverse Engineering

- **Language:** `RISCV:RV32:LE:default` (the ESP32-C3 is a 32-bit RISC-V core, little-endian).
- **Base address:** `0x403ce000` (the entry point from `esptool image_info`).

## References

- ArduPilot Discourse — *KakuteH7v2 ESP32-C3 reflash*: <https://discuss.ardupilot.org/t/kakuteh7v2-esp32-c3-reflash/93836/11>
