# Build from the repository root after: cargo switchshell-dist
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
        bash bubblewrap ca-certificates libgcc-s1 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --create-home --shell /bin/bash switchshell \
    && install -d -m 0700 -o switchshell -g switchshell /var/lib/switchshell
WORKDIR /opt/switchshell
COPY --chmod=0755 target/switchshell-dist/switchshell ./switchshell
COPY target/switchshell-dist/bootstrap.json ./bootstrap.json
ENV TERM=xterm-256color LANG=C.UTF-8 XDG_DATA_HOME=/var/lib/switchshell
USER switchshell
WORKDIR /home/switchshell
ENTRYPOINT ["/opt/switchshell/switchshell"]
CMD ["--state", "/var/lib/switchshell/state", "--name", "linux-demo", "--shell", "/bin/bash", "--dashboard-port", "0"]
