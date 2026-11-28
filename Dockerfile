FROM rust:1.100.0-alpine@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33 AS build
WORKDIR /src
RUN mkdir -p /dirs/config /dirs/data
# The dependencies build in their own layer, which stays cached until Cargo.lock changes.
COPY rust-toolchain.toml Cargo.toml Cargo.lock ./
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
