cmake_minimum_required(VERSION 3.13...3.27)

# initialize pico-sdk from submodule
# note: this must happen before project()
include(pico-sdk/pico_sdk_init.cmake)

project(my_project)

# Telemetry must be best-effort: Never let a full USB-CDC TX buffer block the real-time relay/attack loop.
# The default 500 ms stdout flush timeout stalls the main loop, which throttles the delay-queue drain and inflates the injected latency.
# Must be set before `pico_sdk_init()` so it reaches the `pico_stdio_usb` library (created inside `pico_sdk_init`) where the timeout lives.
add_compile_definitions(PICO_STDIO_USB_STDOUT_TIMEOUT_US=0)

# initialize the Raspberry Pi Pico SDK
pico_sdk_init()

# rest of your project
include(./crsf/CMakeLists.txt)
