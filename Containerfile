# Analysis environment for the UAVx experiments: Regenerates the paper's figures and tables from the recorded data.
# The image holds only the tools.
# The repository (code and data) is mounted at /uavx when the container runs.
#
#   podman build -t uavx-artifact .
#   podman run --rm --userns=keep-id -v "$PWD":/uavx:z uavx-artifact experiments/fetch-data.sh
#   podman run --rm --userns=keep-id -v "$PWD":/uavx:z uavx-artifact experiments/reproduce.sh
#
# --userns=keep-id runs the container as the host user, so the files it writes belong to you; :z lets SELinux hosts share the folder.
# Docker also works: docker build -f Containerfile -t uavx-artifact ., then docker run with --user "$(id -u):$(id -g)" instead of --userns=keep-id.
#
# Versions are pinned: R 4.6.1 (rocker), the R packages below, and the Python packages in experiments/golden-run/analysis/requirements.txt.

FROM docker.io/rocker/r-ver:4.6.1

# Python for the notebook; curl and ca-certificates for fetch-data.sh.
# Fonts: R's cairo devices draw "sans" as Helvetica, which fontconfig maps to Nimbus Sans (fonts-urw-base35); Noto Sans covers the glyphs Nimbus Sans lacks (e.g. arrows).
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      python3 python3-venv curl ca-certificates fontconfig fonts-urw-base35 fonts-noto-core \
 && rm -rf /var/lib/apt/lists/*

# Prefer Noto Sans over DejaVu Sans as the fallback for glyphs missing in Nimbus Sans, matching the machine the paper's figures were made on.
RUN printf '%s\n' \
      '<?xml version="1.0"?>' \
      '<!DOCTYPE fontconfig SYSTEM "fonts.dtd">' \
      '<fontconfig>' \
      '  <alias><family>sans-serif</family><prefer><family>Noto Sans</family></prefer></alias>' \
      '  <alias><family>Helvetica</family><prefer><family>Nimbus Sans</family><family>Noto Sans</family></prefer></alias>' \
      '</fontconfig>' > /etc/fonts/local.conf \
 && fc-cache -f

# R packages at fixed versions (dependencies from the rocker image's dated package snapshot).
RUN R -q -e 'install.packages("remotes")' \
 && R -q -e 'for (p in list(c("ggplot2", "4.0.3"), c("scales", "1.4.0"), c("patchwork", "1.3.2"))) remotes::install_version(p[1], p[2], upgrade = "never")' \
 && R -q -e 'stopifnot(packageVersion("ggplot2") == "4.0.3", packageVersion("scales") == "1.4.0", packageVersion("patchwork") == "1.3.2")'

# Python packages in a virtual environment.
COPY experiments/golden-run/analysis/requirements.txt /opt/requirements.txt
RUN python3 -m venv /opt/venv \
 && /opt/venv/bin/pip install --no-cache-dir -r /opt/requirements.txt
ENV PATH="/opt/venv/bin:$PATH"

# Containers usually run with the host user's id (--user), which has no home directory in the image.
ENV HOME=/tmp MPLCONFIGDIR=/tmp/matplotlib

WORKDIR /uavx
CMD ["experiments/reproduce.sh", "--help"]
