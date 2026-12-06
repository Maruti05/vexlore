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
    glow_a: 0xe9_f1_ff_c2,
    glow_b: 0xf6_e9_ff_b3,
    bg: 0xf3_f6_fb_b3,
    sidebar: 0xff_ff_ff_a6,
    surface: 0xff_ff_ff_d9,
    popup: 0xff_ff_ff_f2,
    surface_2: 0xff_ff_ff_99,
    hover: 0x1b_24_40_12,
    selected: 0x3b_63_e8_2e,
    border: 0x1b_24_40_24,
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
