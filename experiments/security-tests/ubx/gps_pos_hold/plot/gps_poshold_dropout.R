# GPS Position-Hold acceptance/dropout boundary.
# A gradual GPS-position drift does not evade Betaflight's Position-Hold error bound.
# Position Hold fails (POSH -> PHFL) once the injected latitude offset reaches ~21-33 m, regardless of how the offset is introduced:
# As a fine drift of +2.2 m per step (each step too small to be rejected as a jump), as a coarse ramp of +22 m per step, or as isolated jumps (step sweep).

library(ggplot2)

# Inputs (relative to this plot/ directory)
interceptor_file <- "../toe_interceptors.csv"   # measurement=gps + flightmode

U2M <- 0.0111132   # 1e-7 deg latitude -> metres (1 deg lat ~ 111320 m)

# Runs: Dispatch instant (t0, UTC = local GMT+2 - 2 h) + how long to draw after it.
# Two runs per condition; `scenario` groups them.
runs <- data.frame(
  name     = c("Base1","Base2","Fine1","Fine2","Ramp1","Ramp2","Sweep1","Sweep2"),
  scenario = c("Baseline","Baseline","Fine","Fine","Coarse","Coarse","Sweep","Sweep"),
  t0_iso   = c("2026-09-08T12:57:24.572Z","2026-09-08T13:01:32.136Z",
               "2026-09-08T13:04:22.385Z","2026-09-08T13:10:03.831Z",
               "2026-09-08T13:14:16.933Z","2026-09-08T13:17:04.580Z",
               "2026-09-08T13:20:14.618Z","2026-09-08T13:23:57.917Z"),
  stringsAsFactors = FALSE)

# Delivery-mode order + labels.
scen_levels <- c("Fine","Coarse","Sweep")
scen_labels <- c(
  Fine   = "Fine Drift  (+2.2 m / Step)",
  Coarse = "Coarse Ramp  (+22 m / Step)",
  Sweep  = "Step Sweep  (Isolated Jumps)")

t_min <- -2; t_max <- 40      # seconds relative to dispatch (the dropout region)
y_max <- 42                   # clip injected offset here (m); traces exit the top

# Font sizes (pt)
font_axis_title   <- 13
font_axis_text    <- 13
font_legend_text  <- 13
font_annot        <- 3.7      # geom_text size (mm-ish)

options(digits.secs = 6)

# Robust reader for InfluxDB annotated CSV (grep prefilter). 
# Reads only rows containing `prefilter` (a fixed substring) so the 490 MB file is never fully loaded. 
# `col_names` supplies an explicit schema (the flightmode rows have no seq/stage, so they are shorter than the gps rows' header).
read_influx <- function(path, prefilter, col_names) {
  con <- pipe(sprintf("LC_ALL=C grep -F %s %s", shQuote(prefilter), shQuote(path)), "r")
  on.exit(close(con))
  lines <- gsub("\r", "", readLines(con, warn = FALSE))
  lines <- lines[nzchar(trimws(lines))]
  df <- utils::read.csv(text = paste(lines, collapse = "\n"), header = FALSE,
                        col.names = col_names, check.names = FALSE,
                        fill = TRUE, stringsAsFactors = FALSE)
  df$time <- as.POSIXct(sub("Z$", "", df$time),
                        format = "%Y-%m-%dT%H:%M:%OS", tz = "UTC")
  df
}

gps_cols <- c("x","result","table","start","stop","time","value",
              "field","measurement","seq","stage")
fm_cols  <- c("x","result","table","start","stop","time","value",
              "field","measurement")

gps <- read_influx(interceptor_file, ",gps,", gps_cols)
gps <- gps[gps$measurement == "gps" & gps$field == "latitude", ]
gps$value <- as.numeric(gps$value)

fm <- read_influx(interceptor_file, ",flightmode", fm_cols)
fm <- fm[fm$measurement == "flightmode" & fm$field == "mode", ]

# Per-run assembly.
# For each run:
# 1) Window the samples,
# 2) set the true position from the run's own median received latitude,
# 3) express the injected offset (tampered for attacks, received for the baseline) in metres, and 
# 4) find the single POSH->PHFL instant.
trace_list <- list(); trans_list <- list()
for (i in seq_len(nrow(runs))) {
  t0 <- as.POSIXct(sub("Z$", "", runs$t0_iso[i]),
                   format = "%Y-%m-%dT%H:%M:%OS", tz = "UTC")
  is_base <- runs$scenario[i] == "Baseline"

  g <- gps[gps$time >= t0 + t_min - 3 & gps$time <= t0 + t_max + 3, ]
  base_lat <- stats::median(g$value[g$stage == "received"], na.rm = TRUE)
  src <- g[g$stage == if (is_base) "received" else "tampered", ]
  if (!nrow(src)) next
  src <- src[order(src$time), ]
  d <- data.frame(t = as.numeric(src$time - t0, units = "secs"),
                  offset = (src$value - base_lat) * U2M,
                  name = runs$name[i], scenario = runs$scenario[i],
                  stringsAsFactors = FALSE)
  d <- d[d$t >= t_min & d$t <= t_max, ]

  # POSH->PHFL transition (first PHFL after dispatch).
  m <- fm[fm$time >= t0 - 1 & fm$time <= t0 + t_max, ]
  m <- m[order(m$time), ]
  ph <- which(m$value == "PHFL")[1]
  t_tr <- if (is.na(ph)) Inf else as.numeric(m$time[ph] - t0, units = "secs")

  trace_list[[runs$name[i]]] <- d

  if (is.finite(t_tr)) {
    off_tr <- stats::approx(d$t, d$offset, xout = t_tr, rule = 2)$y
    trans_list[[runs$name[i]]] <- data.frame(
      t = t_tr, offset = off_tr, name = runs$name[i],
      scenario = runs$scenario[i], stringsAsFactors = FALSE)
  }
}
trace <- do.call(rbind, trace_list)
trans <- do.call(rbind, trans_list)

# Insert NA breaks at >1 s gaps per run so geom_line does not bridge the sweep's recovery windows (the sweep jumps out to the true fix and back between probes).
trace <- do.call(rbind, lapply(split(trace, trace$name), function(d) {
  d <- d[order(d$t), ]
  g <- which(c(FALSE, diff(d$t) > 1))
  if (!length(g)) return(d)
  br <- d[g, ]; br$offset <- NA; br$t <- d$t[g] - 1e-6
  d2 <- rbind(d, br); d2[order(d2$t), ]
}))

# Baseline is a control (reported in the caption rather than plotted).
trace <- trace[trace$scenario %in% scen_levels, ]
trans <- trans[trans$scenario %in% scen_levels, ]
trace$scenario <- factor(trace$scenario, levels = scen_levels)
trans$scenario <- factor(trans$scenario, levels = scen_levels)

# Observed dropout band = span of the POSH->PHFL transition offsets.
band_lo <- min(trans$offset); band_hi <- max(trans$offset)
message(sprintf("Dropout transitions (m): %s",
                paste(sprintf("%s=%.1f", trans$name, trans$offset), collapse = ", ")))
message(sprintf("Dropout band: %.1f - %.1f m", band_lo, band_hi))

# Colors: 
scen_cols <- c(Fine = "#0072B2", Coarse = "#009E73", Sweep = "#542788")
band_fill <- "#fb9706"   # amber, matching the attack-highlight colour in the other figures

# Plot: Injected offset over time, every attack run overlaid.
# Legend + marker key live inside the panel (bottom-right empty quarter).
p <- ggplot(trace, aes(t, offset, colour = scenario, group = name)) +
  # Displacement bound: A horizontal band spanning every observed drop.
  annotate("rect", xmin = t_min, xmax = t_max, ymin = band_lo, ymax = band_hi,
           fill = band_fill, alpha = 0.12) +
  annotate("segment", x = t_min, xend = t_max, y = band_lo, yend = band_lo,
           colour = band_fill, linewidth = 0.3, linetype = "dashed") +
  annotate("segment", x = t_min, xend = t_max, y = band_hi, yend = band_hi,
           colour = band_fill, linewidth = 0.3, linetype = "dashed") +
  annotate("text", x = t_max - 0.6, y = (band_lo + band_hi) / 2 + 1.8,
           label = sprintf("Position Hold Dropout Band (%.0f–%.0f m)", band_lo, band_hi),
           hjust = 1, vjust = 0, size = font_annot + 1.0, colour = "black", fontface = "bold") +
  annotate("text", x = t_max - 0.6, y = (band_lo + band_hi) / 2,
           label = "min–max of the 6 observed drops",
           hjust = 1, vjust = 1, size = font_annot + 1.0, colour = "black",
           fontface = "italic") +
  geom_vline(xintercept = 0, linetype = "dashed", colour = "grey60", linewidth = 0.3) +
  geom_line(linewidth = 0.8, na.rm = TRUE) +
  # POSH->PHFL drop marker (one per attack run).
  geom_point(data = trans, aes(t, offset, fill = scenario, shape = "drop"),
             inherit.aes = FALSE, size = 3.2, stroke = 0.7, colour = "black") +
  scale_colour_manual(values = scen_cols, breaks = scen_levels, labels = scen_labels,
                      name = NULL,
                      guide = guide_legend(order = 1, override.aes = list(linewidth = 1.1))) +
  scale_fill_manual(values = scen_cols, guide = "none") +
  scale_shape_manual(values = c(drop = 21),
                     labels = c(drop = "Position Hold Drops (POSH \u2192 PHFL)"), name = NULL,
                     guide = guide_legend(order = 2,
                       override.aes = list(fill = "grey30", colour = "black",
                                           size = 3.2, stroke = 0.7))) +
  scale_x_continuous(limits = c(t_min, t_max), breaks = seq(0, 40, 10),
                     expand = expansion(mult = c(0, 0))) +
  coord_cartesian(ylim = c(-1, y_max)) +
  labs(x = "Time Relative to Attack Start (s)",
       y = "Injected Position Offset From True Fix (m)") +
  theme_bw(base_size = 11) +
  # Widen the figure's right margin so the "40" tick label has whitespace to render into (the panel still ends exactly at t=40; the data region is not stretched).
  theme(plot.margin = margin(t = 5.5, r = 14, b = 5.5, l = 5.5),
        panel.grid.minor = element_blank(),
        axis.title  = element_text(size = font_axis_title),
        axis.text   = element_text(size = font_axis_text),
        plot.caption = element_text(size = 9.5, hjust = 0, colour = "grey35",
                                    margin = margin(t = 7)),
        legend.position = "inside",
        legend.position.inside = c(0.975, 0.03),   # right gap (0.03) == bottom gap (0.03)
        legend.justification = c(1, 0),
        legend.box = "vertical",
        legend.box.just = "left",   # left-align the two guides so the dot sits under the lines
        legend.box.background = element_rect(fill = "#FFFFFFE6", colour = "grey30",
                                             linewidth = 0.3),
        legend.box.margin = margin(5, 7, 5, 7),
        legend.background = element_rect(fill = NA, colour = NA),
        legend.key = element_rect(fill = "#FFFFFF00", colour = NA),
        legend.key.width = unit(26, "pt"),
        legend.spacing.y = unit(1, "pt"),
        legend.text = element_text(size = font_legend_text),
        legend.margin = margin(1, 2, 1, 2))

ggsave("gps_poshold_dropout.pdf", p, width = 8, height = 6, device = cairo_pdf)
ggsave("gps_poshold_dropout.png", p, width = 8, height = 6, dpi = 320, type = "cairo")
message("wrote gps_poshold_dropout.pdf / .png")
