//! Colour palettes for light and dark mode. Colours are 0xRRGGBB values; wrap
//! them with `gpui::rgb` at the call site. A `Palette` is `Copy` and holds only
//! integers, so passing it around costs nothing.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub bg: u32,
    pub sidebar: u32,
    pub surface: u32,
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
    bg: 0x17_19_1e,
    sidebar: 0x1b_1e_24,
    surface: 0x20_24_2c,
    surface_2: 0x27_2c_36,
    hover: 0x2a_30_3b,
    selected: 0x2b_3a_5c,
    border: 0x2d_32_3c,
    text: 0xe7_e9_ee,
    text_muted: 0x9a_a3_b5,
    text_dim: 0x6c_75_89,
    accent: 0x7c_9c_ff,
    danger: 0xf2_76_6b,
    warning: 0xf0_b9_54,
    icon: 0xb9_c2_d3,
    icon_folder: 0xe8_c3_6a,
    icon_drive: 0x7f_b5_ff,
    icon_media: 0xc3_8d_f5,
    icon_code: 0x6e_d1_a5,
};

pub const LIGHT: Palette = Palette {
    bg: 0xf5_f6_f8,
    sidebar: 0xed_ef_f3,
    surface: 0xff_ff_ff,
    surface_2: 0xf0_f2_f5,
    hover: 0xe3_e7_ee,
    selected: 0xdc_e6_ff,
    border: 0xd6_db_e3,
    text: 0x1c_20_30,
    text_muted: 0x5b_63_76,
    text_dim: 0x8a_91_a3,
    accent: 0x3b_63_e8,
    danger: 0xd9_3c_2f,
    warning: 0xb7_79_1f,
    icon: 0x4a_52_63,
    icon_folder: 0xd9_9a_00,
    icon_drive: 0x2f_6f_d6,
    icon_media: 0x8a_4f_d0,
    icon_code: 0x1e_9e_6a,
};

#[must_use]
pub fn palette(dark: bool) -> Palette {
    if dark { DARK } else { LIGHT }
}
