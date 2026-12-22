FROM rust:1.100.1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS rust

# A release changes only the version of hybridge in these files. With a fixed
# version, their content and the dependency layer below stay the same.
FROM rust AS manifests
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
RUN sed -i '/^name = "hybridge"$/{n;s/^version = .*/version = "0.0.0"/}' Cargo.toml Cargo.lock

FROM rust AS build
WORKDIR /src
RUN mkdir -p /dirs/config
# The dependencies build in their own layer, which stays cached until a dependency
# or the toolchain changes. Cargo ties the output of build.rs to the version of
# hybridge, so emoji images from this layer would be of no use to the real build.
COPY rust-toolchain.toml ./
COPY --from=manifests /src/Cargo.toml /src/Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && cp src/main.rs build.rs && cargo build --release --locked
COPY Cargo.toml Cargo.lock build.rs ./
COPY assets assets
COPY src src
RUN touch build.rs src/main.rs && cargo build --release --locked

FROM gcr.io/distroless/static-debian13:nonroot@sha256:8ce6dd87e9823c5b48dcfb2c8604714ccb351ce59607327bcc4957448da279b5
COPY --from=build /src/target/release/hybridge /hybridge
# A new Docker volume takes over this owner, so the default UID can write to it.
COPY --from=build --chown=65532:65532 /dirs /
USER 65532:65532
EXPOSE 8080 9090
ENTRYPOINT ["/hybridge"]
