/// Physics models for vessel fuel consumption and weather resistance.
///
/// All functions are pure: given the same inputs they always return the same
/// output. This makes them straightforward to unit-test and to verify with
/// property-based tests.

/// Multiplier based on the vessel's current displacement relative to its
/// maximum deadweight.
///
/// A vessel loaded near its design optimum burns close to `base_burn_rate`.
/// Heavier loads increase burn non-linearly.
pub fn load_factor(current_load: f64, max_deadweight: f64) -> f64 {
    if max_deadweight <= 0.0 {
        return 1.0;
    }
    let ratio = current_load / max_deadweight;
    // 1.0 at ~70% load (typical design point); rises as the vessel gets heavier.
    1.0 + (ratio - 0.7).max(0.0) * 0.6
}

/// Wind resistance component: WindSpeed * cos(AngleOfAttack).
///
/// `angle_of_attack` is the angle between the vessel heading and the wind
/// direction, in radians. Head-on wind (angle = 0) gives full resistance;
/// following wind (angle = PI) gives negative resistance (assist).
pub fn wind_resistance(wind_speed: f64, angle_of_attack: f64) -> f64 {
    wind_speed * angle_of_attack.cos()
}

/// Wave resistance component: WaveHeight^1.5 * SeaStateCoefficient.
///
/// Wave height in metres. `sea_state_coefficient` captures the sea state
/// (e.g. 0.02 for calm, up to ~0.1 for rough seas).
pub fn wave_resistance(wave_height: f64, sea_state_coefficient: f64) -> f64 {
    wave_height.powf(1.5) * sea_state_coefficient
}

/// Combined weather penalty factor applied to the base fuel burn.
///
/// Returns 1.0 in calm conditions and grows with wind and wave resistance.
pub fn weather_penalty(wind_resistance: f64, wave_resistance: f64) -> f64 {
    1.0 + wind_resistance * 0.008 + wave_resistance * 0.04
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_factor_is_one_at_low_load() {
        assert!((load_factor(0.0, 100000.0) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn load_factor_increases_with_load() {
        let light = load_factor(30000.0, 100000.0);
        let heavy = load_factor(90000.0, 100000.0);
        assert!(heavy > light);
    }

    #[test]
    fn wind_resistance_is_zero_when_no_wind() {
        assert!((wind_resistance(0.0, 0.0)).abs() < f64::EPSILON);
    }

    #[test]
    fn headwind_gives_positive_resistance() {
        assert!(wind_resistance(10.0, 0.0) > 0.0);
    }

    #[test]
    fn wave_resistance_is_zero_when_calm() {
        assert!((wave_resistance(0.0, 0.05)).abs() < f64::EPSILON);
    }

    #[test]
    fn weather_penalty_is_at_least_one() {
        assert!(weather_penalty(0.0, 0.0) >= 1.0);
    }

    #[test]
    fn weather_penalty_grows_with_wind() {
        assert!(weather_penalty(20.0, 0.0) > weather_penalty(10.0, 0.0));
    }
}
