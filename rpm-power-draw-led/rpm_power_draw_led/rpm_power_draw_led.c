#include <stdio.h>
#include <math.h>
#include <string.h>
#include "pico/stdlib.h"
#include "hardware/pio.h"
#include "hardware/timer.h"
#include "hardware/uart.h"
#include "hardware/i2c.h"
#include "hardware/sync.h"

// Needed for the stdio driver structs passed to stdio_set_translate_crlf().
#if LIB_PICO_STDIO_UART
#include "pico/stdio_uart.h"
#endif
#if LIB_PICO_STDIO_USB
#include "pico/stdio_usb.h"
#endif

#include "quadrature_encoder.pio.h"
#include "ws2812.pio.h"

// The number of state machines.
#define SM_COUNT 4
// MAX_STEP_RATE is used to lower the clock of the state machine to save power if the application doesn't require a very high sampling rate.
// Passing zero will set the clock to the maximum.
#define MAX_STEP_RATE 0

// The magic byte used for the RPM array packet. Total length: 19 bytes.
// Byte Index; Description
// 0; Magic Byte
// 1-16; 4 floats (float32, little-endian)
// 17; XOR checksum (over bytes 1..16)
// 18; new line (0x0A)
#define MAGIC_BYTE 0xAA

// The magic byte used for the INA260 power packet. Total length: 15 bytes.
// Byte Index; Description
// 0; Magic Byte
// 1-12; 3 floats (float32, little-endian): bus voltage [V], current [A], power [W]
// 13; XOR checksum (over bytes 1..12)
// 14; new line (0x0A)
#define MAGIC_BYTE_POWER 0xAB

/**
 *  NOTE: Take into consideration if the WS2812 is a RGB or RGBW variant.
 *
 *  If it is RGBW, set IS_RGBW to true and provide 4 bytes per pixel (Red, Green, Blue, White) and use urgbw_u32().
 *
 *  If it is RGB, set IS_RGBW to false and provide 3 bytes per pixel (Red, Green, Blue) and use urgb_u32().
 *
 *  When RGBW is used with urgb_u32(), the White channel will be ignored (off).
 */
#define IS_RGBW false
// The GPIO pin used for the DIN.
#define WS2812_PIN 0
// The number of pixels on the LED.
#define NUM_PIXELS 90
// The brightness of the LED. It must be a value between 0 and 255.
#define LED_BRIGHTNESS 100

// GP0 is the default UART0 TX pin.
// If UART stdio is linked, stdio claims GP0 first and init_ws2812() then steals it back for PIO, so every stdio byte is clocked into the LED data line.
// Build with pico_enable_stdio_uart(<tgt> 0), or move WS2812_PIN.
#if LIB_PICO_STDIO_UART && defined(PICO_DEFAULT_UART_TX_PIN)
#if WS2812_PIN == PICO_DEFAULT_UART_TX_PIN
#warning "WS2812_PIN collides with the default UART TX pin; disable UART stdio or move the LED pin"
#endif
#endif

// ---- INA260 configuration ----
#define INA260_I2C i2c1
#define INA260_SDA_PIN 18
#define INA260_SCL_PIN 19
// I2C bus speed (INA260 supports up to 2.94 MHz; 400 kHz Fast Mode is a safe default)
#define INA260_BAUDRATE (400 * 1000)
// Default slave address with A0 = A1 = GND
#define INA260_ADDR 0x40
// Per-transfer timeout so a stuck bus cannot block the caller forever
#define INA260_TIMEOUT_US 1000

// INA260 register map
#define INA260_REG_CONFIG 0x00
#define INA260_REG_CURRENT 0x01
#define INA260_REG_BUSVOLT 0x02
#define INA260_REG_POWER 0x03
#define INA260_REG_MFG_ID 0xFE

// Fixed LSB weights (from the datasheet)
#define INA260_CURRENT_LSB_A 0.00125f // 1.25 mA / LSB (two's complement)
#define INA260_VOLTAGE_LSB_V 0.00125f // 1.25 mV / LSB
#define INA260_POWER_LSB_W 0.010f // 10 mW / LSB

// Expected content of the manufacturer ID register ("TI")
#define INA260_MFG_ID_VALUE 0x5449

// Last raw return code from a failed I2C transfer, recorded in the read path and reported from the main loop (-1 = PICO_ERROR_GENERIC / NACK, -2 = PICO_ERROR_TIMEOUT).
static int ina260_last_error = 0;
static uint8_t ina260_last_error_reg = 0;

#if DEBUG
static inline void print_debug_rpm(const float *rpms, int sm_count) {
    char buffer[256] = {0};
    char *ptr = buffer;
    size_t remaining = sizeof(buffer);
    int written;

    for (int i = 0; i < sm_count; i++) {
        // Append "rpm_i: value" to the buffer
        written = snprintf(ptr, remaining, "%srpm_%d: %.2f",
                           (i == 0 ? "" : ", "), i, rpms[i]);
        // Move the pointer forward by the amount written
        if (written > 0 && (size_t)written < remaining) {
            ptr += written;
            remaining -= written;
        } else {
            break; // buffer full or error
        }
    }

    // Print the final concatenated string (RPM)
    printf("%s\n", buffer);
}

static inline void print_debug_power(float voltage_v, float current_a, float power_w, bool valid) {
    if (valid) {
        printf("ina260: %.3f V, %.3f A, %.3f W\n", voltage_v, current_a, power_w);
    } else {
        printf("ina260: read failed (reg 0x%02X, ret=%d)\n",
               ina260_last_error_reg, ina260_last_error);
    }
}

#else
static inline void print_debug_rpm(const float *rpms, int sm_count) {
    // Avoid unused parameter warning
    (void)rpms;
    (void)sm_count;
}

static inline void print_debug_power(float voltage_v, float current_a, float power_w, bool valid) {
    // Avoid unused parameter warnings
    (void)voltage_v;
    (void)current_a;
    (void)power_w;
    (void)valid;
}
#endif

static inline void put_pixel(PIO pio, uint sm, uint32_t pixel_grb) {
    pio_sm_put_blocking(pio, sm, pixel_grb << 8u);
}

static inline uint32_t urgb_u32(uint8_t r, uint8_t g, uint8_t b, uint8_t brightness) {
    uint8_t red = (r * brightness) >> 8;
    uint8_t green = (g * brightness) >> 8;
    uint8_t blue = (b * brightness) >> 8;
    return
            ((uint32_t) (red) << 8) |
            ((uint32_t) (green) << 16) |
            (uint32_t) (blue);
}

static inline uint32_t urgbw_u32(uint8_t r, uint8_t g, uint8_t b, uint8_t w) {
    return
            ((uint32_t) (r) << 8) |
            ((uint32_t) (g) << 16) |
            ((uint32_t) (w) << 24) |
            (uint32_t) (b);
}

// Base pin to connect the A phase of the encoder.
// The B phase must be connected to the next pin.
uint encoder_pins[SM_COUNT][2] = {
    {8, 9}, {6, 7}, {2, 3}, {4, 5}
};

// The number of Pulses Per Revolution (PPR) generated on one of its output channels during a full 360-degree rotation of the shaft.
// DPI SWITCH: 0, 0, 0, 0 (maximum RPM: 7500)
const int ppr = 2048;

// With standard quadrature decoding, each PPR value yields four counts per period:
// - A rising edge
// - A falling edge
// - B rising edge
// - B falling edge
// The AMT102-V outputs quadrature signals.
const int counts_per_rev = ppr * 4;

// Touched only by the timer IRQ.
static int old_count[SM_COUNT] = {0};

// ---- IRQ -> main loop handoff ----
// Written by the timer IRQ, read by the main loop under a brief interrupt mask.
static volatile float rpm_pending[SM_COUNT] = {0.0f};
static volatile bool sample_ready = false;
// Set if the main loop was still busy when the next tick arrived.
static volatile uint32_t sample_overruns = 0;

// Sample only once per second (1000 ms)
const int sampling_interval_ms = 1000;

PIO pio_encoder = pio0;
PIO pio_ws2812 = pio1;
uint sm_ws2812 = 0;

// Frame buffer for the LED strip, so the pixel data is computed once per sample rather than rebuilt during the blocking PIO push.
uint32_t led_framebuffer[NUM_PIXELS];

void init_encoders(PIO pio) {
    uint _offset = pio_add_program(pio, &quadrature_encoder_program);
    for (int i = 0; i < SM_COUNT; i++) {
        quadrature_encoder_program_init(pio, i, encoder_pins[i][0], MAX_STEP_RATE);
    }
}

void init_ws2812(PIO pio, uint sm) {
    // This will find a free pio and state machine for our program and load it for us.
    // We use pio_claim_free_sm_and_add_program_for_gpio_range (for_gpio_range variant) so we will get a PIO instance suitable for addressing gpios >= 32 if needed and supported by the hardware.
    uint offset = pio_add_program(pio, &ws2812_program);
    ws2812_program_init(pio, sm, offset, WS2812_PIN, 800000, IS_RGBW);
}

// Disables stdio's LF -> CRLF translation on every active stdio driver.
// Without this, putchar()/putchar_raw() semantics diverge and any payload byte equal to 0x0A would be prefixed with 0x0D, corrupting the binary framing.
static void disable_stdio_crlf_translation(void) {
#if LIB_PICO_STDIO_UART
    stdio_set_translate_crlf(&stdio_uart, false);
#endif
#if LIB_PICO_STDIO_USB
    stdio_set_translate_crlf(&stdio_usb, false);
#endif
}

// Reads a 16-bit big-endian register from the INA260.
// Returns true on success, false on NACK / timeout.
//
// Runs in thread context only (called from the main loop), so the blocking timeouts cannot stall an interrupt handler.
static bool ina260_read_reg16(uint8_t reg, uint16_t *value) {
    uint8_t buf[2];

    // Set the register pointer (no STOP, repeated start follows)
    int ret = i2c_write_timeout_us(INA260_I2C, INA260_ADDR, &reg, 1, true, INA260_TIMEOUT_US);
    if (ret != 1) {
        // Record instead of printing: keeps this path usable from anywhere and keeps one failure from emitting three lines per sample.
        ina260_last_error = ret;
        ina260_last_error_reg = reg;
        return false;
    }

    // Read the register content (MSB first)
    ret = i2c_read_timeout_us(INA260_I2C, INA260_ADDR, buf, 2, false, INA260_TIMEOUT_US);
    if (ret != 2) {
        ina260_last_error = ret;
        ina260_last_error_reg = reg;
        return false;
    }

    *value = ((uint16_t)buf[0] << 8) | buf[1];
    return true;
}

// Reads bus voltage, current and power from the INA260 and converts them to SI units.
// Returns true only if all three registers were read successfully.
static bool ina260_read_measurements(float *voltage_v, float *current_a, float *power_w) {
    uint16_t raw_voltage, raw_current, raw_power;

    if (!ina260_read_reg16(INA260_REG_BUSVOLT, &raw_voltage)) return false;
    if (!ina260_read_reg16(INA260_REG_CURRENT, &raw_current)) return false;
    if (!ina260_read_reg16(INA260_REG_POWER, &raw_power)) return false;

    // Bus voltage and power are unsigned; current is two's complement (negative values indicate current flowing into the IN+ terminal).
    *voltage_v = (float)raw_voltage * INA260_VOLTAGE_LSB_V;
    *current_a = (float)(int16_t)raw_current * INA260_CURRENT_LSB_A;
    *power_w = (float)raw_power * INA260_POWER_LSB_W;

    return true;
}

// Initializes the I2C bus and probes for the INA260.
// Returns true if the manufacturer ID register reads back as expected.
bool init_ina260(void) {
    i2c_init(INA260_I2C, INA260_BAUDRATE);
    gpio_set_function(INA260_SDA_PIN, GPIO_FUNC_I2C);
    gpio_set_function(INA260_SCL_PIN, GPIO_FUNC_I2C);
    gpio_pull_up(INA260_SDA_PIN);
    gpio_pull_up(INA260_SCL_PIN);

    // Sanity check: verify the manufacturer ID register ("TI" = 0x5449)
    uint16_t mfg_id = 0;
    return ina260_read_reg16(INA260_REG_MFG_ID, &mfg_id) && (mfg_id == INA260_MFG_ID_VALUE);
}

// Writes a binary packet to STDOUT:
//   magic | count * float32 (little-endian) | XOR checksum | '\n'
//
// putchar_raw() bypasses stdio's CRLF translation, so payload bytes equal to 0x0A are transmitted verbatim instead of being prefixed with 0x0D.
// The checksum is accumulated during serialisation, which keeps it in lockstep with the bytes actually on the wire.
//
// MUST be called from thread context.
static void send_float_packet(uint8_t magic, const float *values, size_t count) {
    uint8_t checksum = 0;

    putchar_raw(magic);
    for (size_t i = 0; i < count; i++) {
        const uint8_t *b = (const uint8_t *)&values[i];
        for (size_t j = 0; j < sizeof(float); j++) {
            putchar_raw(b[j]);
            checksum ^= b[j];
        }
    }
    putchar_raw(checksum);
    putchar_raw('\n');
}

// Fills the LED frame buffer according to the RPM measurements.
static void update_led_framebuffer(const float *rpms, int sm_encoder_count, uint num_pixels) {
    bool any_motor_active = false;

    for (int i = 0; i < sm_encoder_count; i++) {
        if (fabsf(rpms[i]) > 1.0f) {
            any_motor_active = true;
            break;
        }
    }

    uint32_t color = any_motor_active
        ? urgb_u32(0x00, 0xff, 0, LED_BRIGHTNESS)
        : urgb_u32(0xff, 0, 0, LED_BRIGHTNESS);

    for (uint i = 0; i < num_pixels; i++) {
        led_framebuffer[i] = color;
    }
}

// Pushes the frame buffer out to the strip.
static void flush_led_framebuffer(uint num_pixels) {
    // WS2812 requires a reset (latch) gap.
    // It's better to reset before the next frame begins (otherwise this may skip pixel 0).
    sleep_us(60);

    for (uint i = 0; i < num_pixels; i++) {
        put_pixel(pio_ws2812, sm_ws2812, led_framebuffer[i]);
    }
}

// Timer IRQ. Deliberately does nothing that can block.
// Encoder counters are plain register reads, and the result is handed to the main loop via rpm_pending / sample_ready.
bool rpm_timer_callback(__unused struct repeating_timer *t) {

    if (sample_ready) {
        // The main loop has not consumed the previous sample yet.
        // Overwrite it (freshest data wins) but keep a count so the condition is visible.
        sample_overruns++;
    }

    for (int i = 0; i < SM_COUNT; i++) {
        // NOTE: thanks to two's complement arithmetic delta will always be correct even when new_value wraps around MAXINT / MININT
        int new_count = quadrature_encoder_get_count(pio_encoder, i);
        // Forward movement: delta > 0, positive RPM
        // Reverse movement: delta < 0, negative RPM
        int delta = new_count - old_count[i];
        old_count[i] = new_count;

        // Conversion to RPM
        // This formula incorporates scaling for arbitrary sampling intervals
        rpm_pending[i] = ((float)delta * 60.0f / counts_per_rev) * (1000.0f / sampling_interval_ms);
    }

    // Publish last: the flag must not become visible before the data it guards.
    __dmb();
    sample_ready = true;

    // Keep repeating
    return true;
}

// Consumes one sample: I2C read, debug output, packet TX, LED refresh.
// Runs in thread context, so stdio and TinyUSB behave normally.
static void process_sample(void) {
    float rpms[SM_COUNT];

    // Copy the handoff buffer with interrupts masked, so a tick landing mid-copy cannot tear the sample across two measurement periods.
    uint32_t irq_state = save_and_disable_interrupts();
    for (int i = 0; i < SM_COUNT; i++) {
        rpms[i] = rpm_pending[i];
    }
    sample_ready = false;
    restore_interrupts(irq_state);

    // Read the INA260. The blocking timeouts are harmless here.
    float power[3] = {0.0f, 0.0f, 0.0f};
    bool power_valid = ina260_read_measurements(&power[0], &power[1], &power[2]);

    // NOTE: the print helpers do nothing when the DEBUG flag is disabled.
    print_debug_rpm(rpms, SM_COUNT);
    print_debug_power(power[0], power[1], power[2], power_valid);

    send_float_packet(MAGIC_BYTE, rpms, SM_COUNT);

    if (power_valid) {
        send_float_packet(MAGIC_BYTE_POWER, power, 3);
    }

    update_led_framebuffer(rpms, SM_COUNT, NUM_PIXELS);
    flush_led_framebuffer(NUM_PIXELS);
}

int main() {

    // stdio_init_all() already brings up the default UART when pico_stdio_uart is linked, so setup_default_uart() would only repeat that work.
    stdio_init_all();

    // Must happen before the first packet is emitted.
    disable_stdio_crlf_translation();

    init_encoders(pio_encoder);
    init_ws2812(pio_ws2812, sm_ws2812);

    bool ina260_present = init_ina260();
#if DEBUG
    if (ina260_present) {
        printf("ina260: detected at 0x%02X\n", INA260_ADDR);
    } else {
        printf("ina260: not detected at 0x%02X (reg 0x%02X, ret=%d)\n",
               INA260_ADDR, ina260_last_error_reg, ina260_last_error);
    }
#else
    (void)ina260_present;
#endif

    struct repeating_timer rpm_timer;

    add_repeating_timer_ms(
        sampling_interval_ms,
        rpm_timer_callback,
        NULL,
        &rpm_timer
    );

    // Non-blocking main loop.
    // All stdio, I2C and PIO output happens here.
    while (true) {
        if (sample_ready) {
            process_sample();
        }
        // Single-cycle no-operation
        tight_loop_contents();
    }
}
