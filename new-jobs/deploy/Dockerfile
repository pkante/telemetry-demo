# Builds one job image: docker build -f deploy/Dockerfile --build-arg JOB=charging-sessions new-jobs
FROM rust:1-slim-bookworm AS build
ARG JOB
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p "${JOB}" && cp "target/release/${JOB}" /job

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /job /usr/local/bin/job
ENTRYPOINT ["/usr/local/bin/job"]
