add_executable(irc_tramp)

option(USE_DEBUG "Enable debug mode" OFF)

if(USE_DEBUG)
        # NOTE: `target_compile_definitions` must be called after the target is created
        target_compile_definitions(irc_tramp PRIVATE DEBUG=1)
endif()

pico_generate_pio_header(irc_tramp ${CMAKE_CURRENT_LIST_DIR}/tramp_uart.pio)

target_sources(irc_tramp PRIVATE ${CMAKE_CURRENT_LIST_DIR}/irc_tramp.cpp)

target_include_directories(irc_tramp PRIVATE ${CMAKE_CURRENT_LIST_DIR}/../../common)

target_link_libraries(irc_tramp PRIVATE
        pico_stdlib
        hardware_pio
        pico_stdio_uart
        hardware_clocks
)

pico_enable_stdio_usb(irc_tramp 1)
pico_enable_stdio_uart(irc_tramp 0)

pico_add_extra_outputs(irc_tramp)
