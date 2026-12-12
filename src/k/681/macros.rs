//! Macro blob encoding/decoding: header pairs, named entries, and
//! 4-byte events (packed type/up/delay/usage).

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("macro entry out of bounds")]
    EntryOutOfBounds,
    #[error("empty macro entry")]
    EmptyEntry,
    #[error("macro name out of bounds")]
    NameOutOfBounds,
}

pub type Result<T> = std::result::Result<T, DecodeError>;

/// One macro event: 20-bit delay before it fires, plus its payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacroEvent {
    /// Event kind: 0 key, 1 special key, 2 modifier, 3/4 actions, 5 move.
    pub kind: u8,
    /// Key-up marker (kinds 0-2 only).
    pub up: bool,
    /// Milliseconds before this event fires.
    pub delay_ms: u32,
    /// HID usage (kinds 0/1), modifier mask (kind 2), signed delta (kind 5).
    pub usage: u8,
}

/// One named macro definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroDef {
    pub name: String,
    pub events: Vec<MacroEvent>,
}

/// Total blob length implied by a first page's header pairs
/// (offset/size pairs until a zero pair; at least the header itself).
pub fn blob_len(first_page: &[u8]) -> usize {
    let count = header_count(first_page);
    let mut total = count * 4;
    for i in 0..count {
        let off = u16::from_le_bytes([first_page[i * 4], first_page[i * 4 + 1]]) as usize;
        let size = u16::from_le_bytes([first_page[i * 4 + 2], first_page[i * 4 + 3]]) as usize;
        total = total.max(off + size);
    }
    total.max(4)
}

/// Number of header pairs: the first entry offset is the header size.
fn header_count(blob: &[u8]) -> usize {
    if blob.len() < 4 {
        return 0;
    }
    let first_off = u16::from_le_bytes([blob[0], blob[1]]) as usize;
    first_off / 4
}

fn decode_event(bytes: &[u8]) -> MacroEvent {
    MacroEvent {
        kind: (bytes[0] >> 4) & 0x07,
        up: bytes[0] & 0x80 != 0,
        delay_ms: ((bytes[0] as u32 & 0x0f) << 16) | ((bytes[1] as u32) << 8) | bytes[2] as u32,
        usage: bytes[3],
    }
}

fn encode_event(event: &MacroEvent) -> [u8; 4] {
    let delay = event.delay_ms.min(0xF_FFFF);
    let up_bit = if event.up && event.kind < 3 { 0x80 } else { 0 };
    [
        up_bit | ((event.kind & 0x07) << 4) | ((delay >> 16) as u8 & 0x0f),
        (delay >> 8) as u8,
        delay as u8,
        event.usage,
    ]
}

/// Decode a full macro blob into definitions.
pub fn decode_blob(blob: &[u8]) -> Result<Vec<MacroDef>> {
    let mut macros = Vec::new();
    for pair in 0..header_count(blob) {
        let off = u16::from_le_bytes([blob[pair * 4], blob[pair * 4 + 1]]) as usize;
        let size = u16::from_le_bytes([blob[pair * 4 + 2], blob[pair * 4 + 3]]) as usize;
        if off == 0 || size == 0 {
            break;
        }
        let entry = blob
            .get(off..off + size)
            .ok_or(DecodeError::EntryOutOfBounds)?;
        let (name, events) = decode_entry(entry)?;
        macros.push(MacroDef { name, events });
    }
    Ok(macros)
}

fn decode_entry(entry: &[u8]) -> Result<(String, Vec<MacroEvent>)> {
    if entry.is_empty() {
        return Err(DecodeError::EmptyEntry);
    }
    let name_len = entry[0] as usize;
    let name_end = 1 + name_len;
    if name_end > entry.len() {
        return Err(DecodeError::NameOutOfBounds);
    }
    let units: Vec<u16> = entry[1..name_end]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let name = String::from_utf16_lossy(&units);
    let mut events = Vec::new();
    for chunk in entry[name_end..].as_chunks::<4>().0 {
        events.push(decode_event(chunk));
    }
    Ok((name, events))
}

/// Encode definitions into a blob (header pairs + entries).
pub fn encode_blob(macros: &[MacroDef]) -> Vec<u8> {
    let header_len = macros.len() * 4;
    let mut offsets = Vec::with_capacity(macros.len());
    let mut entries = Vec::new();
    let mut offset = header_len;
    for macro_def in macros {
        let mut entry = Vec::new();
        // Name limit: 30 UTF-16 code units.
        let mut units = 0usize;
        let mut name_bytes: Vec<u8> = Vec::new();
        for c in macro_def.name.chars() {
            let len = c.len_utf16();
            if units + len > 30 {
                break;
            }
            units += len;
            let mut buf = [0u16; 2];
            name_bytes.extend(
                c.encode_utf16(&mut buf)
                    .iter()
                    .flat_map(|u| u.to_le_bytes()),
            );
        }
        entry.push(name_bytes.len() as u8);
        entry.extend_from_slice(&name_bytes);
        for event in &macro_def.events {
            entry.extend_from_slice(&encode_event(event));
        }
        offsets.push((offset as u16, entry.len() as u16));
        offset += entry.len();
        entries.push(entry);
    }
    let mut blob = Vec::with_capacity(offset);
    for (off, size) in offsets {
        blob.extend_from_slice(&off.to_le_bytes());
        blob.extend_from_slice(&size.to_le_bytes());
    }
    for entry in entries {
        blob.extend_from_slice(&entry);
    }
    blob
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<MacroDef> {
        vec![
            MacroDef {
                name: "test".to_string(),
                events: vec![
                    MacroEvent {
                        kind: 2,
                        up: false,
                        delay_ms: 68,
                        usage: 0x01,
                    },
                    MacroEvent {
                        kind: 2,
                        up: true,
                        delay_ms: 53,
                        usage: 0x01,
                    },
                ],
            },
            MacroDef {
                name: "hi".to_string(),
                events: vec![
                    MacroEvent {
                        kind: 0,
                        up: false,
                        delay_ms: 157,
                        usage: 0x04,
                    },
                    MacroEvent {
                        kind: 0,
                        up: true,
                        delay_ms: 218,
                        usage: 0x04,
                    },
                    MacroEvent {
                        kind: 0,
                        up: false,
                        delay_ms: 172,
                        usage: 0x16,
                    },
                    MacroEvent {
                        kind: 0,
                        up: true,
                        delay_ms: 203,
                        usage: 0x16,
                    },
                    MacroEvent {
                        kind: 0,
                        up: false,
                        delay_ms: 125,
                        usage: 0x07,
                    },
                    MacroEvent {
                        kind: 0,
                        up: true,
                        delay_ms: 203,
                        usage: 0x07,
                    },
                    MacroEvent {
                        kind: 0,
                        up: false,
                        delay_ms: 110,
                        usage: 0x09,
                    },
                    MacroEvent {
                        kind: 0,
                        up: true,
                        delay_ms: 0,
                        usage: 0x09,
                    },
                ],
            },
        ]
    }

    #[test]
    fn blob_round_trip() {
        let macros = sample();
        let blob = encode_blob(&macros);
        // Header example from captures: entry1 offset 8, entry2 right after.
        assert_eq!(u16::from_le_bytes([blob[0], blob[1]]), 8);
        assert_eq!(decode_blob(&blob).unwrap(), macros);
    }

    #[test]
    fn blob_len_reads_header_pairs() {
        let blob = encode_blob(&sample());
        let mut page = vec![0u8; 512];
        page[..blob.len()].copy_from_slice(&blob);
        assert_eq!(blob_len(&page), blob.len());
        assert_eq!(blob_len(&[0u8; 512]), 4);
    }

    #[test]
    fn long_names_truncate_to_30_units() {
        let long = "a".repeat(40);
        let emoji = "\u{1f600}".repeat(20);
        let macros = vec![
            MacroDef {
                name: long,
                events: vec![],
            },
            MacroDef {
                name: emoji,
                events: vec![],
            },
        ];
        let blob = encode_blob(&macros);
        let decoded = decode_blob(&blob).unwrap();
        assert_eq!(decoded[0].name.chars().count(), 30);
        assert_eq!(decoded[1].name.chars().count(), 15);
    }

    #[test]
    fn empty_blob_decodes_to_no_macros() {
        assert_eq!(decode_blob(&[]).unwrap(), Vec::<MacroDef>::new());
        assert_eq!(decode_blob(&[0u8; 512]).unwrap(), Vec::<MacroDef>::new());
    }
}
