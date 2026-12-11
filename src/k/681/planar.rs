//! Planar color-group body helpers (R/G/B planes, stride 126).

/// Convert a planar color-group body (R/G/B planes, stride 126) to
/// interleaved per-slot RGB triplets.
pub(crate) fn planar_to_interleaved(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(378);
    for slot in 0..126 {
        out.push(body.get(slot).copied().unwrap_or(0));
        out.push(body.get(126 + slot).copied().unwrap_or(0));
        out.push(body.get(252 + slot).copied().unwrap_or(0));
    }
    out
}

pub(crate) fn set_slot_color(body: &mut [u8], slot: usize, color: [u8; 3]) {
    if slot < 126 && body.len() >= 384 {
        body[slot] = color[0];
        body[126 + slot] = color[1];
        body[252 + slot] = color[2];
    }
}

#[cfg(test)]
mod tests {
    use super::{planar_to_interleaved, set_slot_color};

    #[test]
    fn planar_body_converts_to_interleaved() {
        let mut body = vec![0u8; 384];
        body[5] = 10;
        body[126 + 5] = 20;
        body[252 + 5] = 30;
        let out = planar_to_interleaved(&body);
        assert_eq!(out.len(), 378);
        assert_eq!(&out[15..18], &[10, 20, 30]);
    }
    #[test]
    fn set_slot_color_writes_planes() {
        let mut body = vec![0u8; 384];
        set_slot_color(&mut body, 7, [1, 2, 3]);
        assert_eq!(body[7], 1);
        assert_eq!(body[126 + 7], 2);
        assert_eq!(body[252 + 7], 3);
        set_slot_color(&mut body, 200, [9, 9, 9]);
        assert_eq!(body[200], 0);
    }
}
