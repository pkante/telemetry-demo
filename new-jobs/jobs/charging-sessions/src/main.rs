use charging_sessions::ChargingSessions;

fn main() -> std::io::Result<()> {
    telemetry_core::runtime::replay_main::<ChargingSessions>()
}
