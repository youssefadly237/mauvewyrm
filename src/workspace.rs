//! Application state shared across the shell and panels.

use crate::k;
use crate::k::k681::planar::set_slot_color;
use crate::k::k681::protocol::{LED_SENSITIVITY_OFFSET, LED_TAP_DEFAULT};
use crate::m;

/// Pause after the last LED-block edit before the debounced write flushes.
pub(crate) const LED_WRITE_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(350);

pub(crate) struct DebouncedWrites {
    pub(crate) led_block: Option<Vec<u8>>,
    pub(crate) fx_table: Option<Vec<u8>>,
    pub(crate) led_before: Option<Vec<u8>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeviceKind {
    K681,
    M725,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeviceTab {
    Preview,
    Mapping,
    Macros,
    Rgb,
    Effects,
    Music,
    Settings,
}

impl DeviceKind {
    pub(crate) fn model_name(self) -> &'static str {
        match self {
            DeviceKind::K681 => k::k681::MODEL,
            DeviceKind::M725 => m::m725::MODEL,
        }
    }

    pub(crate) fn tabs(self) -> &'static [DeviceTab] {
        match self {
            DeviceKind::K681 => &[
                DeviceTab::Preview,
                DeviceTab::Mapping,
                DeviceTab::Macros,
                DeviceTab::Rgb,
                DeviceTab::Effects,
                DeviceTab::Music,
                DeviceTab::Settings,
            ],
            DeviceKind::M725 => &[
                DeviceTab::Preview,
                DeviceTab::Mapping,
                DeviceTab::Macros,
                DeviceTab::Settings,
            ],
        }
    }
}

impl DeviceTab {
    pub(crate) fn label(self) -> &'static str {
        match self {
            DeviceTab::Preview => "Preview",
            DeviceTab::Mapping => "Mapping",
            DeviceTab::Macros => "Macros",
            DeviceTab::Rgb => "RGB",
            DeviceTab::Effects => "Effects",
            DeviceTab::Music => "Music",
            DeviceTab::Settings => "Settings",
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Profile {
    pub(crate) name: String,
    pub(crate) device: String,
    #[serde(default)]
    pub(crate) led: Vec<u8>,
    #[serde(default)]
    pub(crate) matrix: Vec<u8>,
    #[serde(default)]
    pub(crate) rgb: Vec<u8>,
    #[serde(default)]
    pub(crate) color_groups: Vec<u8>,
    #[serde(default)]
    pub(crate) macro_blob: Vec<u8>,
}

/// Persisted app preferences (music + UI), auto-saved on change.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct AppState {
    pub(crate) music_mode: u8,
    pub(crate) music_gain_index: u8,
    pub(crate) music_smoothness: u8,
    pub(crate) music_color: [u8; 3],
    pub(crate) music_colorful: bool,
    pub(crate) music_sink: Option<String>,
    pub(crate) sidebar_open: bool,
    pub(crate) active_device: String,
    pub(crate) active_tab: String,
    pub(crate) selected_profile: Option<usize>,
}

pub(crate) struct Workspace {
    pub(crate) active_device: DeviceKind,
    pub(crate) active_tab: DeviceTab,
    pub(crate) sidebar_open: bool,
    pub(crate) profiles: Vec<Profile>,
    pub(crate) selected_profile: Option<usize>,
    pub(crate) profile_renaming: Option<usize>,
    pub(crate) profile_rename_seq: u64,
    pub(crate) status: String,
    pub(crate) music_mode: u8,
    pub(crate) music_gain_index: u8,
    pub(crate) music_smoothness: u8,
    pub(crate) music_color: [u8; 3],
    pub(crate) music_colorful: bool,
    pub(crate) music_sink: Option<String>,
    pub(crate) music_sink_open: bool,
    pub(crate) music_sink_closed_at: Option<std::time::Instant>,
    pub(crate) sink_toggle_bounds:
        std::rc::Rc<std::cell::RefCell<Option<gpui::Bounds<gpui::Pixels>>>>,
    pub(crate) music_streamer: Option<k::k681::music::streamer::MusicStreamer>,
    pub(crate) music_preview: Option<[u8; k::k681::protocol::MUSIC_FRAME_LEN]>,
    pub(crate) music_levels: [u16; k::k681::music::BAND_COUNT],
    pub(crate) preview_tick: u64,
    pub(crate) preview_presses: Vec<(u8, u64)>,
    pub(crate) preview_sim: k::k681::effects_sim::Sim,
    /// Last Preview advance instant (wall-clock pacing).
    pub(crate) preview_last: Option<std::time::Instant>,
    pub(crate) rgb_body: Option<Vec<u8>>,
    pub(crate) rgb_selected: Option<u8>,
    pub(crate) rgb_edit: [u8; 3],
    pub(crate) led_backup: Option<Vec<u8>>,
    pub(crate) custom_active: bool,
    pub(crate) rgb_dirty: [bool; 126],
    /// Color body as last read from / written to the device, for
    /// deciding whether a working-copy edit actually differs.
    pub(crate) rgb_device_body: Option<Vec<u8>>,
    pub(crate) led_block: Option<Vec<u8>>,
    pub(crate) device_name: Option<String>,
    pub(crate) led_pending: bool,
    pub(crate) fx_rgb_pending: bool,
    pub(crate) tap_last_value: u8,
    pub(crate) led_last_edit: Option<std::time::Instant>,
    pub(crate) fx_rgb_table: Option<Vec<u8>>,
    pub(crate) matrix_body: Option<Vec<u8>>,
    pub(crate) matrix_device: Option<Vec<u8>>,
    pub(crate) mapping_layer: u8,
    pub(crate) mapping_selected: Option<u8>,
    pub(crate) macro_device_blob: Option<Vec<u8>>,
    pub(crate) macros: Option<Vec<k::k681::macros::MacroDef>>,
    pub(crate) macro_selected: Option<usize>,
    pub(crate) macro_renaming: Option<usize>,
    pub(crate) macro_rename_seq: u64,
    saved_state_snapshot: Option<AppState>,
    pub(crate) window_handle: Option<gpui::AnyWindowHandle>,
    pub(crate) window_visible: bool,
    pub(crate) quit_requested: bool,
}

impl Workspace {
    pub(crate) fn new() -> Self {
        let profiles = Self::load_profiles();
        let selected_profile = if profiles.is_empty() { None } else { Some(0) };
        let mut workspace = Self {
            active_device: DeviceKind::K681,
            active_tab: DeviceTab::Preview,
            sidebar_open: true,
            profiles,
            selected_profile,
            profile_renaming: None,
            profile_rename_seq: 0,
            saved_state_snapshot: None,
            status: "Idle".to_string(),
            music_mode: 0,
            music_gain_index: k::k681::music::GAIN_DEFAULT_INDEX,
            music_smoothness: k::k681::music::SMOOTHNESS_DEFAULT,
            music_color: [0, 255, 0],
            music_colorful: true,
            music_sink: None,
            music_sink_open: false,
            music_sink_closed_at: None,
            sink_toggle_bounds: std::rc::Rc::new(std::cell::RefCell::new(None)),
            music_streamer: None,
            music_preview: None,
            music_levels: [0; k::k681::music::BAND_COUNT],
            preview_tick: 0,
            preview_presses: Vec::new(),
            preview_sim: k::k681::effects_sim::Sim::new(),
            preview_last: None,
            rgb_body: None,
            rgb_selected: None,
            rgb_edit: [255, 0, 0],
            led_backup: None,
            custom_active: false,
            rgb_dirty: [false; 126],
            rgb_device_body: None,
            led_block: None,
            fx_rgb_pending: false,
            tap_last_value: LED_TAP_DEFAULT,
            device_name: None,
            led_pending: false,
            matrix_body: None,
            matrix_device: None,
            mapping_layer: 0,
            mapping_selected: None,
            macro_device_blob: None,
            macros: None,
            macro_selected: None,
            macro_renaming: None,
            macro_rename_seq: 0,
            led_last_edit: None,
            fx_rgb_table: None,
            window_handle: None,
            window_visible: true,
            quit_requested: false,
        };
        if let Some(state) = Self::load_state() {
            workspace.apply_state(state);
        }
        workspace.saved_state_snapshot = Some(workspace.state_snapshot());
        workspace
    }

    fn config_dir() -> std::path::PathBuf {
        let base = std::env::var("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                std::path::PathBuf::from(home).join(".config")
            });
        base.join("mauvewyrm")
    }

    fn profiles_path() -> std::path::PathBuf {
        Self::config_dir().join("profiles.json")
    }

    fn state_path() -> std::path::PathBuf {
        Self::config_dir().join("state.json")
    }

    fn load_state() -> Option<AppState> {
        std::fs::read_to_string(Self::state_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    /// Persist music/UI preferences. Called on changes; the file is
    /// small, so writes stay synchronous and simple. No-ops when the
    /// persisted fields are unchanged since the last write.
    pub(crate) fn save_state(&mut self) {
        let snapshot = self.state_snapshot();
        if self.saved_state_snapshot.as_ref() == Some(&snapshot) {
            return;
        }
        let path = Self::state_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&snapshot)
            && std::fs::write(path, json).is_ok()
        {
            self.saved_state_snapshot = Some(snapshot);
        }
    }

    fn state_snapshot(&self) -> AppState {
        AppState {
            music_mode: self.music_mode,
            music_gain_index: self.music_gain_index,
            music_smoothness: self.music_smoothness,
            music_color: self.music_color,
            music_colorful: self.music_colorful,
            music_sink: self.music_sink.clone(),
            sidebar_open: self.sidebar_open,
            active_device: self.active_device.model_name().to_string(),
            active_tab: self.active_tab.label().to_string(),
            selected_profile: self.selected_profile,
        }
    }

    fn apply_state(&mut self, state: AppState) {
        self.music_mode = state
            .music_mode
            .min((k::k681::music::engine::MODE_NAMES.len() - 1) as u8);
        self.music_gain_index = state.music_gain_index.min(k::k681::music::GAIN_MAX_INDEX);
        self.music_smoothness = state.music_smoothness.clamp(
            k::k681::music::SMOOTHNESS_MIN,
            k::k681::music::SMOOTHNESS_MAX,
        );
        self.music_color = state.music_color;
        self.music_colorful = state.music_colorful;
        self.music_sink = state.music_sink;
        let sink_stale = self.music_sink.as_ref().is_some_and(|sink| {
            let sinks = k::k681::music::list_output_sinks();
            !sinks.is_empty() && !sinks.iter().any(|s| s.name == *sink)
        });
        if sink_stale {
            self.music_sink = None;
        }
        self.sidebar_open = state.sidebar_open;
        if state.active_device == DeviceKind::M725.model_name() {
            self.active_device = DeviceKind::M725;
        }
        self.active_tab = DeviceKind::K681
            .tabs()
            .iter()
            .chain(DeviceKind::M725.tabs())
            .find(|t| t.label() == state.active_tab)
            .copied()
            .unwrap_or(DeviceTab::Preview);
        if !self.active_device.tabs().contains(&self.active_tab) {
            self.active_tab = DeviceTab::Preview;
        }
        self.selected_profile = state.selected_profile;
        self.ensure_selected_profile();
    }

    pub(crate) fn ensure_selected_profile(&mut self) {
        let device = self.active_device.model_name();
        let ok = self
            .selected_profile
            .is_some_and(|i| self.profiles.get(i).is_some_and(|p| p.device == device));
        if !ok {
            self.selected_profile = self.profiles.iter().position(|p| p.device == device);
        }
    }

    fn load_profiles() -> Vec<Profile> {
        std::fs::read_to_string(Self::profiles_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| {
                vec![Profile {
                    name: "Default".to_string(),
                    device: DeviceKind::K681.model_name().to_string(),
                    led: Vec::new(),
                    matrix: Vec::new(),
                    rgb: Vec::new(),
                    color_groups: Vec::new(),
                    macro_blob: Vec::new(),
                }]
            })
    }

    pub(crate) fn save_profiles(&self) {
        let path = Self::profiles_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.profiles) {
            let _ = std::fs::write(path, json);
        }
    }

    fn music_config(&self) -> k::k681::music::streamer::StreamConfig {
        k::k681::music::streamer::StreamConfig {
            mode: self.music_mode,
            base_color: self.music_color,
            colorful: self.music_colorful,
            gain_index: self.music_gain_index,
            smoothness: self.music_smoothness,
            sink: self.music_sink.clone(),
        }
    }

    pub(crate) fn fail(&mut self, error: impl std::fmt::Display) {
        self.status = format!("Error: {error}");
    }

    pub(crate) fn fail_with(&mut self, context: &str, error: impl std::fmt::Display) {
        self.status = format!("{context}: {error}");
    }

    pub(crate) fn start_music(&mut self) {
        if self.music_streamer.is_some() {
            return;
        }
        match k::k681::music::streamer::MusicStreamer::start(self.music_config()) {
            Ok(streamer) => {
                self.music_streamer = Some(streamer);
                self.status = "Music streaming".to_string();
            }
            Err(e) => {
                self.fail_with("Music error", e);
            }
        }
    }

    pub(crate) fn stop_music(&mut self) {
        if let Some(streamer) = self.music_streamer.take() {
            streamer.stop();
            self.music_preview = None;
            self.music_levels = [0; k::k681::music::BAND_COUNT];
            self.status = "Music stopped".to_string();
        }
    }

    pub(crate) fn schedule_led_write(&mut self) {
        self.led_pending = true;
        self.led_last_edit = Some(std::time::Instant::now());
    }

    pub(crate) fn schedule_fx_rgb_write(&mut self) {
        self.fx_rgb_pending = true;
        self.led_last_edit = Some(std::time::Instant::now());
    }

    /// Advance the Preview effect simulation by wall-clock elapsed
    /// time and notify when the Preview tab should redraw.
    pub(crate) fn advance_preview(&mut self, cx: &mut gpui::Context<Self>) {
        self.preview_tick = self.preview_tick.wrapping_add(1);
        if self.active_tab != DeviceTab::Preview {
            return;
        }
        let presses = std::mem::take(&mut self.preview_presses);
        let notify = !presses.is_empty()
            || self
                .led_block
                .as_deref()
                .is_some_and(k::k681::effects_sim::animates);
        if let Some(block) = self.led_block.clone() {
            let now = std::time::Instant::now();
            let elapsed_ms = self
                .preview_last
                .map(|t| t.elapsed().as_millis() as u32)
                .unwrap_or(62)
                .min(500);
            self.preview_last = Some(now);
            self.preview_sim.advance(
                &block,
                self.fx_rgb_table
                    .as_deref()
                    .unwrap_or(&k::k681::transport::FACTORY_RGB),
                elapsed_ms,
                &presses,
            );
        }
        if notify && self.music_preview.is_none() {
            cx.notify();
        }
    }

    pub(crate) fn take_debounced_writes(&mut self) -> Option<DebouncedWrites> {
        if !(self.led_pending || self.fx_rgb_pending) {
            return None;
        }
        if !self
            .led_last_edit
            .is_some_and(|t| t.elapsed() >= LED_WRITE_DEBOUNCE)
        {
            return None;
        }
        let led_pending = self.led_pending;
        let fx_pending = self.fx_rgb_pending;
        self.led_pending = false;
        self.fx_rgb_pending = false;
        let mut writes = DebouncedWrites {
            led_block: None,
            fx_table: None,
            led_before: None,
        };
        if fx_pending {
            writes.fx_table = self.fx_rgb_table.clone();
            if let Some(mut block) = self.led_block.clone()
                && let Some(id) = k::k681::protocol::led_effect_id(&block)
                && let Some(mut params) = k::k681::protocol::led_params(&block, id)
                && params.color != 0
            {
                params.color = 0;
                k::k681::protocol::set_led_params(&mut block, id, params);
                writes.led_before = self.led_block.clone();
                writes.led_block = Some(block);
            }
        }
        if writes.led_block.is_none() && led_pending {
            writes.led_block = self.led_block.clone();
        }
        (writes.fx_table.is_some() || writes.led_block.is_some()).then_some(writes)
    }

    pub(crate) fn push_music_config(&self) {
        if let Some(streamer) = &self.music_streamer {
            streamer.update_config(self.music_config());
        }
    }

    pub(crate) fn music_config_changed(&mut self) {
        self.push_music_config();
        self.save_state();
    }

    /// Store a device-read LED block as the working copy, refreshing
    /// the derived Custom-active flag to match.
    pub(crate) fn set_led_block(&mut self, block: Vec<u8>) {
        self.custom_active = k::k681::protocol::led_effect_id(&block)
            == Some(k::k681::protocol::LED_EFFECT_SELF_DEFINE);
        if let Some(&sensitivity) = block.get(LED_SENSITIVITY_OFFSET)
            && sensitivity != 0
        {
            self.tap_last_value = sensitivity;
        }
        self.led_block = Some(block);
    }

    /// Edit the tap sensitivity byte, remembering any non-zero value
    /// as the one to restore when tap mode is switched back on.
    pub(crate) fn edit_tap_sensitivity(&mut self, edit: impl Fn(u8) -> u8) {
        self.edit_led_byte(LED_SENSITIVITY_OFFSET, edit);
        if let Some(&sensitivity) = self
            .led_block
            .as_deref()
            .and_then(|b| b.get(LED_SENSITIVITY_OFFSET))
            && sensitivity != 0
        {
            self.tap_last_value = sensitivity;
        }
    }

    pub(crate) fn toggle_tap(&mut self) {
        let restore = self.tap_last_value;
        self.edit_tap_sensitivity(|v| if v == 0 { restore } else { 0 });
    }

    /// Edit the current effect's parameters in the working LED block.
    pub(crate) fn edit_led_params(&mut self, edit: impl Fn(&mut k::k681::protocol::LedParams)) {
        let Some(block) = &mut self.led_block else {
            return;
        };
        let Some(id) = k::k681::protocol::led_effect_id(block) else {
            return;
        };
        if let Some(mut params) = k::k681::protocol::led_params(block, id) {
            edit(&mut params);
            k::k681::protocol::set_led_params(block, id, params);
        }
    }

    /// Byte offset of the current effect's triplet 0 in the RGB table
    /// (header record + one record per effect-list position).
    pub(crate) fn effect_rgb_record_offset(&self) -> Option<usize> {
        let id = self
            .led_block
            .as_deref()?
            .get(k::k681::protocol::LED_EFFECT_ID_OFFSET)
            .copied()?;
        let position = k::k681::protocol::LED_EFFECTS
            .iter()
            .position(|e| e.id == id)?;
        Some(k::k681::protocol::RGB_RECORD_LEN * (position + 1))
    }

    /// Working-copy matrix entry for one slot (layers concatenated).
    pub(crate) fn matrix_entry(&self, layer: u8, slot: u8) -> Option<k::k681::keymap::KeyEntry> {
        let body = self.matrix_body.as_ref()?;
        let off = layer as usize * k::k681::protocol::MATRIX_LEN + slot as usize * 4;
        let bytes = body.get(off..off + 4)?;
        Some([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    /// Set one working-copy matrix entry.
    pub(crate) fn set_matrix_entry(
        &mut self,
        layer: u8,
        slot: u8,
        entry: k::k681::keymap::KeyEntry,
    ) {
        let off = layer as usize * k::k681::protocol::MATRIX_LEN + slot as usize * 4;
        if let Some(body) = &mut self.matrix_body
            && body.len() >= off + 4
        {
            body[off..off + 4].copy_from_slice(&entry);
        }
    }

    /// After macro `idx` is removed from the list, drop working-copy
    /// assignments to it and shift higher buffer indices down by one.
    pub(crate) fn remap_after_macro_delete(&mut self, idx: usize) {
        for layer in 0..k::k681::protocol::MATRIX_LAYER_COUNT {
            for slot in 0..k::k681::protocol::MATRIX_SLOTS as u8 {
                if let Some(mut e) = self.matrix_entry(layer, slot)
                    && e[0] == 0x03
                {
                    if e[3] as usize == idx {
                        self.set_matrix_entry(layer, slot, k::k681::keymap::EMPTY_ENTRY);
                    } else if e[3] as usize > idx {
                        e[3] -= 1;
                        self.set_matrix_entry(layer, slot, e);
                    }
                }
            }
        }
    }

    /// Assign an FN-layer key (variant 0 = FN1, 1 = FN2) in layers 0-2.
    pub(crate) fn set_fn_assignment(&mut self, slot: u8, variant: u8) {
        for layer in 0..=2 {
            self.set_matrix_entry(layer, slot, k::k681::keymap::fn_entry(variant));
        }
    }

    /// Layers whose working copy differs from the device copy.
    pub(crate) fn dirty_matrix_layers(&self) -> Vec<u8> {
        (0..k::k681::protocol::MATRIX_LAYER_COUNT)
            .filter(|&layer| {
                let start = layer as usize * k::k681::protocol::MATRIX_LEN;
                match (&self.matrix_body, &self.matrix_device) {
                    (Some(w), Some(d)) => {
                        w.get(start..start + k::k681::protocol::MATRIX_LEN)
                            != d.get(start..start + k::k681::protocol::MATRIX_LEN)
                    }
                    _ => false,
                }
            })
            .collect()
    }

    /// Edit one byte of the working LED block and schedule a
    /// debounced write (flushed by the background poll loop).
    pub(crate) fn edit_led_byte(&mut self, offset: usize, edit: impl Fn(u8) -> u8) {
        let Some(block) = self.led_block.as_mut() else {
            return;
        };
        if block.len() <= offset {
            return;
        }
        let value = edit(block[offset]);
        block[offset] = value;
        self.schedule_led_write();
    }

    /// Set the RGB editor color, updating the working copy of the
    /// device body immediately and marking the slot unsaved.
    pub(crate) fn set_rgb_edit(&mut self, color: [u8; 3]) {
        self.rgb_edit = color;
        if let Some(slot) = self.rgb_selected {
            let s = slot as usize;
            let device_color = self.rgb_device_body.as_ref().and_then(|device| {
                if device.len() >= 384 && s < 126 {
                    Some([device[s], device[126 + s], device[252 + s]])
                } else {
                    None
                }
            });
            if let Some(body) = &mut self.rgb_body {
                set_slot_color(body, s, color);
            }
            // Dirty only when the edit actually differs from the device.
            self.rgb_dirty[s] = device_color.is_some_and(|d| d != color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_round_trips_through_json() {
        let profile = Profile {
            name: "Default".to_string(),
            device: "K681".to_string(),
            led: vec![0x5a, 0xa5],
            matrix: vec![1, 2, 3],
            rgb: vec![4, 5, 6],
            color_groups: vec![7, 8],
            macro_blob: vec![9],
        };
        let json = serde_json::to_string(&profile).unwrap();
        let decoded: Profile = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.name, "Default");
        assert_eq!(decoded.device, "K681");
        assert_eq!(decoded.led, vec![0x5a, 0xa5]);
        assert_eq!(decoded.matrix, vec![1, 2, 3]);
        assert_eq!(decoded.rgb, vec![4, 5, 6]);
        assert_eq!(decoded.color_groups, vec![7, 8]);
        assert_eq!(decoded.macro_blob, vec![9]);
    }
    #[test]
    fn dirty_only_when_edit_differs_from_device() {
        let mut ws = super::Workspace::new();
        let mut body = vec![0u8; 384];
        body[5] = 10;
        body[126 + 5] = 20;
        body[252 + 5] = 30;
        ws.rgb_body = Some(body.clone());
        ws.rgb_device_body = Some(body);
        ws.rgb_selected = Some(5);
        ws.set_rgb_edit([10, 20, 30]);
        assert!(!ws.rgb_dirty[5]);
        ws.set_rgb_edit([10, 20, 31]);
        assert!(ws.rgb_dirty[5]);
        ws.set_rgb_edit([10, 20, 30]);
        assert!(!ws.rgb_dirty[5]);
    }
    #[test]
    fn matrix_entry_edit_and_dirty_tracking() {
        let mut ws = Workspace::new();
        let body = vec![0u8; 2048];
        ws.matrix_body = Some(body.clone());
        ws.matrix_device = Some(body);
        assert!(ws.dirty_matrix_layers().is_empty());
        ws.set_matrix_entry(0, 60, [0x00, 0x01, 0x00, 0x06]);
        assert_eq!(ws.matrix_entry(0, 60), Some([0x00, 0x01, 0x00, 0x06]));
        assert_eq!(ws.dirty_matrix_layers(), vec![0]);
        ws.set_fn_assignment(65, 1);
        assert_eq!(ws.matrix_entry(0, 65), Some([0x0d, 0x01, 0x00, 0x00]));
        assert_eq!(ws.matrix_entry(2, 65), Some([0x0d, 0x01, 0x00, 0x00]));
        assert_eq!(ws.matrix_entry(3, 65), Some([0x00, 0x00, 0x00, 0x00]));
        assert_eq!(ws.dirty_matrix_layers(), vec![0, 1, 2]);
    }

    #[test]
    fn macro_delete_remaps_assignments() {
        let mut ws = Workspace::new();
        ws.matrix_body = Some(vec![0u8; 2048]);
        ws.set_matrix_entry(0, 60, [0x03, 1, 8, 0]);
        ws.set_matrix_entry(0, 61, [0x03, 2, 0, 2]);
        ws.set_matrix_entry(1, 60, [0x03, 4, 0, 1]);
        ws.set_matrix_entry(2, 62, [0x00, 0x00, 0x00, 0x07]);
        ws.remap_after_macro_delete(1);
        assert_eq!(ws.matrix_entry(0, 60), Some([0x03, 1, 8, 0]));
        assert_eq!(ws.matrix_entry(0, 61), Some([0x03, 2, 0, 1]));
        assert_eq!(ws.matrix_entry(1, 60), Some(k::k681::keymap::EMPTY_ENTRY));
        assert_eq!(ws.matrix_entry(2, 62), Some([0x00, 0x00, 0x00, 0x07]));
    }

    #[test]
    fn tap_last_value_remembers_custom_sensitivity() {
        let mut ws = Workspace::new();
        let mut block = vec![0u8; 128];
        block[LED_SENSITIVITY_OFFSET] = 100;
        ws.set_led_block(block);
        assert_eq!(ws.tap_last_value, 100);
        ws.toggle_tap();
        assert_eq!(
            ws.led_block.as_ref().map(|b| b[LED_SENSITIVITY_OFFSET]),
            Some(0)
        );
        ws.toggle_tap();
        assert_eq!(
            ws.led_block.as_ref().map(|b| b[LED_SENSITIVITY_OFFSET]),
            Some(100)
        );
    }

    #[test]
    fn device_tab_sets_are_distinct() {
        assert!(DeviceKind::K681.tabs().contains(&DeviceTab::Rgb));
        assert!(!DeviceKind::M725.tabs().contains(&DeviceTab::Rgb));
        assert!(DeviceKind::K681.tabs().contains(&DeviceTab::Music));
        assert!(!DeviceKind::M725.tabs().contains(&DeviceTab::Music));
    }
}
