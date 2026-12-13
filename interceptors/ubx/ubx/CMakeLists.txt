add_executable(ubx)

option(USE_DEBUG "Enable debug mode" OFF)

if(USE_DEBUG)
        # NOTE: `target_compile_definitions` must be called after the target is created
        target_compile_definitions(ubx PRIVATE DEBUG=1)
endif()

pico_generate_pio_header(ubx ${CMAKE_CURRENT_LIST_DIR}/passthrough.pio)
pico_generate_pio_header(ubx ${CMAKE_CURRENT_LIST_DIR}/../../common/uart_rx.pio)
pico_generate_pio_header(ubx ${CMAKE_CURRENT_LIST_DIR}/../../common/uart_tx.pio)

target_sources(ubx PRIVATE ${CMAKE_CURRENT_LIST_DIR}/ubx.cpp)

target_include_directories(ubx PRIVATE ${CMAKE_CURRENT_LIST_DIR}/../../common)

target_link_libraries(ubx PRIVATE
        pico_stdlib
        hardware_pio
        hardware_dma
        pico_stdio_uart
        hardware_clocks
)

pico_enable_stdio_usb(ubx 1)
# USB-CDC only:
# The default UART stdio pins (GP0/GP1) are data lines here, and control input must come solely from USB.
pico_enable_stdio_uart(ubx 0)

pico_add_extra_outputs(ubx)
