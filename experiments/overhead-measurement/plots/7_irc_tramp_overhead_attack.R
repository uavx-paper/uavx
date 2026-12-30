#!/usr/bin/env Rscript

suppressPackageStartupMessages({
  library(ggplot2)
  library(patchwork)
  library(scales)
})

DATA_FILE <- "../data/7-irc-tramp-attack-power-scale-50/IRC_ATTACK_1.csv"

CFG <- list(
  input_file = DATA_FILE,

  # Physical segments -> colour + legend label (kept per-wire across both panels).
  seg = list(
    ch2 = list(label = "FC ⇄ Interceptor",  colour = "#0072B2"),  # FC side, 3.3 V
    ch1 = list(label = "Interceptor ⇄ VTX", colour = "#D55E00")   # VTX side, 5 V
  ),

  # The two half-duplex directions.
  # Each: which segment leads/follows, the search window (s) holding that direction's first byte, and the panel title.
  dirs = list(
    list(tag = "A", title = "A   Forward: FC → VTX (command)",
         lead = "ch2", follow = "ch1", search = c(-1e-3, 20e-3)),
    list(tag = "B", title = "B   Reverse: VTX → FC (reply)",
         lead = "ch1", follow = "ch2", search = c(35e-3, 60e-3))
  ),

  threshold_v = 1.0,          # CMOS logic-low threshold V_IL (V): The receiver's switch point
  min_run   = 3,              # Samples the trace must stay below threshold
  zoom_rel  = c(-2e-3, 22e-3),      # Panel x-window (s) relative to the leading edge
  annotate_y_frac = 0.86,     # Vertical position of the delta-t arrow (fraction of range)

  out_basename = "7_irc_tramp_overhead_attack",
  width_mm  = 170, height_mm = 150, base_size = 13, dpi = 600,
  save_pdf = TRUE, save_png = TRUE
)

read_scope_csv <- function(path) {
  if (!file.exists(path)) stop("Input file not found:\n  ", path)
  hdr <- readLines(path, n = 2L, warn = FALSE)
  n_skip <- if (length(hdr) >= 2 && grepl("^second", hdr[2])) 2L else 1L
  df <- utils::read.csv(path, skip = n_skip, header = FALSE,
                        col.names = c("t", "ch1", "ch2"),
                        colClasses = "character", stringsAsFactors = FALSE)
  df[] <- lapply(df, function(x) suppressWarnings(as.numeric(trimws(x))))
  df <- df[stats::complete.cases(df), , drop = FALSE]
  if (!nrow(df)) stop("No usable samples in ", path)
  df[order(df$t), , drop = FALSE]
}

#' Idle (high) level of a channel, from the quiet record head/tail.
idle_level <- function(v) stats::median(c(utils::head(v, 50), utils::tail(v, 50)))

#' Time of the first falling crossing of the logic-low threshold (V_IL) within [t0, t1]: The moment a receiver registers the byte's start bit.
#' At the 25 us sampling of these captures the edge falls within one sample, so the threshold crossing and the edge onset differ by less than 25 us, negligible against the ~1 ms delay.
#' One threshold serves both wires: 1 V lies well between the low level (~0 V) and the high levels of the 3.3 V FC side and the 5 V VTX side.
cross_fall <- function(t, v, thr_v, t0, t1, min_run = 3L) {
  i <- which(t >= t0 & t <= t1); t <- t[i]; v <- v[i]
  below <- v < thr_v; r <- rle(below)
  idx <- which(r$values & r$lengths >= min_run)
  if (!length(idx)) return(NA_real_)
  s <- if (idx[1] == 1L) 1L else sum(r$lengths[seq_len(idx[1] - 1L)]) + 1L
  if (s == 1L) return(t[1])
  t[s - 1L] + (thr_v - v[s - 1L]) * (t[s] - t[s - 1L]) / (v[s] - v[s - 1L])
}

#' Linearly interpolated trace value at an arbitrary time (marker sits on the line).
interp_at <- function(t, v, t0) as.numeric(stats::approx(t, v, xout = t0, rule = 2)$y)

#' Measure one direction: Crossing times on the leading and following segments.
measure_dir <- function(d, dir, cfg) {
  lead_v <- d[[dir$lead]]; follow_v <- d[[dir$follow]]
  # Measure at the CMOS logic-low threshold V_IL (`threshold_v`): The instant each side's receiver registers the relayed start bit.
  t_lead   <- cross_fall(d$t, lead_v,   cfg$threshold_v, dir$search[1], dir$search[2], cfg$min_run)
  t_follow <- cross_fall(d$t, follow_v, cfg$threshold_v, dir$search[1], dir$search[2], cfg$min_run)
  if (is.na(t_lead) || is.na(t_follow)) stop("Could not find both start bits for ", dir$tag)
  list(tag = dir$tag, lead = dir$lead, follow = dir$follow,
       t_lead = t_lead, t_follow = t_follow, delay = t_follow - t_lead,
       y_lead = interp_at(d$t, lead_v, t_lead),
       y_follow = interp_at(d$t, follow_v, t_follow))
}

build_panel <- function(d, m, dir, cfg) {
  t0 <- m$t_lead                                  # Shift so the leading edge = 0
  win <- t0 + cfg$zoom_rel
  sel <- d$t >= win[1] & d$t <= win[2]
  lng <- rbind(
    data.frame(t_ms = 1e3 * (d$t[sel] - t0), v = d$ch1[sel], seg = "ch1"),
    data.frame(t_ms = 1e3 * (d$t[sel] - t0), v = d$ch2[sel], seg = "ch2"))
  seg_lab <- vapply(cfg$seg, `[[`, "", "label")
  seg_col <- vapply(cfg$seg, `[[`, "", "colour")
  lng$seg <- factor(seg_lab[lng$seg], levels = seg_lab[c("ch2", "ch1")])
  pal <- setNames(seg_col[c("ch2", "ch1")], seg_lab[c("ch2", "ch1")])

  x_lead <- 0; x_follow <- 1e3 * m$delay
  col_lead   <- cfg$seg[[m$lead]]$colour
  col_follow <- cfg$seg[[m$follow]]$colour
  v_rng <- range(lng$v, na.rm = TRUE)
  y_arrow <- v_rng[1] + cfg$annotate_y_frac * diff(v_rng)

  marks <- data.frame(
    t_ms = c(x_lead, x_follow), v = c(m$y_lead, m$y_follow),
    seg = factor(c(seg_lab[m$lead], seg_lab[m$follow]), levels = seg_lab[c("ch2", "ch1")]))

  ggplot(lng, aes(t_ms, v, colour = seg)) +
    annotate("rect", xmin = x_lead, xmax = x_follow, ymin = -Inf, ymax = Inf,
             fill = "grey60", alpha = 0.14) +
    annotate("segment", x = x_lead, xend = x_lead, y = -Inf, yend = Inf,
             linetype = "22", linewidth = 0.4, colour = col_lead) +
    annotate("segment", x = x_follow, xend = x_follow, y = -Inf, yend = Inf,
             linetype = "22", linewidth = 0.4, colour = col_follow) +
    geom_line(linewidth = 0.45) +
    geom_point(data = marks, size = 1.9, stroke = 0, show.legend = FALSE) +
    annotate("segment", x = x_lead, xend = x_follow, y = y_arrow, yend = y_arrow,
             linewidth = 0.4, colour = "grey20",
             arrow = arrow(ends = "both", type = "closed", length = unit(2, "mm"))) +
    annotate("label", x = mean(c(x_lead, x_follow)), y = y_arrow - 1.5,
             label = sprintf("Delta*italic(t)*' = %.2f ms'", 1e3 * m$delay),
             parse = TRUE, size = cfg$base_size / .pt * 1.35,
             label.size = 0, label.padding = unit(1, "mm"), fill = "white", colour = "grey10") +
    scale_colour_manual(values = pal, name = NULL, drop = FALSE) +
    scale_x_continuous(name = "Time relative to interceptor input edge (ms)",
                       breaks = pretty_breaks(7), expand = expansion(mult = c(0.01, 0.01))) +
    scale_y_continuous(name = "Voltage (V)", breaks = pretty_breaks(5),
                       expand = expansion(mult = c(0.05, 0.10))) +
    guides(colour = guide_legend(override.aes = list(linewidth = 1.1))) +
    labs(title = dir$title) +
    theme_bw(base_size = cfg$base_size) +
    theme(panel.grid.minor = element_blank(),
          panel.grid.major = element_line(linewidth = 0.2, colour = "grey92"),
          panel.border = element_rect(linewidth = 0.5, colour = "grey20"),
          plot.title = element_text(size = cfg$base_size, face = "bold"),
          axis.ticks = element_line(linewidth = 0.4, colour = "grey20"),
          axis.text = element_text(size = rel(1.05), colour = "grey15"),
          axis.title = element_text(size = rel(1.15)),
          legend.text = element_text(size = rel(1.2)),
          legend.key.width = unit(8, "mm"),
          plot.margin = margin(4, 8, 3, 4))
}

main <- function(cfg = CFG) {
  d <- read_scope_csv(cfg$input_file)
  meas <- lapply(cfg$dirs, function(dir) measure_dir(d, dir, cfg))

  cat("\n== Interceptor propagation delay (IRC Tramp attack: power-scale, half-duplex store-and-forward) ==\n")
  cat(sprintf("File: %s\n", basename(cfg$input_file)))
  for (i in seq_along(meas)) {
    m <- meas[[i]]
    cat(sprintf("  %s  %-14s lead(%s)=%.3f ms  follow(%s)=%.3f ms  ->  delay = %.3f ms\n",
                m$tag, cfg$dirs[[i]]$title, m$lead, 1e3 * m$t_lead,
                m$follow, 1e3 * m$t_follow, 1e3 * m$delay))
  }
  cat(sprintf("  firmware BYTE_US = %.0f us (one 8N1 byte @ 9600 baud)\n", 10 * 1e6 / 9600))

  panels <- Map(function(m, dir) build_panel(d, m, dir, cfg), meas, cfg$dirs)
  fig <- (panels[[1]] / panels[[2]]) +
    plot_layout(guides = "collect") &
    theme(legend.position = "bottom")

  if (cfg$save_pdf)
    ggsave(paste0(cfg$out_basename, ".pdf"), fig, width = cfg$width_mm,
           height = cfg$height_mm, units = "mm", device = cairo_pdf)
  if (cfg$save_png)
    ggsave(paste0(cfg$out_basename, ".png"), fig, width = cfg$width_mm,
           height = cfg$height_mm, units = "mm", dpi = cfg$dpi)

  summ <- do.call(rbind, lapply(meas, function(m) data.frame(
    direction = m$tag, lead = m$lead, follow = m$follow,
    t_lead_ms = 1e3 * m$t_lead, t_follow_ms = 1e3 * m$t_follow, delay_ms = 1e3 * m$delay)))
  utils::write.csv(summ, paste0(cfg$out_basename, "_measurement.csv"), row.names = FALSE)

  message("Wrote ", cfg$out_basename, ".{pdf,png} and _measurement.csv")
  invisible(list(fig = fig, meas = meas))
}

res <- main()
