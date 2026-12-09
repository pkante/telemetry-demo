use battery_health::BatteryHealth;

fn main() -> std::io::Result<()> {
    telemetry_core::runtime::replay_main::<BatteryHealth>()
}
