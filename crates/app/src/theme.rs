//! Glassmorphism colour palettes for light and dark mode.
//!
//! Colours are `0xRRGGBBAA` values; wrap them with `gpui::rgba` at the call
//! site. The alpha byte is what lets the Windows acrylic blur show through
//! panels. A `Palette` is `Copy` and holds only integers, so passing it around
//! costs nothing.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// App backdrop gradient (top-left).
    pub glow_a: u32,
    /// App backdrop gradient (bottom-right).
    pub glow_b: u32,
    pub bg: u32,
    pub sidebar: u32,
    pub surface: u32,
    pub popup: u32,
    pub surface_2: u32,
    pub hover: u32,
    pub selected: u32,
    pub border: u32,
    pub text: u32,
    pub text_muted: u32,
    pub text_dim: u32,
    pub accent: u32,
    pub danger: u32,
    pub warning: u32,
    pub icon: u32,
    pub icon_folder: u32,
    pub icon_drive: u32,
    pub icon_media: u32,
    pub icon_code: u32,
}

pub const DARK: Palette = Palette {
    glow_a: 0x12_18_2e_cc,
    glow_b: 0x2a_14_46_b8,
    bg: 0x0b_0e_16_a6,
    sidebar: 0x15_1a_28_a6,
    surface: 0x1a_20_2e_c4,
    popup: 0x16_1b_28_f2,
    surface_2: 0x24_2b_3c_a6,
    hover: 0xff_ff_ff_14,
    selected: 0x8a_a6_ff_38,
    border: 0xff_ff_ff_24,
    text: 0xee_f2_fa_ff,
    text_muted: 0xae_b8_cc_ff,
    text_dim: 0x76_82_99_ff,
    accent: 0x8a_a8_ff_ff,
    danger: 0xff_7d_70_ff,
    warning: 0xff_c4_6b_ff,
    icon: 0xd4_dc_ea_ff,
    icon_folder: 0xf0_cb_6e_ff,
    icon_drive: 0x8c_be_ff_ff,
    icon_media: 0xcb_9b_f5_ff,
    icon_code: 0x77_d9_ad_ff,
};

pub const LIGHT: Palette = Palette {
    glow_a: 0xdc_e9_ff_b3,
    glow_b: 0xf3_e6_ff_a6,
    bg: 0xf3_f6_fb_66,
    sidebar: 0xff_ff_ff_5c,
    surface: 0xff_ff_ff_8c,
    popup: 0xff_ff_ff_f0,
    surface_2: 0xf7_fa_ff_4d,
    hover: 0x1b_24_40_14,
    selected: 0x3b_63_e8_33,
    border: 0x2a_3a_66_2e,
    text: 0x1a_1f_2e_ff,
    text_muted: 0x53_5c_6f_ff,
    text_dim: 0x7d_86_99_ff,
    accent: 0x35_5c_dc_ff,
    danger: 0xcf_3a_2e_ff,
    warning: 0xa8_6a_12_ff,
    icon: 0x43_4c_5e_ff,
    icon_folder: 0xd9_9a_00_ff,
    icon_drive: 0x2f_6f_d6_ff,
    icon_media: 0x8a_4f_d0_ff,
    icon_code: 0x1e_9e_6a_ff,
};

#[must_use]
pub fn palette(dark: bool) -> Palette {
    if dark { DARK } else { LIGHT }
}

impl Palette {
    /// Applies the user's glass settings. With glass off, every panel becomes
    /// fully opaque so text stays readable on machines without acrylic.
    #[must_use]
    pub fn glass(mut self, enabled: bool, opacity: f32) -> Self {
        if !enabled {
            return self.opaque();
        }
        let factor = opacity.clamp(0.2, 1.0);
        for color in [
            &mut self.glow_a,
            &mut self.glow_b,
            &mut self.bg,
            &mut self.sidebar,
            &mut self.surface,
            &mut self.surface_2,
            &mut self.hover,
            &mut self.selected,
            &mut self.border,
        ] {
            *color = scale_alpha(*color, factor);
        }
        self.border = with_min_alpha(self.border, 0x18);
        self
    }

    fn opaque(mut self) -> Self {
        for color in [
            &mut self.glow_a,
            &mut self.glow_b,
            &mut self.bg,
            &mut self.sidebar,
            &mut self.surface,
            &mut self.surface_2,
            &mut self.hover,
            &mut self.selected,
            &mut self.border,
        ] {
            *color = with_min_alpha(*color, 0xFF);
        }
        self
    }
}

fn scale_alpha(color: u32, factor: f32) -> u32 {
    #[allow(clippy::cast_precision_loss)]
    let alpha = (color & 0xFF) as f32 * factor;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let alpha = alpha.round().clamp(0., 255.) as u32;
    (color & 0xFFFF_FF00) | alpha
}

fn with_min_alpha(color: u32, minimum: u32) -> u32 {
    let alpha = (color & 0xFF).max(minimum);
    (color & 0xFFFF_FF00) | alpha
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(color: u32) -> u32 {
        color & 0xFF
    }

    #[test]
    fn disabling_glass_makes_every_panel_opaque() {
        let p = LIGHT.glass(false, 0.2);
        for color in [p.glow_a, p.glow_b, p.bg, p.sidebar, p.surface, p.surface_2] {
            assert_eq!(alpha(color), 0xFF);
        }
        assert_eq!(alpha(DARK.glass(false, 0.2).sidebar), 0xFF);
    }

    #[test]
    fn frost_strength_changes_panel_alpha() {
        let clear = LIGHT.glass(true, 0.2);
        let frosted = LIGHT.glass(true, 1.0);
        assert!(alpha(clear.surface) < alpha(frosted.surface));
        assert_eq!(alpha(frosted.surface), alpha(LIGHT.surface));
        assert!(alpha(clear.border) >= 0x18);
    }
}
