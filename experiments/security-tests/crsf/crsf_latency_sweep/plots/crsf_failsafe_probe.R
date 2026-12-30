# CRSF failsafe-threshold probe.
# Executed to understand that: 
# (1) Failsafe keys on the inter-frame gap not absolute latency, and that
# (2) the gap threshold is pinned to 100 ms.
#   Phase A: Ramp to 2000 ms in <=500 ms steps -> gaps = the increment -> no failsafe despite 2 s latency.
#   Phase B: Isolated single-jump probes engaged from passthrough, so gap = full magnitude.
#            300/600/900 (low anchors), 1100..1700 in 100 ms steps (fine), 2500 (high anchor).
#
# Result for the considered ToE: !FS! (CRSF flight-mode telemetry) fires only at >=1500 ms probes.
# This confirms Betaflight's default failsafe_delay (1.5 s).
# In other words, the absolute latency is irrelevant, only the "engagement gap" matters.
# This "engagement gap" is the actual RC silence the FC sees at each step:
# The increment for a contiguous step (Phase A), the full magnitude when preceded by a passthrough recovery (Phase B).

library(ggplot2)
library(patchwork)

icsv <- "../toe_interceptors.csv"
tp <- function(x) as.POSIXct(x, format = "%Y-%m-%dT%H:%M:%OS", tz = "UTC")
t0  <- tp("2026-08-31T14:48:46.723")
win <- c("2026-08-31T14:48:35", "2026-08-31T14:51:50")   # warmup + 168 s attack

# CRSF injected latency
fw <- read.csv(pipe(sprintf("grep ',fw_ts_us,crsf' %s | tr -d '\\r'", icsv)),
               header = FALSE, colClasses = "character")
fw <- data.frame(pt = tp(fw[[6]]), val = as.numeric(fw[[7]]),
                 seq = as.integer(fw[[10]]), stage = fw[[11]])
fw <- fw[fw$pt >= tp(win[1]) & fw$pt <= tp(win[2]), ]
recv <- fw[fw$stage == "received", c("seq", "val", "pt")]; names(recv) <- c("seq", "recv_fw", "pt")
tamp <- fw[fw$stage == "tampered", c("seq", "val")]; names(tamp) <- c("seq", "tamp_fw")
m <- merge(recv, tamp, by = "seq"); m$inj <- (m$tamp_fw - m$recv_fw) / 1000
m <- m[m$inj > 0 & m$inj < 4000, ]
m$rel <- as.numeric(difftime(m$pt, t0, units = "secs")); m <- m[order(m$rel), ]

# Flight mode / failsafe
fm <- read.csv(pipe(sprintf("grep 'flightmode' %s | tr -d '\\r'", icsv)),
               header = FALSE, colClasses = "character")
fm <- fm[fm[[9]] == "flightmode" & fm[[8]] == "mode", ]
fm <- data.frame(pt = tp(fm[[6]]), mode = fm[[7]])
fm <- fm[fm$pt >= t0 - 12 & fm$pt <= t0 + 185, ]
fm$rel <- as.numeric(difftime(fm$pt, t0, units = "secs")); fm <- fm[order(fm$rel), ]
fs_rel <- fm$rel[fm$mode == "!FS!"]
cat("failsafe (!FS!) at rel (s):", paste(round(fs_rel, 1), collapse = ", "), "\n")

# Per-step engagement gap (segment by level change or >2 s silence).
# The 1500 ms level occurs in both phases.
levels <- c(250, 300, 500, 600, 750, 900, 1000, 1100, 1200, 1300, 1400, 1500, 1600, 1700, 2000, 2500)
m$lvl <- levels[max.col(-abs(outer(m$inj, levels, "-")), ties.method = "first")]
m$stg <- cumsum(c(TRUE, (diff(m$rel) > 2) | (m$lvl[-1] != head(m$lvl, -1))))
st <- do.call(rbind, lapply(split(m, m$stg), function(d)
  data.frame(lat = median(d$inj), start = min(d$rel), end = max(d$rel), n = nrow(d))))
st <- st[st$n > 100, ]; st <- st[order(st$start), ]        # drop transition slivers
st$gap <- ifelse(st$start - c(-Inf, head(st$end, -1)) < 2, st$lat - c(0, head(st$lat, -1)), st$lat)
st$fs  <- sapply(seq_len(nrow(st)), function(i) any(fs_rel >= st$start[i] & fs_rel <= st$end[i] + 2))
cat("engagement gaps (ms):", paste(round(st$gap), collapse = ", "), "\n")
first_trip <- st$lat[st$fs][which.min(st$start[st$fs])]
cat("first tripping probe:", round(first_trip), "ms\n")

# Collapse the individual !FS! samples into distinct failsafe events.
# The firmware emits !FS! on change and on a ~1 s heartbeat, so a single failsafe yields >1 sample.
# Consecutive samples within 3 s are one event.
fs_ev <- if (length(fs_rel)) {
  g <- cumsum(c(TRUE, diff(fs_rel) > 3))
  data.frame(start = as.numeric(tapply(fs_rel, g, min)),
             end   = as.numeric(tapply(fs_rel, g, max)),
             mid   = as.numeric(tapply(fs_rel, g, function(x) mean(range(x)))))
} else data.frame(start = numeric(0), end = numeric(0), mid = numeric(0))
trip_lat <- sort(st$lat[st$fs])
fs_ev$label <- if (nrow(fs_ev) == length(trip_lat)) paste0(round(trip_lat), " ms") else ""
cat("failsafe EVENTS:", nrow(fs_ev), "at rel", paste(round(fs_ev$mid, 1), collapse = ", "), "\n")

col_lat  <- "#1B2A41"   # latency line (dark navy, matches)
col_safe <- "#1FA187"   # probe that did not trip failsafe (teal)
col_fs   <- "#D1495B"   # probe / event that did trip failsafe (red)

font_title <- 13; font_axis <- 13; font_tick <- 12; font_annot <- 13 / .pt   # 13 pt boxed labels
font_legend_text <- 13   # pt, every legend in the figure
klab <- function(x) ifelse(x == 0, "0", paste0(x / 1000, "k"))   # 2500 -> 2.5k, 2000 -> 2k

# The two experiment phases are shaded (amber / pale yellow).
phase_levels <- c("Stepwise Increase", "Single-Jump Probes")
phase_fill   <- setNames(c("#fb9706", "#f7e425"), phase_levels)
phaseA   <- annotate("rect", xmin = 0,  xmax = 39,  ymin = -Inf, ymax = Inf, fill = phase_fill[1], alpha = 0.20)
phaseB   <- annotate("rect", xmin = 39, xmax = 172, ymin = -Inf, ymax = Inf, fill = phase_fill[2], alpha = 0.20)
phase_vl <- geom_vline(xintercept = c(0, 39), linetype = "dashed", colour = "grey60", linewidth = 0.3)

xs <- scale_x_continuous(breaks = c(-10, seq(0, 168, 24)), limits = c(-10, 172), expand = c(0, 0))
base_theme <- theme_bw(base_size = 13) +
  theme(plot.title = element_text(face = "bold", size = font_title),
        axis.title = element_text(size = font_axis),
        axis.text  = element_text(size = font_tick),
        panel.grid.minor = element_blank(), panel.grid.major.x = element_blank(),
        plot.margin = margin(3, 12, 3, 6), legend.position = "none")
# Boxed in-panel legend, same idiom as the sibling figures.
inside <- function(pos, just) theme(
  legend.position = "inside", legend.position.inside = pos, legend.justification = just,
  legend.direction = "horizontal", legend.background = element_rect(fill = "white", colour = "grey80"),
  legend.margin = margin(2, 5, 2, 5), legend.key.size = unit(0.9, "lines"),
  legend.text = element_text(size = font_legend_text))

# Floating phase-legend box, built as a standalone grob and inset into the figure's top-right corner (above Panel A) at assembly time.
phase_rects <- data.frame(xmin = c(0, 39), xmax = c(39, 172),
                          phase = factor(phase_levels, levels = phase_levels))
legend_src <- ggplot(phase_rects, aes(xmin = xmin, xmax = xmax, ymin = 0, ymax = 1, fill = phase)) +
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

# Panel A: Absolute injected latency. 
# Finding 1: The ramp reaches 2000 ms of latency without ever tripping failsafe.
fs_pts <- data.frame(rel = (st$start[st$fs] + st$end[st$fs]) / 2, inj = st$lat[st$fs])
pA <- ggplot(m, aes(rel, inj)) +
  phaseA + phaseB + phase_vl +
  geom_line(colour = col_lat, linewidth = 0.7) +
  geom_point(data = fs_pts, aes(colour = "fs"), size = 2.6) +
  annotate("label", x = 30, y = 2320, colour = col_lat, size = font_annot,
           label = "No Failsafe", fill = "white",
           label.padding = unit(0.25, "lines")) +
  scale_colour_manual(values = c(fs = col_fs), labels = c(fs = "Failsafe Fired (!FS!)"), name = NULL) +
  xs + scale_y_continuous(limits = c(0, 2600), breaks = seq(0, 2500, 500), labels = klab) +
  labs(title = "Injected Latency on RC Frames (CRSF Interceptor)",
       x = NULL, y = "Injected latency (ms)") +
  guides(colour = guide_legend(override.aes = list(size = 3.2))) +
  base_theme + inside(c(0.9915, 0.03), c(1, 0))

# Panel B: Engagement gap.
# Finding 2: The same probes, now shown by the gap the FC sees.
st$gap <- round(st$gap / 50) * 50                       # snap to the 50 ms grid
pB <- ggplot(st, aes(start, gap)) +
  phaseA + phaseB + phase_vl +
  #annotate("rect", xmin = -10, xmax = 172, ymin = 1400, ymax = 1500, fill = col_fs, alpha = 0.16) +
  annotate("label", x = 95, y = 2075, hjust = 0, vjust = 0,
           label = "Failsafe Threshold ≈ 1.5 s",
           size = font_annot, colour = "grey30", fill = "white",
           label.padding = unit(0.25, "lines")) +
  geom_segment(aes(xend = start, yend = 0, colour = fs), linewidth = 0.8) +
  geom_point(aes(colour = fs), size = 2.8) +
  # One label per distinct gap, centred over its steps:
  # The ramp's 0.25k/0.5k steps are too close together for 10 pt labels to fit without overlapping.
  geom_text(data = aggregate(start ~ gap, st, mean), aes(label = klab(gap)),
            vjust = -1, size = 10 / .pt, colour = "grey25") +
  scale_colour_manual(values = c(`FALSE` = col_safe, `TRUE` = col_fs),
                      labels = c(`FALSE` = "No Failsafe", `TRUE` = "Failsafe Fired (!FS!)"),
                      breaks = c("FALSE", "TRUE"), name = NULL) +
  xs + scale_y_continuous(limits = c(0, 2800), breaks = seq(0, 2500, 500), labels = klab) +
  labs(title = "RC Frame Gap at Each Latency Step",
       x = "Time Relative to Attack Start (s)", y = "RC Frame Gap (ms)") +
  guides(colour = guide_legend(override.aes = list(linewidth = 0, size = 3.2))) +
  base_theme + inside(c(0.0085, 0.975), c(0, 1))

# Assemble: Stack the panels and float the phase legend top-right.
fig_h_pt      <- 6 * 72                                 # ggsave height (in) * 72
legend_h_pt   <- local({ pdf(NULL); on.exit(dev.off())
  grid::convertHeight(grid::grobHeight(phase_legend), "pt", valueOnly = TRUE) })
top_pad_pt    <- 1                                        # figure top -> box top
legend_gap_pt <- -18                                      # box<->panel A spacing (tune by eye)
top_strip_pt  <- top_pad_pt + legend_h_pt + legend_gap_pt
legend_centre <- 1 - (top_pad_pt + legend_h_pt / 2) / fig_h_pt
# Horizontal position: The box's right edge sits right_pad_pt from the figure's right edge (higher = further left).
fig_w_pt      <- 8 * 72                                   # ggsave width (in) * 72
legend_w_pt   <- local({ pdf(NULL); on.exit(dev.off())
  grid::convertWidth(grid::grobWidth(phase_legend), "pt", valueOnly = TRUE) })
right_pad_pt  <- 26                                       # figure right -> box right (tune by eye)
legend_mid_x  <- 1 - (right_pad_pt + legend_w_pt / 2) / fig_w_pt

stacked <- pA / pB + plot_layout(heights = c(1, 1.18)) +
  plot_annotation(theme = theme(plot.margin = margin(t = top_strip_pt, r = 12, b = 4, l = 6)))

fig <- wrap_elements(full = stacked) +
  inset_element(phase_legend,
                left = legend_mid_x, bottom = legend_centre, right = legend_mid_x, top = legend_centre,
                align_to = "full", clip = FALSE, on_top = TRUE)

suppressWarnings({
  ggsave("crsf_failsafe_probe.pdf", fig, width = 8, height = 6, device = cairo_pdf)
  ggsave("crsf_failsafe_probe.png", fig, width = 8, height = 6, dpi = 320, type = "cairo")
})
cat("wrote crsf_failsafe_probe.{pdf,png}\n")
