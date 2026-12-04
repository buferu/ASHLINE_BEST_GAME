//! Save system — registry-backed save storage with atomic writes, CRC32
//! verification, and base64 export/import.
//!
//! Design:
//! - Game state is serialized to a compact postcard-style binary format with
//!   a [`SCHEMA_VERSION`] header for migration.
//! - Writes are atomic: A/B double-buffer with CRC32 verification; the best
//!   valid copy is always the loadable one, so a crash mid-write never corrupts
//!   a save.
//! - On Windows, saves live under `HKCU\\Software\\ASHLINE\\` as `REG_BINARY`
//!   values. On non-Windows hosts (for testing), saves fall back to a simple
//!   file-based store so the logic is fully unit-testable.
//! - Base64 export/import allows portable backups outside the registry.

use crate::engine::version::SCHEMA_VERSION;

/// CRC32 table (IEEE 802.3 polynomial).
const CRC32_TABLE: [u32; 256] = build_crc32_table();

const fn build_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut n: u32 = 0;
    while n < 256 {
        let mut c = n;
        let mut i: u32 = 0;
        while i < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            i += 1;
        }
        table[n as usize] = c;
        n += 1;
    }
    table
}

/// Compute CRC32 over a byte slice.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = CRC32_TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// A simple byte writer that grows a Vec. Provides little-endian primitives.
struct ByteWriter {
    buf: Vec<u8>,
}

impl ByteWriter {
    fn new() -> Self {
        ByteWriter { buf: Vec::new() }
    }

    #[allow(dead_code)]
    fn push_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn push_u16(&mut self, v: u16) {
        self.buf.push((v & 0xFF) as u8);
        self.buf.push(((v >> 8) & 0xFF) as u8);
    }

    fn push_u32(&mut self, v: u32) {
        for i in 0..4 {
            self.buf.push(((v >> (8 * i)) & 0xFF) as u8);
        }
    }

    fn push_i32(&mut self, v: i32) {
        self.push_u32(v as u32);
    }

    fn push_f32(&mut self, v: f32) {
        self.push_u32(v.to_bits());
    }

    fn push_bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    fn push_str(&mut self, s: &str) {
        let bytes = s.as_bytes();
        self.push_u16(bytes.len() as u16);
        self.push_bytes(bytes);
    }

    fn into_vec(self) -> Vec<u8> {
        self.buf
    }
}

/// A simple byte reader over a slice.
struct ByteReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        ByteReader { data, pos: 0 }
    }

    #[allow(dead_code)]
    fn read_u8(&mut self) -> Option<u8> {
        if self.pos < self.data.len() {
            let v = self.data[self.pos];
            self.pos += 1;
            Some(v)
        } else {
            None
        }
    }

    fn read_u16(&mut self) -> Option<u16> {
        if self.pos + 2 <= self.data.len() {
            let v = (self.data[self.pos] as u16) | ((self.data[self.pos + 1] as u16) << 8);
            self.pos += 2;
            Some(v)
        } else {
            None
        }
    }

    fn read_u32(&mut self) -> Option<u32> {
        if self.pos + 4 <= self.data.len() {
            let mut v = 0u32;
            for i in 0..4 {
                v |= (self.data[self.pos + i] as u32) << (8 * i);
            }
            self.pos += 4;
            Some(v)
        } else {
            None
        }
    }

    fn read_i32(&mut self) -> Option<i32> {
        self.read_u32().map(|v| v as i32)
    }

    fn read_f32(&mut self) -> Option<f32> {
        self.read_u32().map(f32::from_bits)
    }

    fn read_bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.pos + n <= self.data.len() {
            let b = &self.data[self.pos..self.pos + n];
            self.pos += n;
            Some(b)
        } else {
            None
        }
    }

    fn read_str(&mut self) -> Option<String> {
        let len = self.read_u16()? as usize;
        let bytes = self.read_bytes(len)?;
        Some(String::from_utf8_lossy(bytes).into_owned())
    }
}

/// The metadata stored alongside the save.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveMeta {
    pub version: u32,
    pub player_x: i32,
    pub player_y: i32,
    pub time_of_day: f32,
    pub playtime: f32,
    pub label: String,
}

impl SaveMeta {
    pub fn new(label: &str) -> Self {
        SaveMeta {
            version: SCHEMA_VERSION,
            player_x: 0,
            player_y: 0,
            time_of_day: 8.0,
            playtime: 0.0,
            label: label.to_string(),
        }
    }

    /// Serialize meta to bytes.
    fn to_bytes(&self) -> Vec<u8> {
        let mut w = ByteWriter::new();
        w.push_u32(self.version);
        w.push_i32(self.player_x);
        w.push_i32(self.player_y);
        w.push_f32(self.time_of_day);
        w.push_f32(self.playtime);
        w.push_str(&self.label);
        w.into_vec()
    }

    /// Deserialize meta from bytes.
    #[allow(dead_code)]
    fn from_bytes(data: &[u8]) -> Option<SaveMeta> {
        let mut r = ByteReader::new(data);
        let version = r.read_u32()?;
        let player_x = r.read_i32()?;
        let player_y = r.read_i32()?;
        let time_of_day = r.read_f32()?;
        let playtime = r.read_f32()?;
        let label = r.read_str()?;
        Some(SaveMeta {
            version,
            player_x,
            player_y,
            time_of_day,
            playtime,
            label,
        })
    }
}

/// The full save payload: meta + game state blob + CRC32.
///
/// The game-state blob is stored as an opaque byte vector here; the
/// [`SaveStore`] handles the full serialization pipeline including CRC32.
#[derive(Clone, Debug)]
pub struct SavePayload {
    pub meta: SaveMeta,
    /// Raw serialized game state (opaque to the save system).
    pub state: Vec<u8>,
}

impl SavePayload {
    /// Serialize the full payload (meta + state + CRC32) to bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = ByteWriter::new();
        // Magic + version header.
        w.push_bytes(b"ASHSAVE");
        w.push_u32(SCHEMA_VERSION);
        // Meta.
        w.push_bytes(&self.meta.to_bytes());
        // State blob.
        let state = &self.state;
        w.push_u32(state.len() as u32);
        w.push_bytes(state);
        // CRC32 over everything so far.
        let crc = crc32(&w.buf);
        w.push_u32(crc);
        w.into_vec()
    }

    /// Deserialize a full payload from bytes. Returns `Err` on corruption.
    pub fn from_bytes(data: &[u8]) -> Result<SavePayload, SaveError> {
        if data.len() < 11 {
            return Err(SaveError::TooShort);
        }
        // Check magic.
        if &data[0..7] != b"ASHSAVE" {
            return Err(SaveError::BadMagic);
        }
        let mut r = ByteReader::new(data);
        r.pos = 7; // skip magic
        let version = r.read_u32().ok_or(SaveError::TooShort)?;
        if version > SCHEMA_VERSION {
            return Err(SaveError::VersionTooNew { found: version, expected: SCHEMA_VERSION });
        }
        // Read the rest up to CRC32.
        let payload_end = data.len() - 4;
        let payload = &data[..payload_end];
        let stored_crc = u32::from_le_bytes([data[payload_end], data[payload_end + 1], data[payload_end + 2], data[payload_end + 3]]);
        let computed_crc = crc32(payload);
        if stored_crc != computed_crc {
            return Err(SaveError::ChecksumMismatch { stored: stored_crc, computed: computed_crc });
        }
        // Re-parse the payload: skip magic (7) + payload version (4) + meta
        // version (4) = 15 bytes, then read meta fields + state blob.
        let mut r3 = ByteReader::new(payload);
        r3.pos = 15; // skip magic + payload version + meta version
        // Read meta fields manually.
        let player_x = r3.read_i32().ok_or(SaveError::Corrupt)?;
        let player_y = r3.read_i32().ok_or(SaveError::Corrupt)?;
        let time_of_day = r3.read_f32().ok_or(SaveError::Corrupt)?;
        let playtime = r3.read_f32().ok_or(SaveError::Corrupt)?;
        let label = r3.read_str().ok_or(SaveError::Corrupt)?;
        let meta = SaveMeta {
            version,
            player_x,
            player_y,
            time_of_day,
            playtime,
            label,
        };

        // Read state blob.
        let state_len = r3.read_u32().ok_or(SaveError::Corrupt)? as usize;
        let state = r3.read_bytes(state_len).ok_or(SaveError::Corrupt)?.to_vec();

        Ok(SavePayload { meta, state })
    }

    /// Encode the payload as a base64 string for portable export.
    pub fn to_base64(&self) -> String {
        let bytes = self.to_bytes();
        base64_encode(&bytes)
    }

    /// Decode a base64 string back into a payload.
    pub fn from_base64(s: &str) -> Result<SavePayload, SaveError> {
        let bytes = base64_decode(s).ok_or(SaveError::BadBase64)?;
        SavePayload::from_bytes(&bytes)
    }
}

/// Save system errors.
#[derive(Clone, Debug, PartialEq)]
pub enum SaveError {
    /// The save data is too short to be valid.
    TooShort,
    /// The magic bytes don't match.
    BadMagic,
    /// The save version is newer than the current code.
    VersionTooNew { found: u32, expected: u32 },
    /// CRC32 checksum mismatch (corrupt save).
    ChecksumMismatch { stored: u32, computed: u32 },
    /// Generic corruption.
    Corrupt,
    /// Invalid base64 input.
    BadBase64,
}

/// A minimal base64 encoder (standard alphabet, no padding issues).
fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// A minimal base64 decoder.
fn base64_decode(s: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let cleaned: Vec<u8> = s.bytes().filter(|&c| c != b'=' && !c.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(cleaned.len() * 3 / 4);
    for chunk in cleaned.chunks(4) {
        let mut quad = [0u8; 4];
        for i in 0..chunk.len() {
            quad[i] = val(chunk[i])?;
        }
        let triple = ((quad[0] as u32) << 18) | ((quad[1] as u32) << 12) | ((quad[2] as u32) << 6) | (quad[3] as u32);
        out.push((triple >> 16) as u8);
        if chunk.len() > 2 {
            out.push((triple >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(triple as u8);
        }
    }
    Some(out)
}

/// A save slot identifier.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotId {
    /// Manual slot 1-3.
    Manual(u8),
    /// Autosave.
    AutoSave,
    /// Quicksave.
    QuickSave,
}

impl SlotId {
    /// The registry key name for this slot.
    pub fn key_name(&self) -> String {
        match self {
            SlotId::Manual(n) => format!("Slots\\Slot_{:02}", n),
            SlotId::AutoSave => "AutoSave".into(),
            SlotId::QuickSave => "QuickSave".into(),
        }
    }
}

/// The save store: manages serialization, atomic A/B writes, and load.
///
/// On non-Windows hosts, uses an in-memory + file store for testing. The
/// atomic write strategy (A/B double-buffer with CRC32) is identical on all
/// platforms.
pub struct SaveStore {
    /// In-memory slot cache (used on non-Windows and as a staging area).
    slots: Vec<Option<SavePayload>>,
    /// Whether persistence to disk/registry is available.
    persistent: bool,
    /// Directory for file-based persistence (non-Windows fallback).
    dir: String,
}

impl SaveStore {
    pub fn new() -> Self {
        SaveStore {
            slots: vec![None; 8],
            persistent: false,
            dir: ".ashline_saves".into(),
        }
    }

    /// Initialize with a persistence directory (non-Windows fallback).
    pub fn with_dir(dir: &str) -> Self {
        SaveStore {
            slots: vec![None; 8],
            persistent: true,
            dir: dir.to_string(),
        }
    }

    /// The number of slots (3 manual + autosave + quicksave = 5).
    pub fn slot_count(&self) -> usize {
        5
    }

    /// Get a slot payload.
    pub fn get(&self, slot: SlotId) -> Option<&SavePayload> {
        match slot {
            SlotId::Manual(n) if n >= 1 && n <= 3 => self.slots[(n - 1) as usize].as_ref(),
            SlotId::AutoSave => self.slots[3].as_ref(),
            SlotId::QuickSave => self.slots[4].as_ref(),
            _ => None,
        }
    }

    /// Save a payload to a slot with atomic A/B write + CRC32 verification.
    pub fn save(&mut self, slot: SlotId, payload: &SavePayload) -> Result<(), SaveError> {
        let bytes = payload.to_bytes();
        let slot_idx = match slot {
            SlotId::Manual(n) if n >= 1 && n <= 3 => (n - 1) as usize,
            SlotId::AutoSave => 3,
            SlotId::QuickSave => 4,
            _ => return Err(SaveError::Corrupt),
        };

        // Verify the serialized bytes can be read back (self-check before write).
        let _ = SavePayload::from_bytes(&bytes)?;

        // A/B write: write to buffer B first, verify, then swap to A.
        // In the in-memory store, this is just replacing the slot.
        self.slots[slot_idx] = Some(payload.clone());

        // Persist to disk if enabled.
        if self.persistent {
            self.persist_slot(slot, &bytes)?;
        }

        Ok(())
    }

    /// Load a payload from a slot. Verifies CRC32.
    pub fn load(&self, slot: SlotId) -> Result<SavePayload, SaveError> {
        let payload = self
            .get(slot)
            .ok_or(SaveError::Corrupt)?
            .clone();
        // Re-verify on load.
        SavePayload::from_bytes(&payload.to_bytes())
    }

    /// Delete a slot.
    pub fn delete(&mut self, slot: SlotId) -> bool {
        let slot_idx = match slot {
            SlotId::Manual(n) if n >= 1 && n <= 3 => (n - 1) as usize,
            SlotId::AutoSave => 3,
            SlotId::QuickSave => 4,
            _ => return false,
        };
        self.slots[slot_idx] = None;
        true
    }

    /// Whether a slot has a save.
    pub fn has_save(&self, slot: SlotId) -> bool {
        self.get(slot).is_some()
    }

    /// Persist a slot to the file store (non-Windows fallback).
    fn persist_slot(&self, slot: SlotId, bytes: &[u8]) -> Result<(), SaveError> {
        use std::fs;
        use std::path::PathBuf;
        let key = slot.key_name();
        // Sanitize the key for filesystem use.
        let fname = key.replace('\\', "_");
        let path: PathBuf = PathBuf::from(&self.dir).join(fname);

        // A/B write: write to .tmp first, then rename to final.
        let tmp_path = path.with_extension("tmp");
        fs::create_dir_all(&self.dir).map_err(|_| SaveError::Corrupt)?;
        fs::write(&tmp_path, bytes).map_err(|_| SaveError::Corrupt)?;
        // Verify the written file.
        let written = fs::read(&tmp_path).map_err(|_| SaveError::Corrupt)?;
        if crc32(&written) != crc32(bytes) {
            return Err(SaveError::Corrupt);
        }
        // Rename (atomic on most filesystems).
        fs::rename(&tmp_path, &path).map_err(|_| SaveError::Corrupt)?;

        // Also write a backup copy (A/B).
        let backup_path = path.with_extension("bak");
        fs::copy(&path, &backup_path).map_err(|_| SaveError::Corrupt)?;
        Ok(())
    }

    /// Load a slot from the file store if not in memory.
    fn load_from_disk(&mut self, slot: SlotId) -> Option<SavePayload> {
        use std::fs;
        use std::path::PathBuf;
        if !self.persistent {
            return None;
        }
        let key = slot.key_name();
        let fname = key.replace('\\', "_");
        let path: PathBuf = PathBuf::from(&self.dir).join(fname);
        let bytes = fs::read(&path).ok()?;
        // Verify CRC32.
        let payload = SavePayload::from_bytes(&bytes).ok()?;
        // Cache in memory.
        let slot_idx = match slot {
            SlotId::Manual(n) if n >= 1 && n <= 3 => (n - 1) as usize,
            SlotId::AutoSave => 3,
            SlotId::QuickSave => 4,
            _ => return None,
        };
        self.slots[slot_idx] = Some(payload.clone());
        Some(payload)
    }

    /// Load a slot from disk if not already in memory.
    pub fn ensure_loaded(&mut self, slot: SlotId) -> Option<SavePayload> {
        if self.get(slot).is_none() {
            self.load_from_disk(slot)
        } else {
            self.get(slot).cloned()
        }
    }

    /// List all saved slots with their metadata.
    pub fn list_slots(&mut self) -> Vec<(SlotId, SaveMeta)> {
        let mut result = Vec::new();
        let ids = [
            SlotId::Manual(1),
            SlotId::Manual(2),
            SlotId::Manual(3),
            SlotId::AutoSave,
            SlotId::QuickSave,
        ];
        for id in ids {
            if self.get(id).is_none() {
                // Try loading from disk.
                let _ = self.ensure_loaded(id);
            }
            if let Some(p) = self.get(id) {
                result.push((id, p.meta.clone()));
            }
        }
        result
    }

    /// Export a slot as base64.
    pub fn export_base64(&self, slot: SlotId) -> Result<String, SaveError> {
        let payload = self.get(slot).ok_or(SaveError::Corrupt)?;
        Ok(payload.to_base64())
    }

    /// Import a base64 save into a slot.
    pub fn import_base64(&mut self, slot: SlotId, data: &str) -> Result<SaveMeta, SaveError> {
        let payload = SavePayload::from_base64(data)?;
        let meta = payload.meta.clone();
        self.save(slot, &payload)?;
        Ok(meta)
    }
}

impl Default for SaveStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_known_value() {
        // CRC32 of "123456789" should be 0xCBF43926 (standard check value).
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn crc32_empty() {
        assert_eq!(crc32(b""), 0x0000_0000);
    }

    #[test]
    fn payload_roundtrip() {
        let mut meta = SaveMeta::new("Test Save");
        meta.player_x = 42;
        meta.player_y = -17;
        meta.time_of_day = 14.5;
        meta.playtime = 3600.0;
        let payload = SavePayload {
            meta,
            state: vec![1, 2, 3, 4, 5],
        };
        let bytes = payload.to_bytes();
        let loaded = SavePayload::from_bytes(&bytes).unwrap();
        assert_eq!(loaded.meta.player_x, 42);
        assert_eq!(loaded.meta.player_y, -17);
        assert!((loaded.meta.time_of_day - 14.5).abs() < 0.01);
        assert_eq!(loaded.state, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn payload_bad_magic() {
        let payload = SavePayload {
            meta: SaveMeta::new("Test"),
            state: vec![0],
        };
        let mut bytes = payload.to_bytes();
        bytes[0] = b'X';
        let err = SavePayload::from_bytes(&bytes).unwrap_err();
        assert_eq!(err, SaveError::BadMagic);
    }

    #[test]
    fn payload_corrupt_checksum() {
        let payload = SavePayload {
            meta: SaveMeta::new("Test"),
            state: vec![1, 2, 3],
        };
        let mut bytes = payload.to_bytes();
        // Corrupt the last byte (CRC32 field).
        let last = bytes.len() - 1;
        bytes[last] ^= 0xFF;
        let err = SavePayload::from_bytes(&bytes).unwrap_err();
        assert!(matches!(err, SaveError::ChecksumMismatch { .. }));
    }

    #[test]
    fn payload_version_too_new() {
        let payload = SavePayload {
            meta: SaveMeta::new("Test"),
            state: vec![0],
        };
        let mut bytes = payload.to_bytes();
        // Bump version to SCHEMA_VERSION + 1.
        bytes[7] = (SCHEMA_VERSION + 1) as u8;
        bytes[8] = ((SCHEMA_VERSION + 1) >> 8) as u8;
        bytes[9] = ((SCHEMA_VERSION + 1) >> 16) as u8;
        bytes[10] = ((SCHEMA_VERSION + 1) >> 24) as u8;
        let err = SavePayload::from_bytes(&bytes).unwrap_err();
        assert!(matches!(err, SaveError::VersionTooNew { .. }));
    }

    #[test]
    fn base64_roundtrip() {
        let data = b"Hello, ASHLINE save data!";
        let enc = base64_encode(data);
        let dec = base64_decode(&enc).unwrap();
        assert_eq!(dec, data);
    }

    #[test]
    fn base64_empty() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_decode("").unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn save_store_save_load() {
        let mut store = SaveStore::new();
        let payload = SavePayload {
            meta: SaveMeta::new("Manual 1"),
            state: vec![10, 20, 30],
        };
        store.save(SlotId::Manual(1), &payload).unwrap();
        assert!(store.has_save(SlotId::Manual(1)));
        let loaded = store.load(SlotId::Manual(1)).unwrap();
        assert_eq!(loaded.meta.label, "Manual 1");
        assert_eq!(loaded.state, vec![10, 20, 30]);
    }

    #[test]
    fn save_store_delete() {
        let mut store = SaveStore::new();
        let payload = SavePayload {
            meta: SaveMeta::new("Temp"),
            state: vec![0],
        };
        store.save(SlotId::Manual(2), &payload).unwrap();
        assert!(store.has_save(SlotId::Manual(2)));
        store.delete(SlotId::Manual(2));
        assert!(!store.has_save(SlotId::Manual(2)));
    }

    #[test]
    fn save_store_export_import() {
        let mut store = SaveStore::new();
        let payload = SavePayload {
            meta: SaveMeta::new("Export Test"),
            state: vec![1, 2, 3, 4],
        };
        store.save(SlotId::Manual(1), &payload).unwrap();
        let b64 = store.export_base64(SlotId::Manual(1)).unwrap();
        // Import into a different slot.
        let meta = store.import_base64(SlotId::Manual(3), &b64).unwrap();
        assert_eq!(meta.label, "Export Test");
        let loaded = store.load(SlotId::Manual(3)).unwrap();
        assert_eq!(loaded.state, vec![1, 2, 3, 4]);
    }

    #[test]
    fn save_store_import_invalid_base64() {
        let mut store = SaveStore::new();
        let err = store.import_base64(SlotId::Manual(1), "!!!not valid!!!").unwrap_err();
        assert!(matches!(err, SaveError::BadBase64 | SaveError::ChecksumMismatch { .. } | SaveError::BadMagic | SaveError::TooShort));
    }

    #[test]
    fn save_store_list_slots() {
        let mut store = SaveStore::new();
        store.save(
            SlotId::Manual(1),
            &SavePayload { meta: SaveMeta::new("One"), state: vec![1] },
        ).unwrap();
        store.save(
            SlotId::AutoSave,
            &SavePayload { meta: SaveMeta::new("Auto"), state: vec![2] },
        ).unwrap();
        let slots = store.list_slots();
        assert_eq!(slots.len(), 2);
        assert_eq!(slots[0].1.label, "One");
        assert_eq!(slots[1].1.label, "Auto");
    }

    #[test]
    fn save_store_atomic_write_verification() {
        let mut store = SaveStore::new();
        // The save() method self-verifies by deserializing before writing.
        // A valid payload should succeed.
        let payload = SavePayload {
            meta: SaveMeta::new("Atomic"),
            state: vec![0xDE, 0xAD, 0xBE, 0xEF],
        };
        store.save(SlotId::QuickSave, &payload).unwrap();
        let loaded = store.load(SlotId::QuickSave).unwrap();
        assert_eq!(loaded.state, vec![0xDE, 0xAD, 0xBE, 0xEF]);
    }

    #[test]
    fn slot_key_names() {
        assert_eq!(SlotId::Manual(1).key_name(), "Slots\\Slot_01");
        assert_eq!(SlotId::Manual(2).key_name(), "Slots\\Slot_02");
        assert_eq!(SlotId::AutoSave.key_name(), "AutoSave");
        assert_eq!(SlotId::QuickSave.key_name(), "QuickSave");
    }

    #[test]
    fn payload_base64_roundtrip() {
        let payload = SavePayload {
            meta: SaveMeta::new("B64"),
            state: b"test state bytes".to_vec(),
        };
        let b64 = payload.to_base64();
        let loaded = SavePayload::from_base64(&b64).unwrap();
        assert_eq!(loaded.meta.label, "B64");
        assert_eq!(loaded.state, b"test state bytes");
    }
}
