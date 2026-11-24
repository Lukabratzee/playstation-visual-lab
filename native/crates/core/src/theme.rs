//! PlayStation XMB colour palettes measured from Session 2 emulator captures
//! (RPCS3 0.0.43-20574 `acc1` and PPSSPP `bf11170ed407` software renderer).
//!
//! No firmware assets are copied; these are RGB triplets sampled from the
//! reference contact sheets (`psvl-captures/contact-sheets/`).

use std::time::{SystemTime, UNIX_EPOCH};

/// Theme colour selection shared across PS3 and PSP scenes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeColor {
    /// Console default: follows month (PS3 & PSP) and time-of-day brightness (PS3).
    #[default]
    Original,
    Silver,
    Gold,
    LightGreen,
    Pink,
    Green,
    Violet,
    Teal,
    Blue,
    Purple,
    Amber,
    Brown,
    Red,
}

impl ThemeColor {
    pub const ALL: [ThemeColor; 13] = [
        ThemeColor::Original,
        ThemeColor::Silver,
        ThemeColor::Gold,
        ThemeColor::LightGreen,
        ThemeColor::Pink,
        ThemeColor::Green,
        ThemeColor::Violet,
        ThemeColor::Teal,
        ThemeColor::Blue,
        ThemeColor::Purple,
        ThemeColor::Amber,
        ThemeColor::Brown,
        ThemeColor::Red,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeColor::Original => "Original (Date & Time)",
            ThemeColor::Silver => "Silver",
            ThemeColor::Gold => "Gold",
            ThemeColor::LightGreen => "Light Green",
            ThemeColor::Pink => "Pink",
            ThemeColor::Green => "Green",
            ThemeColor::Violet => "Violet",
            ThemeColor::Teal => "Teal",
            ThemeColor::Blue => "Blue",
            ThemeColor::Purple => "Purple",
            ThemeColor::Amber => "Amber",
            ThemeColor::Brown => "Brown",
            ThemeColor::Red => "Red",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&c| c == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&c| c == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    fn fixed_index(self) -> Option<usize> {
        match self {
            ThemeColor::Original => None,
            ThemeColor::Silver => Some(0),
            ThemeColor::Gold => Some(1),
            ThemeColor::LightGreen => Some(2),
            ThemeColor::Pink => Some(3),
            ThemeColor::Green => Some(4),
            ThemeColor::Violet => Some(5),
            ThemeColor::Teal => Some(6),
            ThemeColor::Blue => Some(7),
            ThemeColor::Purple => Some(8),
            ThemeColor::Amber => Some(9),
            ThemeColor::Brown => Some(10),
            ThemeColor::Red => Some(11),
        }
    }
}

/// Resolved sRGB background gradient and ribbon tint for a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedPalette {
    pub top: [f32; 3],
    pub bottom: [f32; 3],
    pub accent: [f32; 3],
}

/// Measured from `ps3-xmb-idle_rpcs3-0.0.43-20574_acc1_theme-colours-01-12.png`.
const PS3_FIXED_12: [([f32; 3], [f32; 3]); 12] = [
    ([0.586, 0.586, 0.586], [0.631, 0.631, 0.631]), // 1 Silver
    ([0.620, 0.599, 0.192], [0.656, 0.573, 0.194]), // 2 Gold
    ([0.345, 0.514, 0.132], [0.465, 0.575, 0.208]), // 3 Light Green
    ([0.639, 0.362, 0.426], [0.693, 0.526, 0.554]), // 4 Pink
    ([0.097, 0.374, 0.097], [0.120, 0.412, 0.120]), // 5 Green
    ([0.417, 0.322, 0.615], [0.608, 0.419, 0.685]), // 6 Violet
    ([0.123, 0.626, 0.624], [0.136, 0.655, 0.607]), // 7 Teal
    ([0.169, 0.508, 0.615], [0.092, 0.227, 0.455]), // 8 Blue
    ([0.533, 0.260, 0.575], [0.485, 0.229, 0.508]), // 9 Purple
    ([0.649, 0.522, 0.127], [0.712, 0.540, 0.172]), // 10 Amber
    ([0.404, 0.315, 0.155], [0.334, 0.224, 0.102]), // 11 Brown
    ([0.660, 0.265, 0.214], [0.730, 0.314, 0.260]), // 12 Red
];

/// Measured from `ps3-xmb-idle_rpcs3-0.0.43-20574_acc1_month-colours_20th-1300.png` (Jan..Dec).
const PS3_MONTHS_12: [([f32; 3], [f32; 3]); 12] = [
    ([0.613, 0.605, 0.444], [0.636, 0.589, 0.372]), // Jan (khaki)
    ([0.480, 0.559, 0.229], [0.485, 0.565, 0.256]), // Feb (olive)
    ([0.514, 0.477, 0.342], [0.620, 0.552, 0.480]), // Mar (taupe)
    ([0.395, 0.402, 0.312], [0.275, 0.434, 0.252]), // Apr (moss)
    ([0.306, 0.386, 0.381], [0.478, 0.443, 0.521]), // May (slate)
    ([0.343, 0.513, 0.631], [0.303, 0.601, 0.618]), // Jun (aqua)
    ([0.248, 0.590, 0.631], [0.174, 0.372, 0.492]), // Jul (cerulean)
    ([0.403, 0.439, 0.606], [0.382, 0.271, 0.483]), // Aug (indigo)
    ([0.606, 0.444, 0.405], [0.650, 0.495, 0.311]), // Sep (peach)
    ([0.538, 0.452, 0.226], [0.434, 0.332, 0.176]), // Oct (ochre)
    ([0.460, 0.334, 0.223], [0.527, 0.317, 0.244]), // Nov (bronze)
    ([0.635, 0.471, 0.449], [0.648, 0.549, 0.536]), // Dec (rose)
];

/// Measured from `psp-xmb-idle_ppsspp-bf11170ed407_acc1-software_theme-colours-01-34.png`
/// (the 12 monthly colours, indices 23..=34 in the PSP picker).
const PSP_MONTHLY_12: [([f32; 3], [f32; 3]); 12] = [
    ([0.794, 0.794, 0.794], [0.897, 0.898, 0.892]), // Jan / Silver
    ([0.936, 0.844, 0.262], [1.000, 0.957, 0.263]), // Feb / Gold
    ([0.680, 0.883, 0.107], [0.843, 1.000, 0.032]), // Mar / Light Green
    ([0.929, 0.661, 0.708], [1.000, 0.814, 0.680]), // Apr / Pink
    ([0.046, 0.764, 0.046], [0.327, 0.979, 0.112]), // May / Green
    ([0.812, 0.501, 0.940], [1.000, 0.682, 1.000]), // Jun / Violet
    ([0.015, 0.817, 0.743], [0.346, 1.000, 0.960]), // Jul / Teal
    ([0.027, 0.239, 0.600], [0.337, 0.928, 1.000]), // Aug / Blue
    ([0.623, 0.223, 0.659], [1.000, 0.414, 1.000]), // Sep / Purple
    ([0.925, 0.669, 0.091], [1.000, 0.965, 0.070]), // Oct / Amber
    ([0.469, 0.294, 0.095], [0.889, 0.636, 0.200]), // Nov / Brown
    ([0.988, 0.104, 0.089], [1.000, 0.575, 0.141]), // Dec / Red
];

/// Time-of-day brightness multipliers (top_scale, bottom_scale) measured from
/// `ps3-xmb-idle_rpcs3-0.0.43-20574_acc1_time-of-day_12nov.png`.
/// At night (21:00..03:00), the top drops to near-black while the bottom retains a warm glow.
const PS3_TOD_CURVE: [(f32, f32, f32); 8] = [
    (0.5, 0.02, 0.34),  // 00:30
    (3.0, 0.02, 0.44),  // 03:00
    (6.0, 0.70, 0.95),  // 06:00
    (9.0, 0.91, 0.98),  // 09:00
    (12.0, 1.00, 1.00), // 12:00
    (15.0, 1.08, 0.99), // 15:00
    (17.0, 1.05, 0.97), // 17:00
    (21.0, 0.02, 0.56), // 21:00
];

fn sample_tod_scales(hour: f32) -> (f32, f32) {
    let h = hour.rem_euclid(24.0);
    for i in 0..PS3_TOD_CURVE.len() {
        let (h0, t0, b0) = PS3_TOD_CURVE[i];
        let (h1, t1, b1) = PS3_TOD_CURVE[(i + 1) % PS3_TOD_CURVE.len()];
        let span = if h1 > h0 { h1 - h0 } else { (24.0 - h0) + h1 };
        let dist = if h >= h0 { h - h0 } else { (24.0 - h0) + h };
        if dist <= span {
            let f = (dist / span.max(1e-4)).clamp(0.0, 1.0);
            return (t0 + (t1 - t0) * f, b0 + (b1 - b0) * f);
        }
    }
    (1.0, 1.0)
}

fn scale_rgb(c: [f32; 3], s: f32) -> [f32; 3] {
    [(c[0] * s).clamp(0.0, 1.0), (c[1] * s).clamp(0.0, 1.0), (c[2] * s).clamp(0.0, 1.0)]
}

fn brighten_accent(top: [f32; 3], bottom: [f32; 3]) -> [f32; 3] {
    [
        ((top[0] + bottom[0]) * 0.5 * 0.65 + 0.35).clamp(0.0, 1.0),
        ((top[1] + bottom[1]) * 0.5 * 0.65 + 0.35).clamp(0.0, 1.0),
        ((top[2] + bottom[2]) * 0.5 * 0.65 + 0.35).clamp(0.0, 1.0),
    ]
}

/// Resolve the PS3 XMB palette for a theme, month (1..=12), and hour (0.0..24.0).
pub fn resolve_ps3_palette(theme: ThemeColor, month: u8, hour: f32) -> ResolvedPalette {
    let month_idx = (month.clamp(1, 12) - 1) as usize;
    let (top, bottom) = match theme.fixed_index() {
        Some(idx) => PS3_FIXED_12[idx],
        None => {
            let (base_top, base_bot) = PS3_MONTHS_12[month_idx];
            let (ts, bs) = sample_tod_scales(hour);
            (scale_rgb(base_top, ts), scale_rgb(base_bot, bs))
        }
    };
    let accent = brighten_accent(top, bottom);
    ResolvedPalette { top, bottom, accent }
}

/// Resolve the PSP XMB / Wave palette for a theme and month (1..=12).
pub fn resolve_psp_palette(theme: ThemeColor, month: u8) -> ResolvedPalette {
    let idx = theme.fixed_index().unwrap_or_else(|| (month.clamp(1, 12) - 1) as usize);
    let (top, bottom) = PSP_MONTHLY_12[idx];
    let accent = brighten_accent(top, bottom);
    ResolvedPalette { top, bottom, accent }
}

/// Current calendar month (1..=12) and fractional hour (0.0..24.0) from system UTC time.
/// Uses Howard Hinnant's civil-from-days algorithm so no extra crate is needed.
pub fn current_month_and_hour() -> (u8, f32) {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = (secs / 86_400) as i64;
    let sec_of_day = (secs % 86_400) as f32;
    let hour = sec_of_day / 3600.0;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    (month.clamp(1, 12), hour)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_ps3_is_darker_at_night_than_noon() {
        let night = resolve_ps3_palette(ThemeColor::Original, 11, 1.0);
        let noon = resolve_ps3_palette(ThemeColor::Original, 11, 12.0);
        assert!(night.top[0] < 0.05, "night top should be near black: {:?}", night.top);
        assert!(noon.top[0] > 0.4, "noon top should be bright bronze: {:?}", noon.top);
        assert!(night.bottom[0] > night.top[0], "night bottom keeps warm glow");
    }

    #[test]
    fn fixed_theme_ignores_time_of_day() {
        let a = resolve_ps3_palette(ThemeColor::Blue, 1, 2.0);
        let b = resolve_ps3_palette(ThemeColor::Blue, 7, 14.0);
        assert_eq!(a, b);
    }

    #[test]
    fn theme_cycle_wraps_cleanly() {
        let mut t = ThemeColor::Original;
        for _ in 0..ThemeColor::ALL.len() {
            t = t.next();
        }
        assert_eq!(t, ThemeColor::Original);
        assert_eq!(t.prev().next(), ThemeColor::Original);
    }
}
