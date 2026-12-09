use ota_status::OtaStatus;

fn main() -> std::io::Result<()> {
    telemetry_core::runtime::replay_main::<OtaStatus>()
}
