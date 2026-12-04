//! The ICC profile of the output TIFF: sRGB primaries with the BT.709 curve.
//!
//! An ICC v2.4 display matrix/TRC profile. One shared `curv` tag holds 4096
//! 16-bit samples of the inverse BT.709 curve (encoded value to linear light).

const CURVE_ENTRIES: usize = 4096;

/// Inverse BT.709 curve: encoded value `v` in [0, 1] to linear light.
fn bt709_decode(v: f64) -> f64 {
    if v < 0.081 {
        v / 4.5
    } else {
        ((v + 0.099) / 1.099).powf(1.0 / 0.45)
    }
}

fn s15f16(v: f64) -> [u8; 4] {
    ((v * 65536.0).round() as i32).to_be_bytes()
}

fn xyz_tag(xyz: [f64; 3]) -> Vec<u8> {
    let mut t = b"XYZ \0\0\0\0".to_vec();
    for v in xyz {
        t.extend_from_slice(&s15f16(v));
    }
    t
}

fn text_tag(text: &str) -> Vec<u8> {
    let mut t = b"text\0\0\0\0".to_vec();
    t.extend_from_slice(text.as_bytes());
    t.push(0);
    t
}

fn desc_tag(text: &str) -> Vec<u8> {
    let mut t = b"desc\0\0\0\0".to_vec();
    t.extend_from_slice(&(text.len() as u32 + 1).to_be_bytes());
    t.extend_from_slice(text.as_bytes());
    t.push(0);
    // Unicode language code and count, ScriptCode code and count, 67 pad bytes.
    t.extend_from_slice(&[0; 4 + 4 + 2 + 1 + 67]);
    t
}

fn curve_tag() -> Vec<u8> {
    let mut t = b"curv\0\0\0\0".to_vec();
    t.extend_from_slice(&(CURVE_ENTRIES as u32).to_be_bytes());
    for i in 0..CURVE_ENTRIES {
        let l = bt709_decode(i as f64 / (CURVE_ENTRIES - 1) as f64);
        t.extend_from_slice(&((l * 65535.0).round().clamp(0.0, 65535.0) as u16).to_be_bytes());
    }
    t
}

/// The profile bytes.
pub fn srgb_primaries_bt709_curve() -> Vec<u8> {
    // D50 (PCS illuminant) and the D50-adapted sRGB colorants.
    let d50 = [0.9642, 1.0, 0.8249];
    let curve = curve_tag();
    let tags: [(&[u8; 4], Vec<u8>); 8] = [
        (b"desc", desc_tag("sRGB primaries, BT.709 curve")),
        (b"wtpt", xyz_tag(d50)),
        (b"rXYZ", xyz_tag([0.4360, 0.2225, 0.0139])),
        (b"gXYZ", xyz_tag([0.3851, 0.7169, 0.0971])),
        (b"bXYZ", xyz_tag([0.1431, 0.0606, 0.7141])),
        (b"rTRC", curve),
        (b"gTRC", Vec::new()),
        (b"bTRC", Vec::new()),
    ];
    let cprt = text_tag("Public domain");

    let table_len = 4 + 12 * (tags.len() + 1);
    let mut body: Vec<u8> = Vec::new();
    let mut table: Vec<u8> = Vec::new();
    table.extend_from_slice(&(tags.len() as u32 + 1).to_be_bytes());
    let mut curve_at = 0usize;
    let mut curve_len = 0usize;
    let add =
        |sig: &[u8; 4], data: &[u8], body: &mut Vec<u8>, table: &mut Vec<u8>| -> (usize, usize) {
            let offset = 128 + table_len + body.len();
            table.extend_from_slice(sig);
            table.extend_from_slice(&(offset as u32).to_be_bytes());
            table.extend_from_slice(&(data.len() as u32).to_be_bytes());
            body.extend_from_slice(data);
            while !body.len().is_multiple_of(4) {
                body.push(0);
            }
            (offset, data.len())
        };
    for (sig, data) in &tags {
        match *sig {
            b"rTRC" => (curve_at, curve_len) = add(sig, data, &mut body, &mut table),
            b"gTRC" | b"bTRC" => {
                // Share the red curve's data.
                table.extend_from_slice(*sig);
                table.extend_from_slice(&(curve_at as u32).to_be_bytes());
                table.extend_from_slice(&(curve_len as u32).to_be_bytes());
            }
            _ => {
                add(sig, data, &mut body, &mut table);
            }
        }
    }
    add(b"cprt", &cprt, &mut body, &mut table);

    let total = 128 + table.len() + body.len();
    let mut p = Vec::with_capacity(total);
    p.extend_from_slice(&(total as u32).to_be_bytes());
    p.extend_from_slice(&[0; 4]); // preferred CMM
    p.extend_from_slice(&[2, 0x40, 0, 0]); // version 2.4.0
    p.extend_from_slice(b"mntr");
    p.extend_from_slice(b"RGB ");
    p.extend_from_slice(b"XYZ ");
    for v in [2024u16, 1, 1, 0, 0, 0] {
        p.extend_from_slice(&v.to_be_bytes()); // creation date
    }
    p.extend_from_slice(b"acsp");
    p.extend_from_slice(&[0; 4 + 4 + 4 + 4 + 8]); // platform, flags, manufacturer, model, attributes
    p.extend_from_slice(&[0; 4]); // rendering intent: perceptual
    for v in d50 {
        p.extend_from_slice(&s15f16(v));
    }
    p.extend_from_slice(&[0; 4 + 16 + 28]); // creator, profile ID, reserved
    debug_assert_eq!(p.len(), 128);
    p.extend_from_slice(&table);
    p.extend_from_slice(&body);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn be32(b: &[u8], at: usize) -> usize {
        u32::from_be_bytes(b[at..at + 4].try_into().unwrap()) as usize
    }

    fn tags(p: &[u8]) -> HashMap<String, (usize, usize)> {
        (0..be32(p, 128))
            .map(|i| {
                let e = 132 + 12 * i;
                (
                    String::from_utf8(p[e..e + 4].to_vec()).unwrap(),
                    (be32(p, e + 4), be32(p, e + 8)),
                )
            })
            .collect()
    }

    #[test]
    fn icc_profile_has_matrix_trc_tags() {
        let p = srgb_primaries_bt709_curve();
        assert_eq!(be32(&p, 0), p.len(), "header size field");
        assert_eq!(&p[36..40], b"acsp");
        assert_eq!(&p[12..16], b"mntr");
        let t = tags(&p);
        for name in [
            "desc", "wtpt", "rXYZ", "gXYZ", "bXYZ", "rTRC", "gTRC", "bTRC", "cprt",
        ] {
            let (off, len) = *t.get(name).unwrap_or_else(|| panic!("tag {name} missing"));
            assert!(off + len <= p.len(), "tag {name} lies inside the profile");
        }
    }

    #[test]
    fn icc_curve_is_inverse_bt709() {
        let p = srgb_primaries_bt709_curve();
        let (off, len) = tags(&p)["rTRC"];
        assert_eq!(&p[off..off + 4], b"curv");
        let n = be32(&p, off + 8);
        assert_eq!(n, 4096);
        assert_eq!(len, 12 + 2 * n);
        let entry = |i: usize| {
            u16::from_be_bytes(p[off + 12 + 2 * i..off + 14 + 2 * i].try_into().unwrap())
        };
        // Table entries nearest to the named inputs, against the BT.709
        // inverse formula evaluated at each entry's own coordinate.
        let inverse = |v: f64| {
            if v < 0.081 {
                v / 4.5
            } else {
                ((v + 0.099) / 1.099).powf(1.0 / 0.45)
            }
        };
        for v in [0.0, 0.081, 0.5, 1.0] {
            let i = (v * (n - 1) as f64).round() as usize;
            let at = i as f64 / (n - 1) as f64;
            let got = entry(i) as f64 / 65535.0;
            let want = inverse(at);
            assert!(
                (got - want).abs() <= 1.0 / 65535.0,
                "v={v}: {got} vs {want}"
            );
        }
        assert_eq!(entry(0), 0);
        assert_eq!(entry(n - 1), 65535);
        // gTRC and bTRC reuse the same shared curve.
        let t = tags(&p);
        assert_eq!(t["gTRC"], t["rTRC"]);
        assert_eq!(t["bTRC"], t["rTRC"]);
    }
}
