use cabin_climate::CabinClimate;

fn main() -> std::io::Result<()> {
    telemetry_core::runtime::replay_main::<CabinClimate>()
}
