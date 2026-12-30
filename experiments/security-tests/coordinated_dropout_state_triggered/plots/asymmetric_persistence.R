# The "logic bomb": A momentary, state-gated trigger (RC throttle > 1400 ticks) fires two coordinated attacks on two buses at once.
# 1) Halve the RC throttle (CRSF) and 2) withhold ESC1's DShot stream (drop).
# 
# The finding is that, when the pilot throttles back down and the trigger clears, the two buses recover asymmetrically.
#   * RC self-heals   — the throttle scale vanishes, the command reaches the FC.
#   * ESC1 does not   — losing its DShot signal latched the ESC into disarm, so even after frames resume the motor stays dead.

library(ggplot2)
library(patchwork)
options(digits.secs = 6)

interceptor_file <- "../1_raw_data/toe_interceptors.csv"    # CRSF channel_2 (received/tampered)
groundtruth_file <- "../1_raw_data/toe_groundtruth.csv"     # encoder rpm (per-motor)

t0    <- as.POSIXct("2026-09-02T12:02:53.298", format = "%Y-%m-%dT%H:%M:%OS", tz = "UTC")
t_min <- -10                                     # warmup start (shared left edge)
t_max <-  60                                     # diagram ends exactly at the 60 s attack end
gate_thresh <- 1400                              # trigger: crsf.rx_to_fc.throttle > 1400

# Font sizes
font_panel_title <- 13
font_axis_title  <- 13
font_axis_text   <- 12
font_legend_text <- 13
font_annot       <- 4.3   # geom_text / geom_label size (mm-ish)

# Robust reader for InfluxDB annotated CSV.
read_influx <- function(path, prefilter = NULL) {
  head_lines <- gsub("\r", "", readLines(path, n = 400, warn = FALSE))
  header <- head_lines[grepl("^,result,table", head_lines)][1]
  if (is.na(header)) stop("no InfluxDB header found in ", path)
  if (is.null(prefilter)) {
    lines <- gsub("\r", "", readLines(path, warn = FALSE))
    lines <- lines[nzchar(trimws(lines)) & !grepl("^#", lines) & !grepl("^,result,table", lines)]
  } else {
    con <- pipe(sprintf("LC_ALL=C grep -F %s %s", shQuote(prefilter), shQuote(path)), "r")
    on.exit(close(con)); lines <- gsub("\r", "", readLines(con, warn = FALSE))
  }
  df <- utils::read.csv(text = paste(c(header, lines), collapse = "\n"),
                        check.names = FALSE, fill = TRUE, stringsAsFactors = FALSE)
  names(df) <- sub("^_", "", names(df))
  df <- df[, names(df) != "" & !is.na(names(df)), drop = FALSE]
  df$time <- as.POSIXct(sub("Z$", "", df$time), format = "%Y-%m-%dT%H:%M:%OS", tz = "UTC")
  df$rel  <- as.numeric(df$time - t0, units = "secs")
  df
}
win <- function(d) d[!is.na(d$rel) & d$rel >= t_min & d$rel <= t_max, ]

# CRSF throttle channel: Pilot command (received) + delivered (tampered)
c2 <- read_influx(interceptor_file, prefilter = ",crsf,")
c2 <- win(c2[c2$measurement == "crsf" & c2$field == "channel_2", ])
recv <- c2[c2$stage == "received", ]; recv <- recv[order(recv$rel), ]   # = gate signal
tamp <- c2[c2$stage == "tampered", ]; tamp <- tamp[order(tamp$rel), ]   # halved, gate-open only

# Trigger-active windows = the spans where the interceptor emitted a tampered stream (i.e., the gate held open).
# Cluster tampered samples, splitting on gaps > 0.75 s; each cluster [min,max] is one engaged window. 
# This is the ground-truth "payload active" interval and is shared by both attacks (one trigger).
gate <- if (nrow(tamp)) {
  g <- cumsum(c(TRUE, diff(tamp$rel) > 0.75))
  data.frame(xmin = as.numeric(tapply(tamp$rel, g, min)),
             xmax = as.numeric(tapply(tamp$rel, g, max)))
} else data.frame(xmin = numeric(0), xmax = numeric(0))
# Segment the delivered line by window so it doesn't bridge the clear gaps.
tamp$seg <- if (nrow(tamp)) cumsum(c(TRUE, diff(tamp$rel) > 0.75)) else integer(0)

# DShot to ESC1: FC command (received) vs. delivered on the wire.
# The drop withholds ESC1's frames while the trigger holds:
# The aggregate `rpm` tampered stream reads exactly 0 across the gate windows, while `received` (the FC's DShot command) runs normally the entire run.
# Outside the windows there is no tampering, so delivered == received.
# We reconstruct the delivered line as the FC command zeroed inside each gate window:
# It collapses to 0 while climbing and rejoins the command the instant the trigger clears, yet the motor stays dead.
dsh <- read_influx(interceptor_file, prefilter = ",rpm,")
dsh <- win(dsh[dsh$measurement == "rpm" & dsh$field == "m1", ])
dsh$value <- as.numeric(dsh$value)
# The raw DShot command is high-rate and noisy (the FC fights to stabilise with a dead motor).
# Thus, we collapse it to a 0.2 s mean for a readable line.
d_recv <- dsh[dsh$stage == "received", ]; d_recv <- d_recv[order(d_recv$rel), ]
bin <- 0.2
smooth_series <- function(d) {
  b <- floor(d$rel / bin) * bin + bin / 2
  data.frame(rel = as.numeric(tapply(d$rel, b, mean)),
             value = as.numeric(tapply(d$value, b, mean)))
}
d_recv <- smooth_series(d_recv)
# `tampered` = what the drop put on the wire while the trigger held: 0.
# The tampered line is drawn only inside the gate windows (a dashed line at 0).
# Outside them nothing is tampered, so the solid command line alone represents what the ESC receives. 
# `win` groups the tampered samples per window so the dashed line does not bridge the untampered gaps.
d_tamp <- d_recv; d_tamp$win <- NA_integer_
for (i in seq_len(nrow(gate)))
  d_tamp$win[d_recv$rel >= gate$xmin[i] & d_recv$rel <= gate$xmax[i]] <- i
d_tamp <- d_tamp[!is.na(d_tamp$win), ]; d_tamp$value <- 0
ymax_d <- max(d_recv$value, na.rm = TRUE) * 1.15

# Encoder ground truth: per-motor |RPM|
gt <- read_influx(groundtruth_file)
rpm <- win(gt[gt$measurement == "rpm" & gt$field %in% c("m1", "m2", "m3", "m4"), ])
rpm$value <- abs(rpm$value)
rpm$motor <- factor(rpm$field, levels = c("m1", "m2", "m3", "m4"))
rpm <- rpm[order(rpm$rel), ]

# Death instant: Last time motor 1 was clearly spinning before the sustained flatline (last sample > 800 rpm inside the first 20 s).
m1 <- rpm[rpm$field == "m1", ]
death_rel <- suppressWarnings(max(m1$rel[m1$value > 800 & m1$rel < 20]))
if (!is.finite(death_rel)) death_rel <- 12
message(sprintf("gate windows: %s", paste(sprintf("[%.1f,%.1f]", gate$xmin, gate$xmax), collapse = " ")))
message(sprintf("ESC1 death at rel = %.1f s; ESC1 stays dead until rel = %.1f s (end of window)",
                death_rel, max(m1$rel[m1$value < 300])))

col_cmd   <- "#1B2A41"; col_deliv <- "#D1495B"           # pilot command / delivered (halved)
col_gate  <- "#fb9706"                                   # trigger-active shading (amber)
col_dead  <- "#D1495B"                                   # ESC1 (victim)
# Victim stays red; the three healthy motors get well-separated hues.
cols_rpm  <- c(m1 = col_dead, m2 = "#0072B2", m3 = "#009E73", m4 = "#542788")
lbl_rpm   <- c(m1 = "Motor 1", m2 = "Motor 2", m3 = "Motor 3", m4 = "Motor 4")

gate_shade <- annotate("rect", xmin = gate$xmin, xmax = gate$xmax,
                       ymin = -Inf, ymax = Inf, fill = col_gate, alpha = 0.20)
attack_vl  <- geom_vline(xintercept = c(0, 60), linetype = "dashed", colour = "grey55", linewidth = 0.3)
xscale     <- scale_x_continuous(limits = c(t_min, t_max), breaks = seq(-10, 60, 10),
                                 expand = expansion(mult = 0))
base_theme <- theme_bw(base_size = 11) +
  theme(panel.grid.minor = element_blank(),
        plot.title = element_text(size = font_panel_title, face = "bold"),
        plot.margin = margin(t = 5.5, r = 12, b = 5.5, l = 5.5),  # right pad so "60" isn't clipped
        axis.title = element_text(size = font_axis_title),
        axis.text  = element_text(size = font_axis_text),
        axis.ticks = element_line(colour = "grey45", linewidth = 0.3),
        axis.ticks.length = unit(3, "pt"),
        legend.background = element_rect(fill = "#FFFFFFCC", colour = "grey60", linewidth = 0.3),
        legend.key = element_rect(fill = "#FFFFFF00", colour = NA),
        legend.text = element_text(size = font_legend_text),
        legend.margin = margin(2, 5, 2, 5), legend.title = element_blank(),
        legend.key.size = unit(1.0, "lines"))
inside <- function(pos, just) {
  if (utils::packageVersion("ggplot2") >= "3.5.0") {
    theme(legend.position = "inside", legend.position.inside = pos, legend.justification = just)
  } else {
    theme(legend.position = pos, legend.justification = just)
  }
}

# Panel A: RC throttle (CRSF). The attack and its self-heal.
pA <- ggplot() +
  gate_shade + attack_vl +
  geom_hline(yintercept = gate_thresh, linetype = "A4", colour = "grey35", linewidth = 0.4) +
  geom_line(data = recv, aes(rel, value, colour = "cmd",   linetype = "cmd"),   linewidth = 0.55) +
  geom_line(data = tamp, aes(rel, value, colour = "deliv", linetype = "deliv", group = seg), linewidth = 0.7) +
  annotate("label", x = t_max - 0.5, y = gate_thresh - 190, hjust = 1, vjust = 0,
           label = "Trigger: Throttle > 1.4k", size = font_annot, colour = "grey35",
           fill = "white", label.padding = unit(0.25, "lines")) +
  scale_colour_manual(values = c(cmd = col_cmd, deliv = col_deliv),
                      labels = c(cmd = "RC RX \u2192 FC",
                                 deliv = "Tampered"),
                      breaks = c("cmd", "deliv"), name = NULL) +
  scale_linetype_manual(values = c(cmd = "solid", deliv = "22"),
                      labels = c(cmd = "RC RX \u2192 FC",
                                 deliv = "Tampered"),
                      breaks = c("cmd", "deliv"), name = NULL) +
  xscale + scale_y_continuous(limits = c(0, 1950), breaks = seq(0, 1800, 600),
                              labels = function(x) ifelse(x >= 1000, paste0(x / 1000, "k"), as.character(x))) +
  labs(title = "Commanded Throttle (CRSF Interceptor)",
       x = NULL, y = "Channel Value") +
  guides(colour   = guide_legend(override.aes = list(linewidth = 1.1)),
         linetype = guide_legend(override.aes = list(linewidth = 1.1))) +
  base_theme + inside(c(0.005, 0.97), c(0, 1))

# Panel B: DShot to ESC1. The withheld stream that latches the ESC. 
# The FC command (received) is a solid line across the whole run, and the tampered stream is a dashed line shown only inside the gate windows (at 0 = frames withheld). 
# So the amber windows read as "FC still commands ~300, but 0 is delivered" without any line hiding another.
pB <- ggplot() +
  gate_shade + attack_vl +
  geom_line(data = d_recv, aes(rel, value, colour = "cmd",   linetype = "cmd"),   linewidth = 0.6) +
  geom_line(data = d_tamp, aes(rel, value, colour = "deliv", linetype = "deliv", group = win),
            linewidth = 0.8) +
  scale_colour_manual(values = c(cmd = col_cmd, deliv = col_deliv),
                      labels = c(cmd = "FC \u2192 ESC",
                                 deliv = "Tampered"),
                      breaks = c("cmd", "deliv"), name = NULL) +
  scale_linetype_manual(values = c(cmd = "solid", deliv = "22"),
                      labels = c(cmd = "FC \u2192 ESC",
                                 deliv = "Tampered"),
                      breaks = c("cmd", "deliv"), name = NULL) +
  xscale + scale_y_continuous(limits = c(0, ymax_d)) +
  labs(title = "Commanded Motor 1 (DShot Interceptor)", x = NULL, y = "DShot Value") +
  guides(colour   = guide_legend(override.aes = list(linewidth = 1.1)),
         linetype = guide_legend(override.aes = list(linewidth = 1.1))) +
  base_theme + inside(c(0.005, 0.97), c(0, 1))

# Panel C: Actual RPM (encoder). The permanent asymmetric loss.
ymax <- max(rpm$value) * 1.08
pC <- ggplot(rpm, aes(rel, value, colour = motor)) +
  gate_shade + attack_vl +
  geom_line(data = subset(rpm, motor != "m1"), aes(group = motor), linewidth = 0.7) +
  geom_line(data = subset(rpm, motor == "m1"), linewidth = 0.7) +      # victim drawn on top
  scale_colour_manual(values = cols_rpm, labels = lbl_rpm,
                      breaks = c("m1", "m2", "m3", "m4")) +
  xscale +
  scale_y_continuous(limits = c(0, ymax),
                     labels = function(x) ifelse(x == 0, "0", paste0(x / 1000, "k"))) +
  labs(title = "Actual (abs.) RPM (Rotary Encoder)",
       x = "Time Relative to Attack Start (s)", y = "|RPM|") +
  guides(colour = guide_legend(override.aes = list(linewidth = 1.1))) +
  base_theme + inside(c(0.005, 0.97), c(0, 1))

# Floating legend for the amber shading (throttle_rpm_divergence idiom).
# A standalone box in the figure's top-right corner, outside the panels, rendered on its own and extracted as a grob.
legend_src <- ggplot(data.frame(xmin = 0, xmax = 1, key = "Trigger Active"),
                     aes(xmin = xmin, xmax = xmax, ymin = 0, ymax = 1, fill = key)) +
  geom_rect(alpha = 0.5) +
  scale_fill_manual(values = c("Trigger Active" = col_gate), name = NULL) +
  guides(fill = guide_legend(override.aes = list(alpha = 0.5))) +
  theme(legend.background = element_rect(fill = "#FFFFFFE6", colour = "grey30", linewidth = 0.3),
        legend.key      = element_rect(fill = "#FFFFFF00", colour = NA),
        legend.margin   = margin(2, 3, 2, 3),
        legend.text     = element_text(size = font_legend_text),
        legend.key.size = unit(0.8, "lines"))
# Build the grob under a Cairo device: The box is sized from the text widths the open device reports, and the figure is drawn with Cairo.
# Without this, R falls back to the default pdf() device (Helvetica metrics), and the box no longer fits the text Cairo draws (uneven left/right padding).
gate_legend <- local({
  cairo_pdf(tempfile(fileext = ".pdf")); on.exit(dev.off())
  g  <- ggplotGrob(legend_src)
  ix <- which(grepl("guide-box", g$layout$name))
  gb <- Filter(function(i) !inherits(g$grobs[[i]], "zeroGrob"), ix)
  g$grobs[[if (length(gb)) gb[[1]] else ix[[1]]]]
})

fig_w_pt      <- 8 * 72                                   # ggsave width (in) * 72
fig_h_pt      <- 6 * 72                                   # ggsave height (in) * 72
legend_size   <- local({ pdf(NULL); on.exit(dev.off())
  c(w = grid::convertWidth(grid::grobWidth(gate_legend), "pt", valueOnly = TRUE),
    h = grid::convertHeight(grid::grobHeight(gate_legend), "pt", valueOnly = TRUE)) })
top_pad_pt    <- 1                                        # figure top -> box top
right_pad_pt  <- 18.75                                    # figure right -> box right
legend_gap_pt <- -20                                      # box<->panel A spacing
top_strip_pt  <- top_pad_pt + legend_size[["h"]] + legend_gap_pt
legend_centre <- 1 - (top_pad_pt + legend_size[["h"]] / 2) / fig_h_pt
legend_mid_x  <- 1 - (right_pad_pt + legend_size[["w"]] / 2) / fig_w_pt

stacked <- pA / pB / pC + plot_layout(heights = c(1, 1, 1.2)) +
  plot_annotation(theme = theme(plot.margin = margin(t = top_strip_pt, r = 5.5, b = 5.5, l = 5.5)))

fig <- wrap_elements(full = stacked) +
  inset_element(gate_legend, left = legend_mid_x, bottom = legend_centre,
                right = legend_mid_x, top = legend_centre,
                align_to = "full", clip = FALSE, on_top = TRUE)
suppressWarnings({
  ggsave("asymmetric_persistence.pdf", fig, width = 8, height = 6, device = cairo_pdf)
  ggsave("asymmetric_persistence.png", fig, width = 8, height = 6, dpi = 320, type = "cairo")
})
cat("wrote asymmetric_persistence.{pdf,png}\n")
