//! The ICC profile of the output TIFF: sRGB primaries with the BT.709 curve.
//!
//! An ICC v2.4 display matrix/TRC profile. One shared `curv` tag holds 4096
//! 16-bit samples of the inverse BT.709 curve (encoded value to linear light).

/// The number of entries of the tone curve in the ICC profile.
const CURVE_ENTRIES: usize = 4096;

/// The ICC profile of the output TIFF: sRGB primaries with the BT.709 curve.
pub struct IccProfile;

impl IccProfile {
    /// Inverse BT.709 curve: encoded value `encoded` in [0, 1] to linear light.
    fn bt709_decode(encoded: f64) -> f64 {
        if encoded < 0.081 {
            encoded / 4.5
        } else {
            ((encoded + 0.099) / 1.099).powf(1.0 / 0.45)
        }
    }

    /// A signed 15.16 fixed-point number as big-endian bytes.
    fn fixed_point_bytes(value: f64) -> [u8; 4] {
        ((value * 65536.0).round() as i32).to_be_bytes()
    }

    /// An `XYZ ` tag holding one colorant or white point.
    fn xyz_tag(xyz: [f64; 3]) -> Vec<u8> {
        let mut tag = b"XYZ \0\0\0\0".to_vec();
        for value in xyz {
            tag.extend_from_slice(&Self::fixed_point_bytes(value));
        }
        tag
    }

    /// A `text` tag.
    fn text_tag(text: &str) -> Vec<u8> {
        let mut tag = b"text\0\0\0\0".to_vec();
        tag.extend_from_slice(text.as_bytes());
        tag.push(0);
        tag
    }

    /// A `desc` tag.
    fn description_tag(text: &str) -> Vec<u8> {
        let mut tag = b"desc\0\0\0\0".to_vec();
        tag.extend_from_slice(&(text.len() as u32 + 1).to_be_bytes());
        tag.extend_from_slice(text.as_bytes());
        tag.push(0);
        // Unicode language code and count, ScriptCode code and count, 67 pad bytes.
        tag.extend_from_slice(&[0; 4 + 4 + 2 + 1 + 67]);
        tag
    }

    /// The shared `curv` tag: the inverse BT.709 curve as 4096 16-bit samples.
    fn curve_tag() -> Vec<u8> {
        let mut tag = b"curv\0\0\0\0".to_vec();
        tag.extend_from_slice(&(CURVE_ENTRIES as u32).to_be_bytes());
        for index in 0..CURVE_ENTRIES {
            let linear = Self::bt709_decode(index as f64 / (CURVE_ENTRIES - 1) as f64);
            tag.extend_from_slice(
                &((linear * 65535.0).round().clamp(0.0, 65535.0) as u16).to_be_bytes(),
            );
        }
        tag
    }

    /// The profile bytes.
    pub fn srgb_primaries_bt709_curve() -> Vec<u8> {
        // D50 (PCS illuminant) and the D50-adapted sRGB colorants.
        let white_point = [0.9642, 1.0, 0.8249];
        let (table, body) = Self::tag_table(white_point);
        Self::with_header(white_point, &table, &body)
    }

    /// The tag table and the tag data of the profile, in file order.
    fn tag_table(white_point: [f64; 3]) -> (Vec<u8>, Vec<u8>) {
        let curve = Self::curve_tag();
        let tags: [(&[u8; 4], Vec<u8>); 8] = [
            (
                b"desc",
                Self::description_tag("sRGB primaries, BT.709 curve"),
            ),
            (b"wtpt", Self::xyz_tag(white_point)),
            (b"rXYZ", Self::xyz_tag([0.4360, 0.2225, 0.0139])),
            (b"gXYZ", Self::xyz_tag([0.3851, 0.7169, 0.0971])),
            (b"bXYZ", Self::xyz_tag([0.1431, 0.0606, 0.7141])),
            (b"rTRC", curve),
            (b"gTRC", Vec::new()),
            (b"bTRC", Vec::new()),
        ];
        let copyright = Self::text_tag("Public domain");

        let table_length = 4 + 12 * (tags.len() + 1);
        let mut body: Vec<u8> = Vec::new();
        let mut table: Vec<u8> = Vec::new();
        table.extend_from_slice(&(tags.len() as u32 + 1).to_be_bytes());
        let mut curve_at = 0usize;
        let mut curve_length = 0usize;
        let add = |signature: &[u8; 4],
                   data: &[u8],
                   body: &mut Vec<u8>,
                   table: &mut Vec<u8>|
         -> (usize, usize) {
            let offset = 128 + table_length + body.len();
            table.extend_from_slice(signature);
            table.extend_from_slice(&(offset as u32).to_be_bytes());
            table.extend_from_slice(&(data.len() as u32).to_be_bytes());
            body.extend_from_slice(data);
            while !body.len().is_multiple_of(4) {
                body.push(0);
            }
            (offset, data.len())
        };
        for (signature, data) in &tags {
            match *signature {
                b"rTRC" => (curve_at, curve_length) = add(signature, data, &mut body, &mut table),
                b"gTRC" | b"bTRC" => {
                    // Share the red curve's data.
                    table.extend_from_slice(*signature);
                    table.extend_from_slice(&(curve_at as u32).to_be_bytes());
                    table.extend_from_slice(&(curve_length as u32).to_be_bytes());
                }
                _ => {
                    add(signature, data, &mut body, &mut table);
                }
            }
        }
        add(b"cprt", &copyright, &mut body, &mut table);
        (table, body)
    }

    /// The 128-byte header, then the tag table and the tag data.
    fn with_header(white_point: [f64; 3], table: &[u8], body: &[u8]) -> Vec<u8> {
        let total = 128 + table.len() + body.len();
        let mut profile = Vec::with_capacity(total);
        profile.extend_from_slice(&(total as u32).to_be_bytes());
        profile.extend_from_slice(&[0; 4]); // preferred CMM
        profile.extend_from_slice(&[2, 0x40, 0, 0]); // version 2.4.0
        profile.extend_from_slice(b"mntr");
        profile.extend_from_slice(b"RGB ");
        profile.extend_from_slice(b"XYZ ");
        for value in [2024u16, 1, 1, 0, 0, 0] {
            profile.extend_from_slice(&value.to_be_bytes()); // creation date
        }
        profile.extend_from_slice(b"acsp");
        profile.extend_from_slice(&[0; 4 + 4 + 4 + 4 + 8]); // platform, flags, manufacturer, model, attributes
        profile.extend_from_slice(&[0; 4]); // rendering intent: perceptual
        for value in white_point {
            profile.extend_from_slice(&Self::fixed_point_bytes(value));
        }
        profile.extend_from_slice(&[0; 4 + 16 + 28]); // creator, profile ID, reserved
        debug_assert_eq!(profile.len(), 128);
        profile.extend_from_slice(table);
        profile.extend_from_slice(body);
        profile
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Reads the fields of a profile the tests check.
    struct ProfileReader;

    impl ProfileReader {
        /// The big-endian 32-bit number at `at`.
        fn be32(bytes: &[u8], at: usize) -> usize {
            u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
        }

        /// The tag table: signature to (offset, length).
        fn tags(profile: &[u8]) -> HashMap<String, (usize, usize)> {
            (0..Self::be32(profile, 128))
                .map(|index| {
                    let entry = 132 + 12 * index;
                    (
                        String::from_utf8(profile[entry..entry + 4].to_vec()).unwrap(),
                        (
                            Self::be32(profile, entry + 4),
                            Self::be32(profile, entry + 8),
                        ),
                    )
                })
                .collect()
        }
    }

    /// The profile has the matrix and tone-curve tags of a display profile, all inside the data.
    #[test]
    fn icc_profile_has_matrix_trc_tags() {
        let profile = IccProfile::srgb_primaries_bt709_curve();
        assert_eq!(
            ProfileReader::be32(&profile, 0),
            profile.len(),
            "header size field"
        );
        assert_eq!(&profile[36..40], b"acsp");
        assert_eq!(&profile[12..16], b"mntr");
        let tags = ProfileReader::tags(&profile);
        for name in [
            "desc", "wtpt", "rXYZ", "gXYZ", "bXYZ", "rTRC", "gTRC", "bTRC", "cprt",
        ] {
            let (off, length) = *tags
                .get(name)
                .unwrap_or_else(|| panic!("tag {name} missing"));
            assert!(
                off + length <= profile.len(),
                "tag {name} lies inside the profile"
            );
        }
    }

    /// The shared curve is the inverse BT.709 curve at 4096 points.
    #[test]
    fn icc_curve_is_inverse_bt709() {
        let profile = IccProfile::srgb_primaries_bt709_curve();
        let (off, length) = ProfileReader::tags(&profile)["rTRC"];
        assert_eq!(&profile[off..off + 4], b"curv");
        let entries = ProfileReader::be32(&profile, off + 8);
        assert_eq!(entries, 4096);
        assert_eq!(length, 12 + 2 * entries);
        let entry = |index: usize| {
            u16::from_be_bytes(
                profile[off + 12 + 2 * index..off + 14 + 2 * index]
                    .try_into()
                    .unwrap(),
            )
        };
        // Table entries nearest to the named inputs, against the BT.709
        // inverse formula evaluated at each entry's own coordinate.
        let inverse = |value: f64| {
            if value < 0.081 {
                value / 4.5
            } else {
                ((value + 0.099) / 1.099).powf(1.0 / 0.45)
            }
        };
        for value in [0.0, 0.081, 0.5, 1.0] {
            let index = (value * (entries - 1) as f64).round() as usize;
            let at = index as f64 / (entries - 1) as f64;
            let got = entry(index) as f64 / 65535.0;
            let want = inverse(at);
            assert!(
                (got - want).abs() <= 1.0 / 65535.0,
                "v={v}: {got} vs {want}",
                v = value
            );
        }
        assert_eq!(entry(0), 0);
        assert_eq!(entry(entries - 1), 65535);
        // gTRC and bTRC reuse the same shared curve.
        let tags = ProfileReader::tags(&profile);
        assert_eq!(tags["gTRC"], tags["rTRC"]);
        assert_eq!(tags["bTRC"], tags["rTRC"]);
    }
}
