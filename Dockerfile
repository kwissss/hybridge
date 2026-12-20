FROM rust:1.100.1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
WORKDIR /src
RUN mkdir -p /dirs/config
# The dependencies and the emoji images build in their own layer, which stays
# cached until Cargo.lock, build.rs, or an emoji source changes.
COPY rust-toolchain.toml Cargo.toml Cargo.lock build.rs ./
COPY assets assets
RUN mkdir src && echo 'fn main() {}' > src/main.rs && cargo build --release --locked
COPY src src
RUN touch src/main.rs && cargo build --release --locked

FROM gcr.io/distroless/static-debian13:nonroot@sha256:8ce6dd87e9823c5b48dcfb2c8604714ccb351ce59607327bcc4957448da279b5
COPY --from=build /src/target/release/hybridge /hybridge
# A new Docker volume takes over this owner, so the default UID can write to it.
COPY --from=build --chown=65532:65532 /dirs /
USER 65532:65532
EXPOSE 8080 9090
ENTRYPOINT ["/hybridge"]
