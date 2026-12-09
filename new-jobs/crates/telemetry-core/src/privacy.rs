use serde::Serialize;

/// Grid size for coarse locations: 0.01 degrees (~1 km).
pub const GRID_SCALE: f64 = 100.0;

/// Location is personal data when tied to a VIN. Outputs may only carry coordinates
/// floored to the 0.01 degree grid. Matches `Privacy.coarse` in the legacy jobs.
pub fn coarse(degrees: f64) -> f64 {
    (degrees * GRID_SCALE).floor() / GRID_SCALE
}

/// A location that is safe to emit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CoarseLocation {
    pub lat: f64,
    pub lon: f64,
}

impl CoarseLocation {
    pub fn new(lat: f64, lon: f64) -> Self {
        Self {
            lat: coarse(lat),
            lon: coarse(lon),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_to_grid() {
        assert_eq!(coarse(37.123456), 37.12);
        assert_eq!(coarse(-122.123456), -122.13);
        assert_eq!(coarse(37.0), 37.0);
    }
}
