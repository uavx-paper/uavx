#!/usr/bin/env Rscript

suppressPackageStartupMessages({
  library(ggplot2)
  library(scales)
})

# Relative to the working directory, which must be the directory holding this script.
DATA_FILE <- "../data/6-crsf-scale-throttle-50/CRSF_SCALE_THRO_1.csv"

CFG <- list(
  input_file = DATA_FILE,

  # Channel semantics
  # CRSF RC path: ELRS RX TX line -> Pico (GP5) -> Pico (GP0) -> FC RX.
  # Ch1/RX1 is the receiver-side line (interceptor input), Ch2/TX1 the FC-side line (interceptor output).
  # The 2-column CSV is read positionally as ch1, ch2.
  ch_source  = "ch1",            # Upstream signal (interceptor input, RX1)
  ch_output  = "ch2",            # Downstream signal (interceptor output, TX1)
  lab_source = "ELRS RX → Interceptor",
  lab_output = "Interceptor → FC",

  # Edge polarity
  # CRSF UART idles high; the measured transition is the falling start bit.
  edge       = "falling",        # "rising" or "falling"

  # Edge-time measurement
  # Report the delay at the CMOS logic-switching threshold (method = "threshold"):
  # A receiver registers the transition when the line crosses its input threshold, ~V_IL (1 V) for these falling edges (~V_IH, 2 V, for a rising edge); `threshold_v` sets that level.
  # The onset extrapolation and the 50 % crossing are kept as console cross-checks.
  # The fit window (`fit_lo`..`fit_hi`) below configures the onset cross-check only.
  method          = "threshold", # "threshold" (V_IH/V_IL crossing), "onset", or "crossing"
  threshold_v     = 1.0,         # CMOS switching threshold (V): V_IL ~1 V for these falling edges
  crossing_level  = 0.50,        # Fraction of swing for method = "crossing" (unused)
  fit_lo          = 0.10,
  fit_hi          = 0.60,
  min_run         = 4,           # Samples the trace must stay past a threshold
  median_filter_k = 5,           # Samples, odd; 1 disables filtering

  # Cross-check delays reported on the console (fixed fractions of the swing).
  # 0.5 is the standard datasheet definition of propagation delay (50 % input -> 50 % output).
  check_rel_levels = c(0.20, 0.50, 0.80),

  # Plot window / time unit
  # Attack mode is store-and-forward, so the overhead is ~one 420 kb/s frame (~0.6 ms); measured in microseconds, not ns.
  t_scale         = 1e6,         # Seconds -> display unit (1e6 = us, 1e3 = ms)
  t_unit          = "µs",   # Display-unit label (microseconds)
  # Time window in display units on the shifted axis (0 = input crossing).
  # The input frame sits near 0, the re-transmitted frame ~0.68 ms later.
  t_window        = c(-150, 1300),
  annotate_y_frac = 0.52,        # Vertical position of the delta-t arrow
  x_breaks        = 8,
  y_breaks        = 5,
  legend_pos      = c(0.98, 0.96),
  legend_just     = c(1, 1),

  # Output
  out_basename = "6_crsf_overhead_attack",
  width_mm     = 160,            # 4:3
  height_mm    = 120,
  base_size    = 13,
  dpi          = 600,
  save_pdf     = TRUE,
  save_png     = TRUE
)

# Okabe-Ito, colour-blind safe
PAL <- c(source = "#0072B2", output = "#D55E00")

#' Read a 2-channel InfiniiVision CSV export.
#' Returns a data.frame with columns t (s), ch1 (V), ch2 (V) read positionally (here ch1 = RX1, ch2 = TX1).
#' Empty trailing/partial samples are dropped.
read_scope_csv <- function(path) {
  if (!file.exists(path)) {
    stop("Input file not found:\n  ", path, "\nWorking directory: ", getwd())
  }
  hdr <- readLines(path, n = 2L, warn = FALSE)
  # Row 1: "x-axis,RX1,TX1"; row 2: "second,Volt,Volt" -> both are metadata.
  n_skip <- if (length(hdr) >= 2 && grepl("^second", hdr[2])) 2L else 1L

  df <- utils::read.csv(
    path, skip = n_skip, header = FALSE,
    col.names = c("t", "ch1", "ch2"),
    colClasses = "character", stringsAsFactors = FALSE
  )
  # Engineering notation ("+3.3640E+00") plus an empty leading/trailing sample.
  df[] <- lapply(df, function(x) suppressWarnings(as.numeric(trimws(x))))
  df <- df[stats::complete.cases(df), , drop = FALSE]
  if (!nrow(df)) stop("No usable samples in ", path)
  df <- df[order(df$t), , drop = FALSE]
  df$file <- basename(path)
  df
}

#' Robust low/high levels of a single-transition trace.
#' Uses the quiet head/tail of the record rather than min/max, so ringing and overshoot do not inflate the swing.
#' Under the falling-edge negation the head is the (negated) idle high, i.e., the low level here, so the head=low / tail=high assumption holds for both polarities.
estimate_levels <- function(v, frac = 0.10) {
  # Robust rails via quantiles (not head/tail medians): This works both for a single-edge capture and for a store-and-forward frame burst, where the record head and tail are both idle (not the two levels) so head/tail would collapse the swing. frac trims ringing/overshoot at each rail.
  c(low  = as.numeric(stats::quantile(v, frac,     names = FALSE)),
    high = as.numeric(stats::quantile(v, 1 - frac, names = FALSE)))
}

#' Median filter preserving vector length.
smooth_trace <- function(v, k = 5L) {
  if (k <= 1L || length(v) < k) return(v)
  as.numeric(stats::runmed(v, k = k, endrule = "median"))
}

#' First sustained upward threshold crossing, linearly interpolated between the bracketing samples.
#' `min_run` rejects single-sample noise excursions.
crossing_time <- function(t, v, thr, min_run = 1L) {
  past <- v >= thr
  r <- rle(past)
  idx <- which(r$values & r$lengths >= min_run)
  if (!length(idx)) return(NA_real_)
  start <- if (idx[1] == 1L) 1L else sum(r$lengths[seq_len(idx[1] - 1L)]) + 1L
  if (start == 1L) return(t[1])
  i  <- start
  dv <- v[i] - v[i - 1L]
  if (dv == 0) return(t[i])
  t[i - 1L] + (thr - v[i - 1L]) * (t[i] - t[i - 1L]) / dv
}

#' Absolute voltage at a given fraction of the swing.
level_at <- function(lv, rel) unname(lv["low"] + rel * (lv["high"] - lv["low"]))

#' Linearly interpolated trace value at an arbitrary time, so a marker placed at an onset time sits exactly on the (raw) plotted line rather than on the idle level.
#' rule = 2 clamps to the endpoints for times outside the record.
interp_at <- function(t, v, t0) as.numeric(stats::approx(t, v, xout = t0, rule = 2)$y)

#' Edge onset: Least-squares line through the `fit_lo`..`fit_hi` part of the edge, intersected with the low level.
#' Independent of the noise floor.
onset_extrapolate <- function(t, v, lv, cfg) {
  t_lo <- crossing_time(t, v, level_at(lv, cfg$fit_lo), cfg$min_run)
  t_hi <- crossing_time(t, v, level_at(lv, cfg$fit_hi), cfg$min_run)
  if (is.na(t_lo) || is.na(t_hi)) return(list(t = NA_real_, y = unname(lv["low"])))
  keep <- t >= min(t_lo, t_hi) & t <= max(t_lo, t_hi)
  if (sum(keep) < 3L) return(list(t = NA_real_, y = unname(lv["low"])))
  cf <- stats::coef(stats::lm(v[keep] ~ t[keep]))
  list(t = unname((unname(lv["low"]) - cf[1]) / cf[2]), y = unname(lv["low"]))
}

#' Measure the interceptor delay for one capture.
#'
#' Idle-high CRSF => the start bit is a falling edge.
#' We negate both traces so the rising-edge onset/level helpers above apply verbatim (time is invariant under negation); voltages are flipped back afterwards for display/reporting.
measure_delay <- function(df, cfg = CFG) {
  sgn <- if (identical(cfg$edge, "falling")) -1 else 1

  vs <- smooth_trace(sgn * df[[cfg$ch_source]], cfg$median_filter_k)
  vo <- smooth_trace(sgn * df[[cfg$ch_output]], cfg$median_filter_k)

  ls <- estimate_levels(vs)
  lo <- estimate_levels(vo)

  method <- if (is.null(cfg$method)) "threshold" else cfg$method
  if (identical(method, "threshold")) {
    # Logic-switching threshold, in absolute volts: V_IH for a rising edge, V_IL for a falling one.
    # The falling case negates the traces, so the threshold in the working space is sgn * `threshold_v` (crossing_time always scans upward).
    thr_w <- sgn * cfg$threshold_v
    os <- list(t = crossing_time(df$t, vs, thr_w, cfg$min_run), y = cfg$threshold_v)
    oo <- list(t = crossing_time(df$t, vo, thr_w, cfg$min_run), y = cfg$threshold_v)
  } else if (identical(method, "crossing")) {
    lvl <- cfg$crossing_level
    os  <- list(t = crossing_time(df$t, vs, level_at(ls, lvl), cfg$min_run),
                y = level_at(ls, lvl))
    oo  <- list(t = crossing_time(df$t, vo, level_at(lo, lvl), cfg$min_run),
                y = level_at(lo, lvl))
  } else {
    os <- onset_extrapolate(df$t, vs, ls, cfg)
    oo <- onset_extrapolate(df$t, vo, lo, cfg)
  }
  if (is.na(os$t) || is.na(oo$t)) stop("Could not locate both edge crossings.")

  # Cross-checks: The same delay under other level definitions.
  # (Computed in the negated space; the reported delay = out - in is unaffected.)
  check <- do.call(rbind, lapply(cfg$check_rel_levels, function(rl) {
    data.frame(
      definition = sprintf("%.0f %% of swing crossing", 100 * rl),
      delay_us   = cfg$t_scale * (crossing_time(df$t, vo, level_at(lo, rl), cfg$min_run) -
                            crossing_time(df$t, vs, level_at(ls, rl), cfg$min_run))
    )
  }))
  osx <- onset_extrapolate(df$t, vs, ls, cfg)
  oox <- onset_extrapolate(df$t, vo, lo, cfg)
  check <- rbind(
    data.frame(definition = sprintf("onset, extrap. %.0f-%.0f %%",
                                    100 * cfg$fit_lo, 100 * cfg$fit_hi),
               delay_us = cfg$t_scale * (oox$t - osx$t)),
    check)

  # Flip voltages back to the real orientation for display/reporting.
  real_lv <- function(lv) if (sgn < 0) c(low = -lv[["high"]], high = -lv[["low"]]) else lv
  rls <- real_lv(ls); rlo <- real_lv(lo)

  list(
    summary = data.frame(
      file       = df$file[1],
      v_low_src  = unname(rls["low"]),  v_high_src = unname(rls["high"]),
      v_low_out  = unname(rlo["low"]),  v_high_out = unname(rlo["high"]),
      # Marker at the logic threshold for method "threshold" (the dot sits exactly ON the threshold level).
      y_mark_src = if (identical(method, "threshold")) os$y else interp_at(df$t, df[[cfg$ch_source]], os$t),
      y_mark_out = if (identical(method, "threshold")) oo$y else interp_at(df$t, df[[cfg$ch_output]], oo$t),
      t_src_us   = cfg$t_scale * os$t,          t_out_us   = cfg$t_scale * oo$t,
      delay_us   = cfg$t_scale * (oo$t - os$t),
      stringsAsFactors = FALSE
    ),
    check = check,
    t0    = os$t                      # Shift applied to the plotted time axis
  )
}

#' Long-format frame for ggplot; time shifted so t = 0 is the input edge's threshold crossing.
to_long <- function(df, t0, cfg = CFG) {
  rbind(
    data.frame(t_us = cfg$t_scale * (df$t - t0), v = df[[cfg$ch_source]],
               channel = "source", stringsAsFactors = FALSE),
    data.frame(t_us = cfg$t_scale * (df$t - t0), v = df[[cfg$ch_output]],
               channel = "output", stringsAsFactors = FALSE)
  )
}

#' ggplot2 >= 3.5.0 moved inside-panel legends to legend.position.inside.
legend_theme <- function(cfg) {
  if (utils::packageVersion("ggplot2") >= "3.5.0") {
    theme(legend.position = "inside",
          legend.position.inside = cfg$legend_pos,
          legend.justification.inside = cfg$legend_just)
  } else {
    theme(legend.position = cfg$legend_pos,
          legend.justification = cfg$legend_just)
  }
}

plot_overhead <- function(df, meas, cfg = CFG) {
  s   <- meas$summary
  lng <- to_long(df, meas$t0, cfg)

  if (!is.null(cfg$t_window)) {
    lng <- lng[lng$t_us >= cfg$t_window[1] & lng$t_us <= cfg$t_window[2], ]
  }

  labs2 <- c(cfg$lab_source, cfg$lab_output)
  lng$channel <- factor(lng$channel, levels = c("source", "output"),
                        labels = labs2)
  pal <- setNames(unname(PAL), labs2)

  x_src <- 0                      # Input-edge crossing: The time axis is shifted so it sits at t = 0.
  x_out <- s$delay_us

  v_rng   <- range(lng$v, na.rm = TRUE)
  y_arrow <- v_rng[1] + cfg$annotate_y_frac * diff(v_rng)

  ggplot(lng, aes(t_us, v, colour = channel)) +
    annotate("rect", xmin = x_src, xmax = x_out, ymin = -Inf, ymax = Inf,
             fill = "grey60", alpha = 0.14) +
    annotate("segment", x = x_src, xend = x_src, y = -Inf, yend = Inf,
             linetype = "22", linewidth = 0.4, colour = pal[[1]]) +
    annotate("segment", x = x_out, xend = x_out, y = -Inf, yend = Inf,
             linetype = "22", linewidth = 0.4, colour = pal[[2]]) +
    geom_line(linewidth = 0.45) +
    geom_point(
      data = data.frame(
        t_us    = c(x_src, x_out),
        v       = c(s$y_mark_src, s$y_mark_out),
        channel = factor(labs2, levels = labs2)
      ),
      size = 1.7, stroke = 0, show.legend = FALSE
    ) +
    annotate("segment", x = x_src, xend = x_out, y = y_arrow, yend = y_arrow,
             linewidth = 0.4, colour = "grey20",
             arrow = arrow(ends = "both", type = "closed",
                           length = unit(2, "mm"))) +
    annotate("label", x = mean(c(x_src, x_out)), y = y_arrow, hjust = 0.5,
             label = sprintf("Delta*italic(t)*' = %.4g %s'", s$delay_us, cfg$t_unit),
             parse = TRUE,
             size = cfg$base_size / .pt * 1.55,
             label.size = 0, label.padding = unit(1, "mm"),
             fill = "white", colour = "grey10") +
    scale_colour_manual(values = pal, name = NULL) +
    scale_x_continuous(name = sprintf("Time relative to interceptor input edge (%s)", cfg$t_unit),
                       breaks = pretty_breaks(cfg$x_breaks),
                       expand = expansion(mult = c(0.01, 0.01))) +
    scale_y_continuous(name = "Voltage (V)", breaks = pretty_breaks(cfg$y_breaks),
                       expand = expansion(mult = c(0.05, 0.06))) +
    guides(colour = guide_legend(override.aes = list(linewidth = 1.1))) +
    theme_bw(base_size = cfg$base_size) +
    legend_theme(cfg) +
    theme(
      panel.grid.minor  = element_blank(),
      panel.grid.major  = element_line(linewidth = 0.2, colour = "grey92"),
      panel.border      = element_rect(linewidth = 0.5, colour = "grey20"),
      axis.ticks        = element_line(linewidth = 0.4, colour = "grey20"),
      axis.text         = element_text(size = rel(1.15), colour = "grey15"),
      axis.title        = element_text(size = rel(1.55)),
      legend.text       = element_text(size = rel(1.55)),
      legend.key.width  = unit(8, "mm"),
      legend.key.height = unit(4.5, "mm"),
      legend.margin     = margin(2, 3, 2, 3),
      legend.background = element_rect(fill = alpha("white", 0.85),
                                       colour = "grey80", linewidth = 0.3),
      plot.margin       = margin(5, 7, 7, 4)
    )
}

main <- function(file = CFG$input_file, cfg = CFG) {
  trace <- read_scope_csv(file)
  meas  <- measure_delay(trace, cfg)
  s     <- meas$summary

  cat("\n== Interceptor propagation delay (CRSF attack, scale throttle) ==\n")
  cat(sprintf("File            : %s\n", s$file))
  cat(sprintf("Edge            : %s (CRSF idle-high 420 kb/s UART start bit)\n", cfg$edge))
  cat(sprintf("Levels (src/out): %.3f / %.3f V low, %.3f / %.3f V high\n",
              s$v_low_src, s$v_low_out, s$v_high_src, s$v_high_out))
  cat(sprintf("Onsets          : %.4g %s (src), %.4g %s (out)  [raw scope time]\n",
              s$t_src_us, cfg$t_unit, s$t_out_us, cfg$t_unit))
  cat(sprintf("Delay           : %.4g %s  <- plotted\n", s$delay_us, cfg$t_unit))
  cat("\nSame capture under other definitions:\n")
  print(format(meas$check, digits = 4), row.names = FALSE)
  cat("\n")

  p <- plot_overhead(trace, meas, cfg)

  if (cfg$save_pdf) {
    ggsave(paste0(cfg$out_basename, ".pdf"), p, width = cfg$width_mm,
           height = cfg$height_mm, units = "mm", device = cairo_pdf)
  }
  if (cfg$save_png) {
    ggsave(paste0(cfg$out_basename, ".png"), p, width = cfg$width_mm,
           height = cfg$height_mm, units = "mm", dpi = cfg$dpi)
  }
  utils::write.csv(s, paste0(cfg$out_basename, "_measurement.csv"),
                   row.names = FALSE)

  message("Wrote ", cfg$out_basename, ".{pdf,png} and _measurement.csv")
  invisible(list(plot = p, summary = s, check = meas$check))
}

res <- main()
