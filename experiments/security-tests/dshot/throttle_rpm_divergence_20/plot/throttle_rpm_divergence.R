# Commanded-vs-actual divergence
#   Phase 1 (0-20 s): Scale motor 2 throttle to 20 %
#   Phase 2 (20-40 s): Drop motor 3 frames entirely

library(ggplot2)
library(patchwork)

# Inputs (relative to this plot/ directory)
gamepad_file     <- "../pilot_gamepad_groundtruth.csv" # measurement=gamepad, field=throttle
interceptor_file <- "../toe_interceptors.csv"          # measurement=rpm, stage=received/tampered
groundtruth_file <- "../toe_groundtruth.csv"           # measurement=rpm, encoder (per-motor)

motors <- c("m2", "m3")   # attacked motors (data keys; relabel in each scale's `labels`)

# Deterministic anchor: Hard-code the scenario warmup start so every panel is referenced to the exact same instant.
# Attack start (t=0 on the x-axis) is warmup_s later.
warmup_start_iso <- "2026-08-26T13:13:26.568Z"
warmup_s         <- 10    # Scenario warmup; attack starts warmup_s after warmup start

# Manual clock offsets (s) per source, if a logger is not NTP-synced.
gamepad_offset_s     <- 0
interceptor_offset_s <- 0
groundtruth_offset_s <- 0

# Plot window, seconds relative to attack start.
# Start exactly at the (hard-coded) warmup start so the left edge of every panel is that shared instant.
t_min <- -warmup_s
t_max <-  62

# Panel 2 smoothing: The FC command is high-rate and noisy, so it is collapsed to a mean over agg_bin_s windows (per motor+stage). 
agg_bin_s   <- 0.1
# `show_spread` adds a faint min..max ribbon of the raw values behind the mean lines.
show_spread <- FALSE

# Font sizes (pt)
font_panel_title  <- 13   # the bold title above each panel
font_axis_title   <- 13   # x/y axis titles ("Time relative...", "Throttle (%)")
font_axis_text    <- 13    # axis tick labels (-10, 0, 10 ...; 2k, 4k ...)
font_legend_title <- 10   # legend headers ("Motor (cmd)", "Stage", phase legend)
font_legend_text  <- 13    # legend entry labels (m2, m3, received ...)

options(digits.secs = 6)

# Robust reader for InfluxDB annotated CSV.
# Handles \r\r\n endings, multi-table exports, and (via `prefilter`) reads only the matching rows straight through `grep`.
# Thus, the 214 MB interceptor file is never fully loaded. 
# `prefilter` must be a fixed substring identifying the rows (e.g., ",rpm," selects aggregate rpm, ",rpm_frame," the per-frame events).
# `col_names` reads the rows with an explicit schema (header=FALSE). This is needed for rpm_frame, whose 12-col header block sits deep in the file, past the crsf/rpm one.
read_influx <- function(path, prefilter = NULL, col_names = NULL) {
  if (is.null(col_names)) {
    head_lines <- gsub("\r", "", readLines(path, n = 200, warn = FALSE))
    header <- head_lines[grepl("^,result,table", head_lines)][1]
    if (is.na(header)) stop("no InfluxDB header found in ", path)
  }

  if (is.null(prefilter)) {
    lines <- gsub("\r", "", readLines(path, warn = FALSE))
    lines <- lines[nzchar(trimws(lines)) & !grepl("^#", lines) &
                     !grepl("^,result,table", lines)]
  } else {
    con <- pipe(sprintf("LC_ALL=C grep -F %s %s", shQuote(prefilter), shQuote(path)), "r")
    on.exit(close(con))
    lines <- gsub("\r", "", readLines(con, warn = FALSE))
  }

  if (is.null(col_names)) {
    df <- utils::read.csv(text = paste(c(header, lines), collapse = "\n"),
                          check.names = FALSE, fill = TRUE, stringsAsFactors = FALSE)
    names(df) <- sub("^_", "", names(df))
    df <- df[, names(df) != "" & !is.na(names(df)), drop = FALSE]
  } else {
    df <- utils::read.csv(text = paste(lines, collapse = "\n"), header = FALSE,
                          col.names = col_names, check.names = FALSE,
                          fill = TRUE, stringsAsFactors = FALSE)
  }
  df$time <- as.POSIXct(sub("Z$", "", df$time),
                        format = "%Y-%m-%dT%H:%M:%OS", tz = "UTC")
  df
}

gp <- read_influx(gamepad_file)                      # small, single schema
gt <- read_influx(groundtruth_file)                  # encoder rpm
gp <- gp[gp$measurement == "gamepad" & gp$field == "throttle", ]
gt <- gt[gt$measurement == "rpm", ]

# The interceptor uses two sources:
#  * received (FC command): From the aggregate `rpm`, which is emitted for every motor in decode and attack mode (-> continuous across the whole run).
#  * tampered (delivered on the wire): From the per-frame `rpm_frame`, which is the only source where a dropped frame reads as zero (see below). 
#    Only the attacked motor emits `rpm_frame`, so the tampered lines are segmented to the attack phases.
ic <- read_influx(interceptor_file, prefilter = ",rpm,")   # aggregate rpm
ic <- ic[ic$measurement == "rpm" & ic$field %in% motors & ic$stage == "received", ]

# `rpm_frame`: Note that a dropped frame emits `received` but no `tampered`, whereas the aggregate rpm holds the last (stale) tampered value. 
# It carries a `port` tag (0..3 = esc1..4 = m1..m4).
icf <- read_influx(
  interceptor_file, prefilter = ",rpm_frame,",
  col_names = c("x", "result", "table", "start", "stop", "time", "value",
                "field", "measurement", "port", "seq", "stage"))
icf <- icf[icf$measurement == "rpm_frame" & icf$field == "value", ]  # drop fw_ts_us
icf$motor <- paste0("m", as.integer(icf$port) + 1L)                   # port 1 -> m2, etc.
# received<->tampered pairing happens after windowing because `seq` is a u16 that wraps and recurs across the many runs in this export.

# Set t=0 at the attack start (hard-coded warmup start + warmup_s).
t0 <- as.POSIXct(sub("Z$", "", warmup_start_iso),
                 format = "%Y-%m-%dT%H:%M:%OS", tz = "UTC") + warmup_s
message(sprintf("Anchor: warmup start %s UTC (hard-coded); t0 (attack start) = %s UTC",
                warmup_start_iso, format(t0, "%Y-%m-%d %H:%M:%OS3")))

rel <- function(d, off) { d$t <- as.numeric(d$time - t0, units = "secs") + off; d }
gp <- rel(gp, gamepad_offset_s)
gt <- rel(gt, groundtruth_offset_s)
ic <- rel(ic, interceptor_offset_s)
icf <- rel(icf, interceptor_offset_s)

win <- function(d) d[!is.na(d$t) & d$t >= t_min & d$t <= t_max, ]
gp <- win(gp); gt <- win(gt); ic <- win(ic); icf <- win(icf)

# Pair received (FC command) with tampered (delivered on the wire) by (motor, seq) within the windowed run.
# `seq` is a u16 that wraps (~every 131 s) and recurs across the many runs in the export, so a global merge would cross-match other runs' frames and pollute `delivered`.
# Within one run's window `seq` is unique, so the pairing is exact. 
# A received with no matching `tampered` was dropped -> 0.
recv <- icf[icf$stage == "received", c("motor", "seq", "t", "value")]
names(recv)[names(recv) == "value"] <- "received"
tamp <- icf[icf$stage == "tampered", c("motor", "seq", "value")]
names(tamp)[names(tamp) == "value"] <- "delivered"

# This is a guard: Within the window each (`motor`, `seq`) must be unique, or the merge would cross-match and pollute `delivered`.
# A non-zero count means the window still spans a `seq` wrap or more than one run (-> narrow t_min/t_max or the hard-coded anchor to a single run).
dup <- function(d) sum(duplicated(paste(d$motor, d$seq)))
if (dup(recv) > 0 || dup(tamp) > 0)
  stop(sprintf(paste0("ambiguous rpm_frame pairing: %d duplicate (motor, seq) in ",
                      "received, %d in tampered within the window. The window likely ",
                      "spans a seq wrap or two runs; narrow t_min/t_max to one run."),
               dup(recv), dup(tamp)))

frames <- merge(recv, tamp, by = c("motor", "seq"), all.x = TRUE)
frames$delivered[is.na(frames$delivered)] <- 0
stopifnot(nrow(frames) == nrow(recv))   # 1:1 with received

message(sprintf("In-window samples: gamepad=%d, rpm received=%d, rpm_frame pairs=%d, encoder=%d",
                nrow(gp), nrow(ic), nrow(frames), nrow(gt)))

col_gamepad <- "#B31B21"                                                   # panel 1
cols_cmd <- setNames(scales::viridis_pal(begin = 0.15, end = 0.70, option = "D")(2), motors)  # viridis
cols_rpm <- setNames(scales::viridis_pal(begin = 0.15, end = 0.70, option = "D")(2), motors)  # viridis

# Attack-phase shading.
# The phases share one figure-wide legend, drawn on a single panel: `phase_shade(legend = TRUE)` maps fill (so a legend is produced).
# The default draws the same rects without one.
phase_levels <- c("Scale Motor 2 to 20%", "Drop Motor 3")
phase_fill   <- setNames(c("#fb9706", "#f7e425"), phase_levels)  # amber + yellow (matches the supplementary video)
phase_rects  <- data.frame(xmin = c(0, 20), xmax = c(20, 40),
                           phase = factor(phase_levels, levels = phase_levels))
phase_shade <- function(legend = FALSE) {
  rect <- if (legend)
    geom_rect(data = phase_rects, inherit.aes = FALSE, alpha = 0.20,
              aes(xmin = xmin, xmax = xmax, ymin = -Inf, ymax = Inf, fill = phase))
  else
    list(annotate("rect", xmin =  0, xmax = 20, ymin = -Inf, ymax = Inf,
                  fill = phase_fill[1], alpha = 0.20),
         annotate("rect", xmin = 20, xmax = 40, ymin = -Inf, ymax = Inf,
                  fill = phase_fill[2], alpha = 0.20))
  list(rect,
       geom_vline(xintercept = c(0, 20, 40), linetype = "dashed",
                  colour = "grey60", linewidth = 0.3))
}

xscale <- scale_x_continuous(limits = c(t_min, t_max), breaks = seq(-10, 60, 10),
                             expand = expansion(mult = 0))

base_theme <- theme_bw(base_size = 10) +
  theme(panel.grid.minor = element_blank(),
        plot.title = element_text(size = font_panel_title, face = "bold"),
        axis.title = element_text(size = font_axis_title),
        axis.text  = element_text(size = font_axis_text))

# In-panel legend theming.
# `inside_at(pos, just, boxed)` places a legend inside a panel. 
# `boxed = TRUE` draws a bordered, near-opaque key (used for the phase legend, so it reads as a standalone note that applies to every panel).
inside_at <- function(pos, just, boxed = FALSE) {
  common <- theme(
    legend.justification = just,
    legend.box.just = "right",   # right-align stacked legends (e.g. panel 2's two)
    legend.background = if (boxed)
      element_rect(fill = "#FFFFFFE6", colour = "grey30", linewidth = 0.3)
    else
      element_rect(fill = "#FFFFFFB3", colour = NA),
    legend.key      = element_rect(fill = "#FFFFFF00", colour = NA),
    legend.margin   = margin(if (boxed) 4 else 1, 4, if (boxed) 4 else 1, 4),
    # Inset the box from the anchored panel corner by an equal number of points (absolute) on top and right.
    # Every box then has the same top == right padding regardless of panel height.
    legend.box.margin = margin(legend_inset_pt, legend_inset_pt, 0, 0),
    legend.title    = element_text(size = font_legend_title),
    legend.text     = element_text(size = font_legend_text),
    legend.key.size = unit(0.8, "lines"))
  if (utils::packageVersion("ggplot2") >= "3.5.0")
    common + theme(legend.position = "inside", legend.position.inside = pos)
  else
    common + theme(legend.position = pos)
}
# Anchor at the exact top-right corner; legend.box.margin supplies equal top/right padding.
legend_inset_pt <- 7
topright_legend <- inside_at(c(1, 1), c(1, 1), boxed = TRUE)   # top-right (all panels)

# The phase key is a standalone box floated into the figure's top-right corner, independent of any panel's title layout.
legend_src <- ggplot(phase_rects,
                     aes(xmin = xmin, xmax = xmax, ymin = 0, ymax = 1, fill = phase)) +
  geom_rect(alpha = 0.5) +
  scale_fill_manual(values = phase_fill, name = NULL) +
  guides(fill = guide_legend(override.aes = list(alpha = 0.5))) +
  theme(legend.background = element_rect(fill = "#FFFFFFE6", colour = "grey30", linewidth = 0.3),
        legend.key      = element_rect(fill = "#FFFFFF00", colour = NA),
        legend.margin   = margin(2, 3, 2, 3),
        legend.text     = element_text(size = font_legend_text),
        legend.key.size = unit(0.8, "lines"))
# Build the grob under a Cairo device: The box is sized from the text widths the open device reports, and the figure is drawn with Cairo.
# Without this, R falls back to the default pdf() device (Helvetica metrics), and the box no longer fits the text Cairo draws (uneven left/right padding).
phase_legend <- local({
  cairo_pdf(tempfile(fileext = ".pdf")); on.exit(dev.off())
  g  <- ggplotGrob(legend_src)
  ix <- which(grepl("guide-box", g$layout$name))
  gb <- Filter(function(i) !inherits(g$grobs[[i]], "zeroGrob"), ix)
  g$grobs[[if (length(gb)) gb[[1]] else ix[[1]]]]
})

# The box is drawn near the figure top; `top_strip_pt` (the figure top margin) then decides how far panel 1 sits below it.
# `legend_gap_pt` is the single knob for the box<->panel 1 spacing:
# Less negative opens the gap, more negative closes it (and eventually overlaps panel 1's empty title row).
# Note that this was just trial-and-error... (empirical pt nudge).
# The `wrap_elements()` wrapper adds spacing the grob height can't predict, so this is tuned by eye as well (~1 pt per unit here).
fig_h_pt      <- 6 * 72                                   # ggsave height (in) * 72
legend_h_pt   <- local({ pdf(NULL); on.exit(dev.off())
  grid::convertHeight(grid::grobHeight(phase_legend), "pt", valueOnly = TRUE) })
top_pad_pt    <- 1                                        # figure top -> box top
legend_gap_pt <- -20                                      # box<->panel 1 spacing (tune by eye)
top_strip_pt  <- top_pad_pt + legend_h_pt + legend_gap_pt # figure top margin
legend_centre <- 1 - (top_pad_pt + legend_h_pt / 2) / fig_h_pt  # inset anchor (centred, near top)

# Panel 1: Pilot stick (gamepad).
# I have implemented the gamepad logic to publish data on change (i.e., it is event-driven): 
# Dense bursts while the stick moves, then silence while it is held. 
# A plain `geom_line` would interpolate a fake ramp across a hold, so we use `geom_step`.
# This is sample-and-hold: The last value is carried forward until the next update and marks the actual update samples.
gp <- gp[order(gp$t), ]
# Map the single line to a color so it gets a "Throttle Input" legend (inside, top-right).
# The phase key is added later as a float.
p1 <- ggplot(gp, aes(t, value, colour = "Throttle Input")) +
  phase_shade() +                                    # shading only (no fill legend)
  geom_step(linewidth = 0.4, direction = "hv") +
  geom_point(size = 0.5, alpha = 0.5) +
  xscale + scale_y_continuous(limits = c(0, 100)) +
  scale_colour_manual(values = c("Throttle Input" = col_gamepad), name = NULL) +
  labs(title = "Pilot Stick Input (Gamepad, Sample-and-Hold)",
       x = NULL, y = "Throttle (%)") +
  base_theme + topright_legend

# Panel 2: Commanded throttle (interceptor).
# `received` = FC command (golden), continuous across the run (aggregate rpm);
# `tampered` = what reached the ESC (`rpm_frame`), segmented to the attack phases so a dropped frame reads as delivered=0. 
# The FC command swings rapidly, so both are collapsed to a mean per motor+stage over `agg_bin_s` windows.
# A faint min..max ribbon behind the lines preserves the raw spread.
cmd <- rbind(
  data.frame(t = ic$t,     field = ic$field,     stage = "received",
             value = ic$value,         stringsAsFactors = FALSE),
  data.frame(t = frames$t, field = frames$motor, stage = "tampered",
             value = frames$delivered, stringsAsFactors = FALSE))
cmd <- cmd[cmd$field %in% motors & cmd$stage %in% c("received", "tampered"), ]
cmd$bin <- floor(cmd$t / agg_bin_s) * agg_bin_s + agg_bin_s / 2   # window centre
key    <- with(cmd, paste(field, stage, bin, sep = "|"))
mean_v <- tapply(cmd$value, key, mean)
lo_v   <- tapply(cmd$value, key, min)
hi_v   <- tapply(cmd$value, key, max)
parts  <- do.call(rbind, strsplit(names(mean_v), "|", fixed = TRUE))
agg <- data.frame(field = parts[, 1],
                  stage = factor(parts[, 2], levels = c("received", "tampered")),
                  t     = as.numeric(parts[, 3]),
                  value = as.numeric(mean_v),
                  lo    = as.numeric(lo_v),
                  hi    = as.numeric(hi_v),
                  stringsAsFactors = FALSE)
agg <- agg[order(agg$t), ]

p2 <- ggplot(agg, aes(t, value, colour = field, linetype = stage)) +
  phase_shade() +
  { if (show_spread)
      geom_ribbon(aes(ymin = lo, ymax = hi, fill = field, group = interaction(field, stage)),
                  alpha = 0.10, colour = NA) } +
  geom_line(linewidth = 0.6) +
  xscale +
  # Explicit legend order (motors above stages): ggplot2 >= 4.0 would otherwise stack the two legends the other way round.
  scale_colour_manual(values = cols_cmd, labels = c(m2 = "Motor 2", m3 = "Motor 3"), name = NULL,
                      guide = guide_legend(order = 1)) +
  scale_fill_manual(values = cols_cmd, guide = "none") +
  scale_linetype_manual(values = c(received = "solid", tampered = "22"),
                        name = NULL,
                        labels = c(received = "FC \u2192 ESC",
                                   tampered = "Tampered"),
                        guide = guide_legend(order = 2)) +
  labs(title = sprintf("Commanded Throttle (DShot Interceptor, %d ms mean)",
                       round(agg_bin_s * 1000)),
       x = NULL, y = "DShot Value") +
  base_theme + topright_legend

# Panel 3: Actual RPM (encoder ground truth).
# Motor 2 spins counter-clockwise, so the encoder reports it as negative.
# Spin direction is only a sign convention, so plot the magnitude |RPM| to make the motors directly comparable and positive.
rpm <- gt[gt$field %in% motors, ]
rpm$value <- abs(rpm$value)

p3 <- ggplot(rpm, aes(t, value, colour = field)) +
  phase_shade() +
  geom_line(linewidth = 0.5) +
  xscale +
  scale_y_continuous(labels = function(x)
    ifelse(x == 0, "0", paste0(x / 1000, "k"))) +   # 2000 -> 2k, 6000 -> 6k
  scale_colour_manual(values = cols_rpm,
                      labels = c(m2 = "Motor 2", m3 = "Motor 3"),
                      name = NULL) +
  labs(title = "Actual (abs.) RPM (Rotary Encoder)",
       x = "Time Relative to Attack Start (s)", y = "|RPM|") +
  base_theme + topright_legend

# Stack, aligned x-axes; 4:3 output. 
# Float the phase key as a standalone box in the figure's top-right corner.
stacked <- p1 / p2 / p3 +
  plot_layout(heights = c(1, 1.3, 1.3)) +
  plot_annotation(theme = theme(
    plot.title  = element_text(face = "bold"),
    plot.margin = margin(t = top_strip_pt, r = 5.5, b = 5.5, l = 5.5)))

plot <- wrap_elements(full = stacked) +
  # Inset the legend grob directly (not via `wrap_elements`, which would paint a white `plot.background` behind it).
  # The grob draws at its own size with a transparent surround, so only its own bordered box shows.
  # NOTE: For the animation:
  # inset_element(phase_legend,
  #              left = 0.827, bottom = legend_centre, right = 1.0, top = legend_centre,
  #              align_to = "full", clip = FALSE, on_top = TRUE)
  inset_element(phase_legend,
                left = 0.705, bottom = legend_centre, right = 1.0, top = legend_centre,
                align_to = "full", clip = FALSE, on_top = TRUE)
  
# We use cairo devices so Unicode glyphs (e.g., the arrow in "FC -> ESC") render. 
# The default pdf() device substitutes them.

# NOTE: Width for the animation:
# ggsave("throttle_rpm_divergence_20.pdf", plot, width = 14.23, height = 6,
#       device = cairo_pdf)                                    
# ggsave("throttle_rpm_divergence_20.png", plot, width = 14.23, height = 6, dpi = 320,
#       type = "cairo")
ggsave("throttle_rpm_divergence_20.pdf", plot, width = 8, height = 6,
       device = cairo_pdf)                                    # 4:3
ggsave("throttle_rpm_divergence_20.png", plot, width = 8, height = 6, dpi = 320,
       type = "cairo")
