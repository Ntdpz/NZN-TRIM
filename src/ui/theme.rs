use eframe::egui::{
    self, Color32, Context, FontData, FontDefinitions, FontFamily, Stroke, Visuals,
};
use std::{env, fs, path::Path, sync::Arc};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub preview: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub button: Color32,
    pub selected: Color32,
    pub warning: Color32,
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Palette {
    pub fn apply(ctx: &Context, dark: bool) -> Self {
        let palette = if dark {
            Self {
                bg: rgb(0x0c1222),
                panel: rgb(0x151d30),
                preview: rgb(0x090d19),
                line: rgb(0x383154),
                text: rgb(0xf5f2ff),
                muted: rgb(0xa9aec9),
                accent: rgb(0xc197ff),
                button: rgb(0x7135bd),
                selected: rgb(0x492f70),
                warning: rgb(0xf0c68c),
            }
        } else {
            Self {
                bg: rgb(0xf6f3fc),
                panel: rgb(0xffffff),
                preview: rgb(0xeee7f9),
                line: rgb(0xd4c6e6),
                text: rgb(0x211934),
                muted: rgb(0x645775),
                accent: rgb(0x6a30ab),
                button: rgb(0x6a30ab),
                selected: rgb(0xe4d0ff),
                warning: rgb(0x80510b),
            }
        };
        let mut visuals = if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.override_text_color = Some(palette.text);
        visuals.panel_fill = palette.bg;
        visuals.extreme_bg_color = palette.preview;
        visuals.faint_bg_color = palette.panel;
        visuals.selection.bg_fill = palette.selected;
        visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent);
        visuals.text_cursor.stroke = Stroke::new(2.0_f32, palette.accent);
        visuals.widgets.inactive.weak_bg_fill = palette.panel;
        visuals.widgets.inactive.bg_fill = palette.panel;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.line);
        visuals.widgets.hovered.weak_bg_fill = palette.selected;
        visuals.widgets.hovered.bg_fill = palette.selected;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.accent);
        visuals.widgets.active.bg_fill = palette.selected;
        visuals.widgets.active.weak_bg_fill = palette.selected;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.accent);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.line);
        ctx.set_visuals(visuals);
        palette
    }
}

pub fn fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    if let Some(windows) = env::var_os("WINDIR") {
        for (filename, family, first) in [
            ("segoeui.ttf", FontFamily::Proportional, true),
            ("LeelawUI.ttf", FontFamily::Proportional, false),
            ("LeelawUI.ttf", FontFamily::Monospace, false),
        ] {
            if let Ok(bytes) = fs::read(Path::new(&windows).join("Fonts").join(filename)) {
                fonts
                    .font_data
                    .entry(filename.to_owned())
                    .or_insert_with(|| Arc::new(FontData::from_owned(bytes)));
                let names = fonts.families.entry(family).or_default();
                if first {
                    names.insert(0, filename.into());
                } else {
                    names.push(filename.into());
                }
            }
        }
    }
    ctx.set_fonts(fonts);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size.y = 32.0;
    });
}
