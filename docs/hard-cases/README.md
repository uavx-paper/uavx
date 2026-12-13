# Hard Cases

UAVx is a portable, self-contained testbed for **UAV security research and attack emulation**, packaged into **two rugged cases**.
This page lists every part and its cost. The two cases are described on their own pages:

| Case | Contents |
|---|---|
| [**ToE case**](toe) | the UAV under test, the interceptors, the ground-truth sensors, the ToE compute node, and the wiring diagram |
| [**Operator case**](operator) | the pilot's RC transmitter, video receiver and monitor, controller, and the operator compute node |

<figure>
  <img src="../images/ToE_Case.png" alt="ToE Case." width="400"/>
  <figcaption>ToE Case.</figcaption>
</figure>

<figure>
  <img src="../images/Close_Up.png" alt="Closed-up View of the ToE." width="400"/>
  <figcaption>Closed-up View of the ToE.</figcaption>
</figure>

<figure>
  <img src="../images/Operator_Case.png" alt="Operator Case." width="400"/>
  <figcaption>Operator Case.</figcaption>
</figure>

## Bill of Materials (BOM)

Most components were procured from vendors in the European Union; a few RF and connector parts came from Mouser / Digi-Key or vendor-direct FPV shops.
Equivalent parts with similar specifications can generally be substituted in case of supply-chain issues.

Item numbers run sequentially. Prices are **indicative per-unit** figures, excluding VAT-status differences and shipping.
`≈` marks an approximate value, and items priced in USD are marked with `$` (converted at ≈ 0.87 EUR/USD in the cost summary).

### 1. Enclosures, Mounting & Finishing

| #  | Component | Description | Vendor / Brand | Qty | Unit price |
|----|-----------|-------------|----------------|-----|------------|
| 1  | [Waterproof hard case](https://www.amazon.de/dp/B07DZK3R43) | Rugged, dust- and waterproof camera/transport hard case (the two enclosures UAVx is built into) | KESSER | 2 | €44.17 |
| 2  | [Rubber edge-protection profile](https://www.amazon.de/dp/B0CXX14PV8) | Clip-on edge trim for the polycarbonate cover (safety cover for the ToE) | BIBARAJM | 1 | ≈ €10 |
| 3  | [VESA wall/mount bracket](https://www.amazon.de/dp/B0CZTJSWCG) | Slim VESA mount for securing a display inside a case | Maclean | 1 | €6.68 |
| 4  | [VESA fixed mount](https://www.amazon.de/dp/B01HOCMF8Q) | Fixed VESA display mount | DIGITUS | 1 | €7.45 |
| 5  | [Standoff / spacer set (nylon)](https://www.amazon.de/dp/B0DBGYFNQW) | Board standoffs / spacers | Celepoir | 1 | €8.62 |
| 6  | [Standoff / spacer set (brass)](https://www.amazon.de/dp/B0D47H53ZF) | Brass standoffs / hex screws (used to mount the drone frame on the foam) | Cotepi | 1 | €15.12 |
| 7  | [Self-adhesive magnetic strip](https://www.amazon.de/dp/B0CP7XN8C4) | Self-adhesive magnets to fixate the polycarbonate cover | MIN CI | 1 | €7.04 |
| 8  | [Velcro tape (adhesive)](https://www.amazon.de/dp/B07DN5S61Q) | Double-sided self-adhesive hook-and-loop tape | Blooven | 1 | €8.62 |
| 9  | [Double-sided mounting tape (transparent)](https://www.amazon.de/dp/B09TGYQ3ZG) | Transparent mounting tape | Rusoz | 1 | €12.10 |
| 10 | [Paracord](https://www.amazon.de/dp/B0CWVJMBFH) | Nylon paracord for the case opening limiter | GO!elements | 1 | €15.12 |
| 11 | [Camouflage spray stencils](https://www.amazon.de/dp/B0BFLRD8GR) | Plastic camouflage stencils for case finishing | FINGERINSPIRE | 1 | €9.47 |
| 12 | [Plastic primer spray](https://www.amazon.de/dp/B08W9WQZ4N) | Adhesion primer for plastic surfaces | JENOLITE | 1 | €15.12 |
| 13 | [Military spray paint (beige, RAL 1001)](https://www.amazon.de/dp/B01DJHNFZ2) | Beige (RAL 1001) spray paint | Deco Color | 1 | €10.48 |
| 14 | [Plastic adhesive (incl. primer/activator)](https://www.amazon.de/dp/B01KI198IK) | Plastic adhesive to glue the polycarbonate-cover brackets to the case | HG Power Glue | 1 | €48.97 |
| 15 | [RGB LED strip](https://www.amazon.de/dp/B0F8VLYSF1) | Waterproof full-colour addressable LED strip | Tesfish | 1 | €20.16 |
| 16 | Polycarbonate cover | Transparent safety cover enclosing the ToE during powered tests — 49.1cm x 33.9cm for the ToE cover and 36.6cm x 11.3cm for the Companion Computer Cover | OBI | 1 | ≈ €20 |

### 2. Compute

| #  | Component | Description | Vendor / Brand | Qty | Unit price |
|----|-----------|-------------|----------------|-----|------------|
| 17 | [Raspberry Pi 5, 8 GB](https://uk.rs-online.com/web/p/raspberry-pi/0219255) | BCM2712 quad-core Cortex-A76 @ 2.4 GHz, 8 GB RAM — ToE and operator compute nodes | Raspberry Pi | 2 | < €100 * |
| 18 | [Raspberry Pi Pico 2 (RP2350)](https://www.amazon.de/dp/B0DCKH85WR) | RP2350 microcontroller boards (interceptors + RPM/power telemetry and LED control) | Raspberry Pi | 5 | €6.99 |
| 19 | [Terminal-block expansion board](https://www.amazon.de/dp/B0D86FQH3N) | Screw-terminal GPIO expansion for the Raspberry Pi | Binghe | 2 | €15.12 |
| 20 | [microSDXC card](https://www.amazon.de/dp/B08TJTB8XS) | Main storage for the Pi 5 nodes | Amazon Basics | 1 | €42.00 |

<sub>\* Raspberry Pi 5 8 GB pricing rose significantly in 2026; treated as ≈ €100 for estimation.</sub>

### 3. Displays, HMI & Video Capture

| #  | Component | Description | Vendor / Brand | Qty | Unit price |
|----|-----------|-------------|----------------|-----|------------|
| 21 | [15.6" IPS display](https://www.amazon.de/dp/B0BYJ79PHH) | Portable IPS monitor — ToE-view and operator monitors | Yodoit | 2 | €68.52 |
| 22 | [Game controller](https://www.amazon.de/dp/B0BG5DPVNS) | PlayStation-style controller | Diswoe | 1 | €18.14 |
| 23 | [USB video grabber](https://www.amazon.de/dp/B0FGPC96D5) | Analog (composite / S-Video) to USB capture — takes the video feed directly from the camera | avedio links | 1 | €17.14 |
| 24 | [USB hub, 4-port (metal)](https://www.amazon.de/dp/B0096XW86Q) | Metal 4-port USB hub | LogiLink | 3 | €28.70 |

### 4. Power

| #  | Component | Description | Vendor / Brand | Qty | Unit price |
|----|-----------|-------------|----------------|-----|------------|
| 25 | [MEAN WELL XDR-480E DIN-rail PSU](https://at.rs-online.com/web/p/din-schienen-netzteile/0566870) | 12 V DC, 30 A, 360 W DIN-rail power supply | MEAN WELL | 1 | €97.93 |
| 26 | [Omron DIN-rail PSU](https://at.rs-online.com/web/p/din-schienen-netzteile/1666777) | 5 V DC, 16 A, 100 W DIN-rail power supply | Omron | 1 | €90.45 |
| 27 | [Solid-state relay, 60 A](https://www.ato.com/60a-ssr) | 60 A SSR for switched power control | ATO | 1 | $77.53 |
| 28 | [DPDT rocker switch, 6-pin](https://www.amazon.de/dp/B0DDJP7ZVM) | Rocker switch to change between RC RX and FTDI for the fuzzer | LEVSEB | 1 | €3.82 |
| 29 | [Recessed plug socket (IEC)](https://www.amazon.de/dp/B0DDHTXCSX) | Panel-mount IEC power inlet/outlet connector | LEVSEB | 2 | €5.03 |
| 30 | [Euro / Schuko flat plug cable](https://www.amazon.de/dp/B0D1VJYDQ3) | Schuko flat-plug power lead / Euro coupling | Oblinple | 2 | €5.44 |
| 31 | [Cable conduit](https://www.amazon.de/dp/B07FW3GTXB) | Self-closing braided cable sleeve | Alex Tech | 1 | €8.05 |
| 32 | [USB-C PD trigger module](https://www.amazon.de/dp/B0DGXHN5CT) | QC/PD/AFC power-supply trigger module (fixed-voltage USB-C PD source) | Vaileal | 1 | €12.70 |
| 33 | [DC barrel-plug adapter set](https://www.amazon.de/dp/B09TBL8LW1) | DC male barrel plug + female socket adapter set (1.35 × 3.5 mm) | Tecbee | 1 | €12.99 |

### 5. Sensors & Test Instrumentation

| #  | Component | Description | Vendor / Brand | Qty | Unit price |
|----|-----------|-------------|----------------|-----|------------|
| 34 | [AMT102-V quadrature encoder](https://www.digikey.de/de/products/detail/same-sky-formerly-cui-devices/AMT102-V/827015) | Rotary encoder to measure motor activity | Same Sky (CUI) | 4 | €29.93 |
| 35 | [Adafruit INA260 power sensor](https://www.amazon.de/dp/B07TGF4HMK) | I²C high/low-side current + voltage + power sensor | Adafruit | 1 | €19.98 |
| 36 | [Logic analyzer, 8-ch USB](https://www.amazon.de/dp/B0DBHL3T6Q) | 8-channel USB logic analyzer (for debugging) | QIQIAZI | 1 | €7.66 |

### 6. Connectors, Cabling & Wiring

| #  | Component | Description | Vendor / Brand | Qty | Unit price |
|----|-----------|-------------|----------------|-----|------------|
| 37 | [FT232RL serial adapter cable](https://www.amazon.de/dp/B08L6B6XHN) | USB-serial (FT232RL) adapter cable to grab MAVLink data from the FC | DTECH | 1 | €13.10 |
| 38 | [Bidirectional logic level converter](https://www.amazon.de/dp/B0CJ6PD2GR) | 3.3 V ↔ 5 V bidirectional level shifter | Comioke | 1 | ≈ €10 |
| 39 | [SH1.0 → DP2.54 pre-crimped kit](https://www.amazon.de/dp/B0D2MQ85LK) | JST-SH 1.0 mm to Dupont 2.54 pre-crimped cable/connector kit | elechawk | 1 | €20.16 |
| 40 | [XT60 connectors w/ silicone wire (3 pairs)](https://www.amazon.de/dp/B07QH249CR) | 3× male + 3× female XT60 with 12 AWG silicone leads | elechawk | 1 | €9.06 |
| 41 | [XT60H extension cable](https://www.amazon.de/dp/B0F548Y9F1) | XT60 adapter extension cable | Tosiicop | 1 | €12.10 |
| 42 | [XT60 / T-plug connector set](https://www.amazon.de/dp/B098WV3FJQ) | XT60 female to male Deans | RUIZHI | 1 | €7.04 |
| 43 | [HDMI panel-mount pass-through connector](https://www.amazon.de/dp/B0CBLK2M3L) | Round HDMI installation / bulkhead connector | ZBLZGP | 1 | €12.85 |
| 44 | [RJ45 CAT6A panel coupler (shielded)](https://www.amazon.de/dp/B0CFTG1XZG) | Zinc-alloy waterproof double-ended pass-through coupling with dust cap — shielded RJ45 CAT6A network extender | PENGLIN | 1 | €19.15 |
| 45 | [Molex SL 2.54 mm wire housing](https://mou.sr/4wWYGBl) | Molex SL-series crimp housing (50-57-9405) — for the rotary encoders | Molex | 4 | €0.35 |
| 46 | [Molex SL 2.54 mm crimp terminals](https://mou.sr/45ZOH2a) | Molex SL-series female crimp terminals (16-02-0086) — for the rotary encoders | Molex | 1 | ≈ €7 |
| 47 | [DC plug connector, 5.5 × 2.1 mm](https://www.amazon.de/dp/B07MF69TMX) | Male/female DC barrel terminal-block connectors | QitinDasen | 1 | €8.56 |
| 48 | [Ribbon cable, 10-pin 1.27 mm](https://www.amazon.de/dp/B09R42ZGQD) | Flat ribbon / jumper cable, 10-pin 1.27 mm pitch for 2.54 mm headers, 6 m | QWORK | 1 | €6.91 |
| 49 | [Jumper wire set](https://www.amazon.de/dp/B01EV70C78) | Dupont M-M / M-F / F-F jumper wires | ELEGOO | 4 | €7.04 |
| 50 | [HDMI Type-A breakout adapter](https://www.amazon.de/dp/B0C58M5CST) | HDMI Type-A 19-pin female pin-header breakout — to test hardware-based attacks and reuse the case's HDMI outlet to launch them | PENGLIN | 1 | €8.05 |
| 51 | [Micro HDMI to HDMI cable](https://www.amazon.de/dp/B08P5QSG5M) | Micro HDMI to HDMI, HDMI 2.0, 4K@60Hz | UGREEN | 2 | €7.69 |
| 52 | [Mini HDMI to Micro HDMI cable](https://www.amazon.de/dp/B09J4J68CD) | Mini HDMI male to Micro HDMI male | Twozoh | 2 | €15.12 |
| 53 | [HDMI cable, 0.25 m](https://www.amazon.de/dp/B0CBPYSV6V) | Short HDMI cable | Cratree | 1 | €9.06 |
| 54 | [Slim HDMI cable, 0.5 m](https://www.amazon.de/dp/B0B6R93XDK) | Thin 0.5 m HDMI cable | Twozoh | 1 | €11.09 |
| 55 | [RCA / cinch adapter](https://www.amazon.de/dp/B004AT93Y6) | RCA/cinch male-to-male adapter | InLine | 1 | €4.12 |
| 56 | [AV video cable (3.5 mm → 3× RCA)](https://www.amazon.de/dp/B09FT4PV1N) | 3.5 mm male to 3× RCA male camcorder AV cable — feeds the analog video receiver into the USB capture | Pardarsey | 1 | €7.04 |
| 57 | [Micro HDMI to Mini HDMI cable, 0.25 m](https://www.amazon.de/dp/B0GTMLX5Y2) | Micro HDMI to Mini HDMI cable, 0.25 m | MejaRizon | 2 | €5.84 |
| 58 | [USB-C to USB-C cable, 0.5 m](https://www.amazon.de/dp/B0B8RMS3T8) | USB-C to USB-C cable | Silkland | 2 | €7.04 |
| 59 | [USB-C to USB-A cable, 0.3 m](https://www.amazon.de/dp/B0B95Z3RX8) | USB-C to USB-A cable | ZKAPOR | 2 | €4.02 |
| 60 | [Micro USB to USB-A cable, 0.5 m](https://www.amazon.de/dp/B0GN24WRFG) | Micro USB to USB-A cable | NINGKPOW | 5 | €4.52 |
| 61 | [Cable ties, 80 × 1.8 mm, 300 pc](https://www.amazon.de/dp/B082X5LPN8) | Assorted self-locking cable ties | sourcing map | 1 | €6.24 |
| 62 | [Cable ties, 100/150/200/300 mm set](https://www.amazon.de/dp/B0CT5Q8TWM) | Assorted-length cable ties | TASKTACKER | 1 | €5.03 |
| 63 | [Hook-and-loop cable-tie roll](https://www.amazon.de/dp/B077B9MKP4) | Reusable hook-and-loop cable-management strap roll | deleyCON | 1 | €8.05 |
| 64 | [Hook-and-loop cable ties](https://www.amazon.de/dp/B0BDS1C4R3) | Reusable hook-and-loop cable ties | Gemi | 1 | €9.06 |

### 7. Tools

| #  | Component | Description | Vendor / Brand | Qty | Unit price |
|----|-----------|-------------|----------------|-----|------------|
| 65 | [Digital caliper, 150 mm](https://www.amazon.de/dp/B07X8JQ8L5) | Digital vernier caliper | Kynup | 1 | €22.27 |
| 66 | [Digital multimeter (UT890C)](https://www.amazon.de/dp/B07RTJVNXY) | Auto-ranging digital multimeter, model UT890C | UNI-TREND | 1 | €42.35 |
| 67 | [Crimping set — Dupont / JST-XH / JST-PH](https://www.amazon.de/dp/B0BHSNMP6W) | Crimping set with jaws for 0.08 / 0.25 / 0.5 / 1.0 / 1.5 mm² | Preciva | 1 | €34.68 |
| 68 | [PEBA crimping set — JST-SH / GH / ZH](https://www.amazon.de/dp/B0DXVGN51G) | 22-style JST-SH 1.0 / GH 1.25 / ZH 1.5 mm ratchet crimper, 0.03–0.34 mm² (1020M) | PEBA | 1 | €33.26 |
| 69 | [PEBA crimping set — JST-PH / SYP](https://www.amazon.de/dp/B0C5D4ZWSZ) | 21-style JST-PH 2.0 / SYP 2.5 mm ratchet crimper, 0.03–0.5 mm² (Dupont / JST / KF2510 / Molex / TE) | PEBA | 1 | €31.25 |
| 70 | [Molex hand crimp tool](https://mou.sr/4zkuFwY) | Molex hand crimp tool for SL/KK terminals (63811-1000) | Molex | 1 | €66.33 |
| 71 | [IDC cable connector kit](https://www.amazon.de/dp/B09WMWPQY3) | 2.54 mm dual-row IDC socket kit (10/16/20/26-pin) with ribbon cable and crimp tool | Keadic | 1 | €22.98 |
| 72 | [Wire-rope crimping tool set](https://www.amazon.de/dp/B0D9GVX4R4) | Wire-rope crimp tool with 600 aluminium sleeves (1.2–2 mm) — for the nylon rope of the case opening limiter | IWISS | 1 | €23.18 |
| 73 | [Rivet nut assortment (M3–M10)](https://www.amazon.de/dp/B0BF47J1WC) | 150-piece steel rivet-nut (nutsert) assortment kit, M3/M4/M5/M6/M8/M10 | CCLIFE | 1 | €8.59 |
| 74 | [Rivet pliers set (incl. 210 rivets)](https://www.amazon.de/dp/B0BRRSJRZG/) | Blind-rivet pliers set with 210 rivets (2.4–6.4 mm) — to mount the monitors, Raspberry Pis and drone camera to the hard cases | AKKTOL | 1 | €29.99 |

**General lab tools.** The following common workshop tools and consumables are assumed available and are not itemized or priced in this BOM:
Soldering station, screwdrivers, heat gun, heat-shrink tubing, hook-up wire (assorted AWG), drill, saw, heat-resistant tape, flux, etc.

### 8. Target of Evaluation (ToE): The UAV Under Test *(excluded from platform cost)*

| #  | Component | Description | Vendor / Brand | Qty | Unit price |
|----|-----------|-------------|----------------|-----|------------|
| 75 | [RadioMaster BR3 ELRS 868 MHz RX](https://www.rotorama.de/product/radiomaster-elrs-868mhz-br3) | ExpressLRS 868/915 MHz receiver | RadioMaster | 1 | €27.49 |
| 76 | [TBS Crossfire Nano RX SE](https://n-factory.de/TBS-Crossfire-Nano-Receiver-RX-SE-Special-Edition) | Crossfire nano receiver (Special Edition) | Team BlackSheep | 1 | €34.18 |
| 77 | [SpeedyBee F405 V4 BLS 55A 30×30 FC & ESC stack](https://www.speedybee.com/speedybee-f405-v4-bls-55a-30x30-fc-esc-stack/) | F405 flight controller + 55 A BLHeli_S 4-in-1 ESC stack | SpeedyBee | 1 | €57.17 |
| 78 | [SpeedyBee MARIO 5 DC frame (O4 Pro)](https://n-factory.de/SpeedyBee-Mario-5-DC-Frame-O4-PRO-Version) | MARIO 5 frame, DJI O4 Pro variant | SpeedyBee | 1 | €66.50 |
| 79 | [SpeedyBee 2306.5 1800 KV motors](https://n-factory.de/SpeedyBee-23065-1800KV-FPV-Motor-4-Stueck) | 1800 KV FPV motors (set of 4) | SpeedyBee | 1 | €77.60 |
| 80 | [HQProp 5×4.3×3 V2S propellers](https://n-factory.de/HQProp-5X43X3-V2S-Propeller-Grey) | 5" tri-blade props, grey | HQProp | 1 | €3.02 |
| 81 | [TBS Smoke Stopper](https://n-factory.de/TBS-Smoke-Stopper) | In-line short-circuit / first-power-up protection | Team BlackSheep | 1 | €7.01 |
| 82 | [Matek M9N-5883 GNSS + compass](https://n-factory.de/Matek-M9N-5883-GNSS-Kompass) | u-blox M9N GNSS with QMC5883 compass | Matek | 1 | €50.37 |
| 83 | [GPS module 10 Hz (BZ-251 + 5883 compass)](https://www.amazon.de/dp/B0DK29MV72) | GPS module with 5883 compass | Walfront | 1 | €38.98 |
| 84 | [RadioMaster RP3 receiver](https://n-factory.de/RX-Empfaenger_3) | RC receiver (ELRS / CRSF) | RadioMaster | 1 | €26.17 |
| 85 | [SpeedyBee TX800 VTX](https://www.fpv24.com/de/speedy-bee/speedybee-tx800-fpv-vtx) | 5.8 GHz analog video transmitter | SpeedyBee | 1 | €37.90 |
| 86 | [RunCam Phoenix 2 FPV camera](https://shop.runcam.com/runcam-phoenix-2/) | Analog FPV camera | RunCam | 1 | €34.50 |
| 87 | [Skyzone STVX SteadyView receiver](https://www.skyzonefpv.com/collections/receiver/products/skyzone-stvx-steadyview-x-receiver) | 5.8 GHz diversity / SteadyView FPV receiver module | Skyzone | 1 | $183.00 |
| 88 | [FPV 5.8 GHz antenna — mushroom 180°, L = 160 mm](https://www.skyzonefpv.com/products/fpv-5g-5-8g-antennas?variant=44390258442396) | 5.8 GHz FPV antenna | Skyzone | 1 | $5.00 |
| 89 | [FPV 5.8 GHz antenna — 8 dBi RX](https://www.skyzonefpv.com/products/fpv-5g-5-8g-antennas?variant=44443997700252) | 5.8 GHz FPV antenna | Skyzone | 1 | $5.00 |
| 90 | [KISS ULTRA V3 flight controller](https://store.kiss-ultra.com/products/kiss-ultra-v3) | KISS Ultra V3 FC (alternate stack) | KISS ULTRA | 1 | €90.00 |
| 91 | [KISS ULTRA ESC](https://store.kiss-ultra.com/products/ultra-esc) | KISS Ultra ESC | KISS ULTRA | 1 | ≈ €50 |
| 92 | [KISS ULTRA mounting kit](https://store.kiss-ultra.com/products/ultra-mounting-kit) | Mounting hardware for the KISS ULTRA stack | KISS | 1 | €2.60 |
| 93 | [Micro servo motor](https://www.digikey.at/de/products/detail/adafruit-industries-llc/2307/5154686) | Adafruit 2307 metal-gear micro servo — payload-drop actuator | Adafruit | 1 | €10.45 |
| 94 | [XT60E-M male built-in plug](https://www.amazon.de/dp/B0DX5KF8LG) | XT60E-M panel-mount connectors | RUNCCI-YUN | 1 | €8.05 |
| 95 | [Self-locking prop nuts](https://www.amazon.de/dp/B09PQWV96G) | Self-locking nuts for the propellers | GTIWUNG | 1 | €10.07 |

### 9. Supplementary Equipment *(excluded from platform cost)*

| #  | Component | Description | Vendor / Brand | Qty | Unit price |
|----|-----------|-------------|----------------|-----|------------|
| 96  | [ADALM-PLUTO SDR](https://www.mouser.at/ProductDetail/Analog-Devices/ADALM-PLUTO) | AD9363-based full-duplex SDR, ~325 MHz–3.8 GHz TX/RX — RF monitoring & injection; used for ExpressLRS control-link hijacking | Analog Devices | 1 | ≈ €250 |
| 97  | [RTL-SDR Blog V4](https://www.amazon.de/dp/B0F6MQ5N5W) | RTL2832U + R828D receive-only SDR (spectrum monitoring) | RTL-SDR Blog | 1 | ≈ €50 |
| 98  | [Dual-band stick antenna (W5029RASM)](https://www.mouser.at/ProductDetail/Pulse-Electronics/W5029RASM) | 2.4–2.5 / 5.15–7.125 GHz WiFi-6E stick antenna, RA SMA male, IP65 — SDR antenna | Pulse Electronics | 1 | €7.09 |
| 99  | [RadioMaster Ranger 2.4 GHz ELRS module](https://www.fpv24.com/de/radiomaster/radiomaster-ranger-24ghz-elrs-modul) | External ExpressLRS 2.4 GHz TX module | RadioMaster | 1 | €126.90 |
| 100 | [RadioMaster Ranger Micro ELRS TX](https://www.rotorama.de/product/radiomaster-ranger-micro-elrs-tx) | Micro-format ExpressLRS 2.4 GHz TX module | RadioMaster | 1 | €47.99 |
| 101 | [RadioMaster Bandit Micro ELRS 868 MHz TX](https://www.rotorama.de/product/radiomaster-bandit-micro-elrs-868mhz-tx) | Micro long-range ExpressLRS 868/915 MHz TX module | RadioMaster | 1 | €57.89 |
| 102 | [RadioMaster Boxer ELRS radio](https://www.fpv24.com/de/radiomaster/radiomaster-boxer-elrs-fernsteuerung) | ExpressLRS handset / transmitter (hall gimbals) | RadioMaster | 1 | ≈ €200 |
| 103 | [RadioMaster Boxer 2S 6200 mAh battery](https://www.fpv24.com/en/radiomaster/radiomaster-boxer-2s-74v-6200mah-battery-batteries) | 2S 7.4 V 6200 mAh pack for the Boxer handset | RadioMaster | 1 | €37.90 |
| 104 | [TBS Crossfire Micro TX V2](https://n-factory.de/TBS-Crossfire-Micro-TX-Modul-V2) | 868/915 MHz long-range TX module | Team BlackSheep | 1 | €80.62 |
| 105 | [LiPo balance charger, 80 W](https://www.amazon.de/dp/B08NJXYKGL) | 80 W / 6 A balance charger (LiPo/Li-ion/LiFe/NiMH) with PSU | RUIZHI | 1 | ≈ €50 |
| 106 | [LiPo safe bag](https://www.amazon.de/dp/B09791NRB3) | Fireproof LiPo storage / charging bag | STARTRC | 1 | €26.21 |
| 107 | [LiPo 6S 1800 mAh (XT60)](https://www.amazon.de/dp/B0CDGJS46L) | 6S LiPo, 1800 mAh, XT60 | HRB | 1 | ≈ €40 |
| 108 | [LiPo 6S 1300 mAh 100C](https://n-factory.de/CNHL-6S-100C-1300mAh-LiPo-Black-Series) | 6S 100C 1300 mAh LiPo (Black Series) | CNHL | 1 | €27.43 |
| 109 | [FT232RL USB-UART adapter](https://www.amazon.de/dp/B0DX1MH8WQ) | FT232RL USB-to-serial adapter | AYWHP | 1 | €8.05 |
| 110 | [LiPo charge lead (Deans / T-plug)](https://www.amazon.de/dp/B0818YZX12) | Charge lead: Deans (T-plug) to 2 mm bullet male plugs, ~30 cm — for charging the LiPo battery | VUNIVERSUM | 1 | €6.54 |
| 111 | [USB card reader](https://www.amazon.de/dp/B08CS8T8DC) | Aluminium USB microSD/SD card reader (bench / imaging use) | UGREEN | 1 | €8.60 |
| 112 | [Raspberry Pi 5 USB-C PSU](https://www.amazon.de/dp/B0D4JS8XKT) | 5.1 V / 5 A (27 W) USB-C power supply for the Pi 5 (bench use; UAVx powers the Pis from the DIN-rail supply) | smart-home-komponente | 2 | €15.94 |

---

## Cost Summary

Indicative totals, computed as *quantity × unit price*. 
Figures exclude shipping and VAT-status differences; `≈` items and the Raspberry Pi 5 (`< €100`, taken as €100) are approximate.
USD-priced items (Skyzone STVX and antennas; the ATO SSR) are converted at ≈ 0.87 EUR/USD.
Section subtotals are rounded to the euro; the totals are computed from the unrounded figures, so the rows may not add up exactly.

The **platform cost** counts only the parts of the fixed, deployed platform.
It excludes four groups:

- **Connectors, cabling & wiring (section 6)** and **tools (section 7)** — bought as full packs, kits and sets of which only a fraction is consumed in a build, so their full purchase price overstates what the platform actually uses;
- the **Target of Evaluation (ToE, section 8)** — the UAV under test, which changes depending on test needs; and
- the **supplementary equipment (section 9)** — additional gear used per engagement for testing (e.g. SDRs, extra RC radios, LiPo charging).

### Platform (sections 1–5)

| Section | Subtotal (indicative) |
|---------|-----------------------|
| 1. Enclosures, mounting & finishing | ≈ €303 |
| 2. Compute | ≈ €307 |
| 3. Displays, HMI & video capture | ≈ €258 |
| 4. Power | ≈ €309 *(incl. $77.53 SSR)* |
| 5. Sensors & test instrumentation | €147 |
| **Platform total (sections 1–5)** | **≈ €1,324** |

### Excluded groups (for reference)

| Section | Subtotal (indicative) |
|---------|-----------------------|
| 6. Connectors, cabling & wiring | €325 |
| 7. Tools | €315 |
| 8. Target of Evaluation (ToE) | ≈ €800 *(incl. $193)* |
| 9. Supplementary equipment | ≈ €1,057 |
| **Grand total (all sections)** | **≈ €3,821** |

Sections 1–5 make up the costed platform.
Sections 6 (connectors & cabling) and 7 (tools) are excluded because they were bought as full packs/kits and only partly consumed; sections 8 (ToE) and 9 (supplementary equipment) are excluded because they vary from one engagement to the next.

