add_executable(dshot)

option(USE_DEBUG "Enable debug mode" OFF)

if(USE_DEBUG)
        # NOTE: `target_compile_definitions` must be called after the target is created
        target_compile_definitions(dshot PRIVATE DEBUG=1)
endif()

pico_generate_pio_header(dshot ${CMAKE_CURRENT_LIST_DIR}/passthrough.pio)
pico_generate_pio_header(dshot ${CMAKE_CURRENT_LIST_DIR}/decode_passthrough.pio)
pico_generate_pio_header(dshot ${CMAKE_CURRENT_LIST_DIR}/dshot_tx.pio)

target_sources(dshot PRIVATE ${CMAKE_CURRENT_LIST_DIR}/dshot.cpp)

target_include_directories(dshot PRIVATE ${CMAKE_CURRENT_LIST_DIR}/../../common)

target_link_libraries(dshot PRIVATE
        pico_stdlib
        hardware_pio
        hardware_dma
        pico_stdio_uart
        hardware_clocks
)

pico_enable_stdio_usb(dshot 1)
# USB-CDC only: Control input must come solely from USB, not the UART stdio pins.
pico_enable_stdio_uart(dshot 0)

pico_add_extra_outputs(dshot)
