FROM docker.io/library/rust:1.100.0-slim-trixie@sha256:24516ae4487ab804e3db145c93f7240e58e225587ab9b7c62ea31a218727bf67

RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    gcc-mingw-w64-x86-64-posix wine64 wine \
    gcc-aarch64-linux-gnu libc6-dev-arm64-cross qemu-user \
    && apt-get clean
RUN rustup target add x86_64-pc-windows-gnu aarch64-unknown-linux-gnu

# Wine requires a private home owned by the user running the tests.
ARG USER_ID
ARG GROUP_ID
RUN install -d -m 700 -o "${USER_ID}" -g "${GROUP_ID}" /home/stuff /home/stuff/runtime
USER ${USER_ID}:${GROUP_ID}
ENV HOME=/home/stuff XDG_RUNTIME_DIR=/home/stuff/runtime \
    CARGO_HOME=/out/cargo CARGO_TARGET_DIR=/out \
    LANG=C.UTF-8 LC_ALL=C.UTF-8 \
    WINEARCH=win64 WINEPREFIX=/home/stuff/.wine WINEDEBUG=-all \
    QEMU_LD_PREFIX=/usr/aarch64-linux-gnu \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER=qemu-aarch64

# Initialize the 64-bit prefix once, before running any CLI with piped stdio.
RUN wine cmd /c ver && wineserver -w
WORKDIR /src
