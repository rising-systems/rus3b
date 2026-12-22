FROM docker.io/library/rust:1.90-bookworm AS tools
RUN apt-get update && apt-get install -y --no-install-recommends squashfs-tools xvfb xauth libgl1-mesa-dri libgl1 libxkbcommon-x11-0 libxcursor1 libxi6 libxrandr2 && rm -rf /var/lib/apt/lists/*
RUN rustup component add rustfmt
WORKDIR /app

FROM tools AS build
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --locked --release
COPY packaging/rus3b.png ./packaging/
COPY src ./src
RUN touch src/main.rs && cargo test --locked --release && cargo build --locked --release
COPY packaging ./packaging
COPY LICENSE ./
RUN sh packaging/appimage.sh

FROM scratch AS artifact
COPY --from=build /app/dist/ /
