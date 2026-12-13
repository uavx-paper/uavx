add_executable(crsf)

option(USE_DEBUG "Enable debug mode" OFF)

if(USE_DEBUG)
        # NOTE: `target_compile_definitions` must be called after the target is created
        target_compile_definitions(crsf PRIVATE DEBUG=1)
endif()

pico_generate_pio_header(crsf ${CMAKE_CURRENT_LIST_DIR}/passthrough.pio)
pico_generate_pio_header(crsf ${CMAKE_CURRENT_LIST_DIR}/../../common/uart_rx.pio)
pico_generate_pio_header(crsf ${CMAKE_CURRENT_LIST_DIR}/../../common/uart_tx.pio)

target_sources(crsf PRIVATE ${CMAKE_CURRENT_LIST_DIR}/crsf.cpp)

target_include_directories(crsf PRIVATE ${CMAKE_CURRENT_LIST_DIR}/../../common)

target_link_libraries(crsf PRIVATE
        pico_stdlib
        hardware_pio
        hardware_dma
        pico_stdio_uart
        hardware_clocks
)

pico_enable_stdio_usb(crsf 1)
# USB-CDC only: The default UART stdio pins (GP0/GP1) are data lines here, and control input must come solely from USB.
pico_enable_stdio_uart(crsf 0)

pico_add_extra_outputs(crsf)
