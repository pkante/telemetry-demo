use diagnostics_alerts::DiagnosticsAlerts;

fn main() -> std::io::Result<()> {
    telemetry_core::runtime::replay_main::<DiagnosticsAlerts>()
}
