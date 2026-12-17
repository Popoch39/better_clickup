//! The typefaces of the Themes, embedded in the binary and handed to the gpui text system at
//! startup, so text looks the same whether or not they are installed.

use std::borrow::Cow;

use gpui_kit::App;

/// The families a Theme sets its text in, each named as its font files declare it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Typefaces {
    /// Body text, the default of every window.
    pub text: &'static str,
    /// Titles, headings and the large figures of stats.
    pub title: &'static str,
    /// Data: ids, dates, counts and other figures set among text.
    pub data: &'static str,
}

/// The Spatial design: Inter for text, Space Grotesk for titles and data.
pub const SPATIAL: Typefaces = Typefaces {
    text: "Inter",
    title: "Space Grotesk",
    data: "Space Grotesk",
};

/// The Spectral design: Geist for text and titles, Geist Mono for data.
pub const SPECTRAL: Typefaces = Typefaces {
    text: "Geist",
    title: "Geist",
    data: "Geist Mono",
};

/// The font files, one static face per weight the designs use: the text system picks a face by
/// its declared weight and cannot pick an instance out of a variable font. Inter comes from its
/// 4.1 release, Space Grotesk from its 2.0.0 release, except SemiBold, which upstream ships only
/// inside the variable font: that face is the static instance Google Fonts serves. Geist and
/// Geist Mono come from the 1.10.0 release of vercel/geist-font. All are under the SIL Open Font
/// License, next to the files.
const FONTS: [&[u8]; 11] = [
    include_bytes!("../../assets/fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-Medium.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/space-grotesk/SpaceGrotesk-Medium.ttf"),
    include_bytes!("../../assets/fonts/space-grotesk/SpaceGrotesk-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/space-grotesk/SpaceGrotesk-Bold.ttf"),
    include_bytes!("../../assets/fonts/geist/Geist-Regular.ttf"),
    include_bytes!("../../assets/fonts/geist/Geist-Medium.ttf"),
    include_bytes!("../../assets/fonts/geist/Geist-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/geist-mono/GeistMono-Regular.ttf"),
    include_bytes!("../../assets/fonts/geist-mono/GeistMono-Medium.ttf"),
];

/// Hands the embedded faces to the text system, before any text names their families.
pub fn register(cx: &App) -> anyhow::Result<()> {
    cx.text_system()
        .add_fonts(FONTS.iter().map(|font| Cow::Borrowed(*font)).collect())
}

#[cfg(test)]
mod tests {
    use super::FONTS;

    /// The family and the weight a font file declares: the typographic family when the file
    /// names one, as the text system reads it, and the weight class.
    fn family_and_weight(font: &[u8]) -> (String, u16) {
        let table = |tag: &[u8]| -> &[u8] {
            let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
            (0..count)
                .map(|index| &font[12 + 16 * index..28 + 16 * index])
                .find(|record| &record[..4] == tag)
                .map(|record| {
                    let at = |range: std::ops::Range<usize>| {
                        u32::from_be_bytes(record[range].try_into().unwrap()) as usize
                    };
                    let offset = at(8..12);
                    &font[offset..offset + at(12..16)]
                })
                .unwrap_or_else(|| panic!("no {} table", String::from_utf8_lossy(tag)))
        };
        let u16_at = |bytes: &[u8], at: usize| u16::from_be_bytes([bytes[at], bytes[at + 1]]);

        let names = table(b"name");
        let storage = usize::from(u16_at(names, 4));
        let name = |wanted: u16| {
            (0..usize::from(u16_at(names, 2)))
                .map(|index| &names[6 + 12 * index..18 + 12 * index])
                // Windows platform, US English, UTF-16BE.
                .find(|record| {
                    u16_at(record, 0) == 3
                        && u16_at(record, 4) == 0x409
                        && u16_at(record, 6) == wanted
                })
                .map(|record| {
                    let start = storage + usize::from(u16_at(record, 10));
                    let units: Vec<u16> = names[start..start + usize::from(u16_at(record, 8))]
                        .chunks(2)
                        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                        .collect();
                    String::from_utf16(&units).unwrap()
                })
        };
        let family = name(16).or_else(|| name(1)).expect("no family name");
        (family, u16_at(table(b"OS/2"), 4))
    }

    #[test]
    fn embeds_the_weights_of_every_family_the_themes_use() {
        let mut faces: Vec<_> = FONTS.iter().map(|font| family_and_weight(font)).collect();
        faces.sort();

        let expected = [
            ("Geist", 400),
            ("Geist", 500),
            ("Geist", 600),
            ("Geist Mono", 400),
            ("Geist Mono", 500),
            ("Inter", 400),
            ("Inter", 500),
            ("Inter", 600),
            ("Space Grotesk", 500),
            ("Space Grotesk", 600),
            ("Space Grotesk", 700),
        ]
        .map(|(family, weight)| (family.to_string(), weight));
        assert_eq!(faces, expected);
    }
}
