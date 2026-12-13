add_executable(rpm_power_draw_led)

option(USE_DEBUG "Enable debug mode" OFF)

if(USE_DEBUG)
        # NOTE: `target_compile_definitions` must be called after the target is created
        target_compile_definitions(rpm_power_draw_led PRIVATE DEBUG=1)
endif()

pico_generate_pio_header(rpm_power_draw_led ${CMAKE_CURRENT_LIST_DIR}/quadrature_encoder.pio)
pico_generate_pio_header(rpm_power_draw_led ${CMAKE_CURRENT_LIST_DIR}/ws2812.pio)

target_sources(rpm_power_draw_led PRIVATE ${CMAKE_CURRENT_LIST_DIR}/rpm_power_draw_led.c)

target_link_libraries(rpm_power_draw_led PRIVATE
        pico_stdlib
        hardware_pio
        hardware_i2c
)

# Binary packets must not be mangled by LF -> CRLF translation.
# This makes the drivers come up with translation already off, closing the
# window between stdio_init_all() and disable_stdio_crlf_translation().
target_compile_definitions(rpm_power_draw_led PRIVATE PICO_STDIO_DEFAULT_CRLF=0)

pico_enable_stdio_uart(rpm_power_draw_led 0)
# Flip this, if you want to read the output via USB
pico_enable_stdio_usb(rpm_power_draw_led 1)

pico_add_extra_outputs(rpm_power_draw_led)
