# throttle_rpm_divergence_20 — reveal animation (frames -> mp4)
# =============================================================================
# Animates the static figure over the -10..62 s window: everything (axes,
# legends, phase shading, the floated phase box) stays fixed and visible from the
# first frame; only the data LINES grow as `reveal_t` advances -- i.e. a
# gganimate-style transition_reveal, but done by rendering the exact patchwork
# figure per frame and encoding with ffmpeg (gganimate can't animate a
# patchwork/inset composition).
#
# It reuses the static script: `source()` loads the prepared data (gp, agg, rpm)
# and all the plot furniture (colours, phase_shade, xscale, base_theme,
# topright_legend, phase_legend, legend_centre, top_strip_pt, ...). Then
# build_figure(reveal_t) rebuilds the same figure with the line data filtered to
# t <= reveal_t and FIXED y-limits so the axes never jump.
#
#   Rscript throttle_rpm_divergence_anim.R
#   N_FRAMES=12 Rscript throttle_rpm_divergence_anim.R   # quick preview
# =============================================================================

# ---- Config -----------------------------------------------------------------
# Video length is DURATION_S (seconds) at FPS frames/s -> n_frames = round(DURATION_S*FPS).
# Set N_FRAMES to override the count directly. Resolution = frame_w*DPI x frame_h*DPI
# (DPI 240 -> 1920x1440; both dims stay even, as yuv420p requires).
fps        <- as.integer(Sys.getenv("FPS", "24"))          # playback rate
duration_s <- as.numeric(Sys.getenv("DURATION_S", "70"))   # target video length (s)
n_frames   <- as.integer(Sys.getenv("N_FRAMES",             # override count if set
                                     as.character(round(duration_s * fps))))
out_mp4    <- "throttle_rpm_divergence_20.mp4"
frame_dir  <- "frames"
frame_w    <- 14; frame_h <- 6                              # inches
frame_dpi  <- as.integer(Sys.getenv("DPI", "320"))         # 240 -> 1920x1440

# ---- Load data + furniture (also renders the static figure once) ------------
source("throttle_rpm_divergence.R")

# Fixed y-limits from the FULL data, so panels 2 & 3 don't rescale per frame.
ylim_cmd <- { r <- range(agg$value, na.rm = TRUE); c(0, r[2] * 1.03) }
ylim_rpm <- c(0, max(rpm$value, na.rm = TRUE) * 1.05)

# Rebuild the exact figure with the lines revealed up to `reveal_t`. `limits=` on
# each scale keeps every legend entry present even before its series has data.
build_figure <- function(reveal_t) {
  gpf  <- gp[gp$t   <= reveal_t, ]
  aggf <- agg[agg$t <= reveal_t, ]
  rpmf <- rpm[rpm$t <= reveal_t, ]

  # The gamepad is sample-and-hold, so extend its last value to the playhead
  # (otherwise the step line stops at the last update, lagging the other panels).
  if (nrow(gpf)) { hold <- gpf[nrow(gpf), ]; hold$t <- reveal_t; gpf <- rbind(gpf, hold) }

  p1 <- ggplot(gpf, aes(t, value, colour = "Throttle Input")) +
    phase_shade() +
    geom_step(linewidth = 0.4, direction = "hv") +
    geom_point(size = 0.5, alpha = 0.5) +
    xscale + scale_y_continuous(limits = c(0, 100)) +
    scale_colour_manual(values = c("Throttle Input" = col_gamepad),
                        limits = "Throttle Input", name = NULL) +
    labs(title = "Pilot Stick Input (Gamepad, Sample-and-Hold)",
         x = NULL, y = "Throttle (%)") +
    base_theme + topright_legend

  p2 <- ggplot(aggf, aes(t, value, colour = field, linetype = stage)) +
    phase_shade() +
    geom_line(linewidth = 0.6) +
    xscale + coord_cartesian(ylim = ylim_cmd) +
    scale_colour_manual(values = cols_cmd, limits = motors,
                        labels = c(m2 = "Motor 2", m3 = "Motor 3"), name = NULL) +
    scale_linetype_manual(values = c(received = "solid", tampered = "22"),
                          limits = c("received", "tampered"), name = NULL,
                          labels = c(received = "FC → ESC", tampered = "Tampered")) +
    labs(title = sprintf("Commanded Throttle (DShot Interceptor, %d ms mean)",
                         round(agg_bin_s * 1000)),
         x = NULL, y = "DShot Value") +
    base_theme + topright_legend

  p3 <- ggplot(rpmf, aes(t, value, colour = field)) +
    phase_shade() +
    geom_line(linewidth = 0.5) +
    xscale + coord_cartesian(ylim = ylim_rpm) +
    scale_y_continuous(labels = function(x) ifelse(x == 0, "0", paste0(x / 1000, "k"))) +
    scale_colour_manual(values = cols_rpm, limits = motors,
                        labels = c(m2 = "Motor 2", m3 = "Motor 3"), name = NULL) +
    labs(title = "Actual RPM (Rotary Encoder)",
         x = "Time Relative to Attack Start (s)", y = "RPM") +
    base_theme + topright_legend

  stacked <- p1 / p2 / p3 +
    plot_layout(heights = c(1, 1.3, 1.3)) +
    plot_annotation(theme = theme(
      plot.title  = element_text(face = "bold"),
      plot.margin = margin(t = top_strip_pt, r = 5.5, b = 5.5, l = 5.5)))

  wrap_elements(full = stacked) +
    inset_element(phase_legend, left = 0.827, bottom = legend_centre,
                  right = 1.0, top = legend_centre,
                  align_to = "full", clip = FALSE, on_top = TRUE)
}

# ---- Render frames ----------------------------------------------------------
unlink(frame_dir, recursive = TRUE); dir.create(frame_dir)
reveal_ts <- seq(t_min, t_max, length.out = n_frames)
for (i in seq_along(reveal_ts)) {
  suppressWarnings(
    ggsave(sprintf("%s/f%04d.png", frame_dir, i), build_figure(reveal_ts[i]),
           width = frame_w, height = frame_h, dpi = frame_dpi, type = "cairo"))
  if (i %% 20 == 0) message("frame ", i, "/", n_frames)
}

# ---- Encode with ffmpeg (yuv420p for broad player compatibility) ------------
# Frame size (frame_w*dpi x frame_h*dpi) is even, so no rescale filter is needed.
rc <- system2("ffmpeg", c("-y", "-loglevel", "error",
                          "-framerate", as.character(fps),
                          "-i", file.path(frame_dir, "f%04d.png"),
                          "-c:v", "libx264", "-pix_fmt", "yuv420p", out_mp4))
if (rc == 0) message(sprintf("wrote %s (%d frames @ %d fps = %.1fs)",
                             out_mp4, n_frames, fps, n_frames / fps)) else
  stop("ffmpeg failed (rc=", rc, ")")
