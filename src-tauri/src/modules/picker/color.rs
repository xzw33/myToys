pub fn rgb_to_hex(r: u8, g: u8, b: u8, upper: bool) -> String {
    if upper {
        format!("#{:02X}{:02X}{:02X}", r, g, b)
    } else {
        format!("#{:02x}{:02x}{:02x}", r, g, b)
    }
}

pub fn format_rgb(r: u8, g: u8, b: u8) -> String {
    format!("rgb({}, {}, {})", r, g, b)
}

/// 标准 HSL 换算；h 0..360（取整，360 归一为 0），s/l 为 0..100 整数
pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> [u32; 3] {
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) / 2.0;
    let d = max - min;
    let (h, s) = if d == 0.0 {
        (0.0, 0.0)
    } else {
        let s = d / (1.0 - (2.0 * l - 1.0).abs());
        let mut h = if max == rf {
            ((gf - bf) / d).rem_euclid(6.0)
        } else if max == gf {
            (bf - rf) / d + 2.0
        } else {
            (rf - gf) / d + 4.0
        };
        h *= 60.0;
        if h < 0.0 {
            h += 360.0;
        }
        (h, s)
    };
    let mut h_i = h.round() as i64;
    if h_i >= 360 || h_i < 0 {
        h_i = 0;
    }
    let s_i = (s * 100.0).round().clamp(0.0, 100.0) as u32;
    let l_i = (l * 100.0).round().clamp(0.0, 100.0) as u32;
    [h_i as u32, s_i, l_i]
}

pub fn format_hsl(r: u8, g: u8, b: u8) -> String {
    let [h, s, l] = rgb_to_hsl(r, g, b);
    format!("hsl({}, {}%, {}%)", h, s, l)
}

pub fn format_color(r: u8, g: u8, b: u8, format: &str, hex_upper: bool) -> String {
    match format {
        "rgb" => format_rgb(r, g, b),
        "hsl" => format_hsl(r, g, b),
        _ => rgb_to_hex(r, g, b, hex_upper),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_rgb_formatting() {
        assert_eq!(rgb_to_hex(0, 0, 0, true), "#000000");
        assert_eq!(rgb_to_hex(255, 255, 255, true), "#FFFFFF");
        assert_eq!(rgb_to_hex(79, 110, 247, true), "#4F6EF7");
        assert_eq!(rgb_to_hex(79, 110, 247, false), "#4f6ef7");
        assert_eq!(format_rgb(79, 110, 247), "rgb(79, 110, 247)");
        assert_eq!(format_rgb(0, 0, 0), "rgb(0, 0, 0)");
    }

    #[test]
    fn hsl_vectors() {
        assert_eq!(rgb_to_hsl(0, 0, 0), [0, 0, 0]);
        assert_eq!(format_hsl(0, 0, 0), "hsl(0, 0%, 0%)");
        assert_eq!(rgb_to_hsl(255, 255, 255), [0, 0, 100]);
        assert_eq!(format_hsl(255, 255, 255), "hsl(0, 0%, 100%)");
        assert_eq!(format_hsl(255, 0, 0), "hsl(0, 100%, 50%)");
        assert_eq!(format_hsl(0, 255, 0), "hsl(120, 100%, 50%)");
        assert_eq!(format_hsl(0, 0, 255), "hsl(240, 100%, 50%)");
        assert_eq!(format_hsl(128, 128, 128), "hsl(0, 0%, 50%)");
        let hsl = rgb_to_hsl(79, 110, 247);
        assert_eq!(hsl, [229, 91, 64]);
        assert_eq!(format_color(79, 110, 247, "hex", true), "#4F6EF7");
        assert_eq!(format_color(79, 110, 247, "rgb", true), "rgb(79, 110, 247)");
        assert_eq!(format_color(79, 110, 247, "hsl", true), "hsl(229, 91%, 64%)");
    }
}
