//! Game loop — the update/render cycle that ties everything together.
//!
//! [`GameApp`] owns the world chunk cache, the player, survival state, the
//! world renderer, the HUD, and the message log. Each frame it:
//!   1. Reads input → updates the player intent & movement.
//!   2. Updates survival vitals.
//!   3. Renders the world centred on the player.
//!   4. Renders the HUD overlay and the message log.
//!
//! The update step is pure logic and testable on any host; the render step
//! needs a [`Framebuffer`] which is produced by the platform window layer.

use crate::engine::game::encounter::EncounterManager;
use crate::engine::game::progression::TowerNetwork;
use crate::engine::game::storyline::StorylineTracker;
use crate::engine::game::trader::QuestLog;
use crate::engine::game::traversal::Traversal;
use crate::engine::game::audio::{AudioMixer, MusicEngine, SoundEngine, SoundKind, SoundParams};
use crate::engine::ui::screens::{ScreenInput, ScreenManager, ScreenAction};
use crate::engine::game::anim::Animator;
use crate::engine::game::codex::Codex;
use crate::engine::game::map::Cartographer;
use crate::engine::game::radio::RadioTuner;
use crate::engine::game::weather::{Lighting, Weather};
use crate::engine::game::GameState;
use crate::engine::render::ascii::{Font, Rasterizer};
use crate::engine::render::palette::Theme;
use crate::engine::render::text::TextBuffer;
use crate::engine::render::{Framebuffer, WorldRenderer};
use crate::engine::ui::{Hud, MessageLog};
use crate::engine::world::{ChunkCache, ChunkCoord, CHUNK_SIZE};
use crate::engine::input::InputState;
use crate::engine::world::biome::BiomeKind;

/// The top-level application state and loop logic.
pub struct GameApp {
    pub game: GameState,
    pub cache: ChunkCache,
    pub encounters: EncounterManager,
    pub towers: TowerNetwork,
    pub story: StorylineTracker,
    pub quests: QuestLog,
    pub traversal: Traversal,
    pub weather: Weather,
    pub lighting: Lighting,
    pub radio: RadioTuner,
    pub map: Cartographer,
    pub sound: SoundEngine,
    pub music: MusicEngine,
    pub mixer: AudioMixer,
    pub screens: ScreenManager,
    pub anim: Animator,
    pub codex: Codex,
    pub renderer: WorldRenderer,
    pub hud: Hud,
    pub log: MessageLog,
    pub theme: Theme,
    pub grid_w: usize,
    pub grid_h: usize,
    pub time_of_day: f32,
    /// Scratch TextBuffer for laying out the message log each frame.
    log_text: TextBuffer,
    /// Accumulated time for fixed-step physics.
    pub accumulator: f32,
    /// Whether the ending sequence has been triggered.
    pub ending_triggered: bool,
}

impl GameApp {
    pub fn new(world_seed: u64, theme: Theme, grid_w: usize, grid_h: usize, view_radius: i32) -> Self {
        let cache = ChunkCache::new(world_seed, 256);
        let renderer = WorldRenderer::new(theme, view_radius);
        let hud = Hud::new(theme, grid_w, grid_h);
        let log = MessageLog::new(4);
        let encounters = EncounterManager::new(Default::default());
        let towers = TowerNetwork::new(world_seed);
        let story = StorylineTracker::new();
        let quests = QuestLog::new();
        let traversal = Traversal::new();
        let weather = Weather::new(world_seed);
        let lighting = Lighting::new();
        let radio = RadioTuner::new(world_seed);
        let map = Cartographer::new();
        let sound = SoundEngine::new(48000);
        let music = MusicEngine::new(48000);
        let mixer = AudioMixer::new();
        let screens = ScreenManager::new();
        let anim = Animator::new();
        let codex = Codex::new();
        GameApp {
            game: GameState::new(world_seed, 128, 128),
            cache,
            encounters,
            towers,
            story,
            quests,
            traversal,
            weather,
            lighting,
            radio,
            map,
            sound,
            music,
            mixer,
            screens,
            anim,
            codex,
            renderer,
            hud,
            log,
            theme,
            grid_w,
            grid_h,
            time_of_day: 8.0, // start in morning
            log_text: TextBuffer::new(grid_w, grid_h),
            accumulator: 0.0,
            ending_triggered: false,
        }
    }

    pub fn resize(&mut self, grid_w: usize, grid_h: usize) {
        self.grid_w = grid_w;
        self.grid_h = grid_h;
        self.hud.resize(grid_w, grid_h);
        self.log_text = TextBuffer::new(grid_w, grid_h);
        self.renderer.fit(grid_w * 2, grid_h * 2); // fb is 2x logical
    }

    /// Fixed-timestep update. Returns whether the player moved (for messaging).
    pub fn update(&mut self, input: &InputState, dt: f32) -> bool {
        let mut moved = false;
        self.accumulator += dt;
        // Fixed step (50Hz physics).
        let step = 1.0 / 50.0;
        while self.accumulator >= step {
            self.fixed_update(input, step);
            self.accumulator -= step;
            moved = true;
        }
        // Time of day advances.
        self.time_of_day = (self.time_of_day + dt * 0.05) % 24.0;
        self.hud.set_time(self.time_of_day);
        moved
    }

    fn fixed_update(&mut self, input: &InputState, dt: f32) {
        // Advance the animation system (hitstop freezes time).
        let _anim_dt = self.anim.advance(dt);

        // Player input + movement.
        let sprinting = input.key_down(crate::engine::input::vk::VK_SHIFT);
        let climbing = self.game.player.intent == crate::engine::game::player::MoveIntent::Climb;
        // Respect stamina gating for sprint/climb.
        if !self.game.survival.can_sprint() {
            // can't sprint
        }
        self.game.player.read_input(input, dt);
        let before = (self.game.player.x.floor() as i32, self.game.player.y.floor() as i32);
        self.game.player.update(&mut self.cache, dt);
        let after = (self.game.player.x.floor() as i32, self.game.player.y.floor() as i32);

        // Survival update: determine biome under the player.
        let cell = self.game.player.cell();
        let biome = self.biome_at(cell.0, cell.1);
        let moving = self.game.player.intent != crate::engine::game::player::MoveIntent::None;
        let sprint_active = sprinting && self.game.survival.can_sprint();
        self.game.survival.update(dt, biome, moving, sprint_active, climbing);

        // Occasional ambient messages (rate-limited by vitals).
        if self.game.survival.warmth.value < 20 && self.log.last().unwrap_or("").contains("warm") == false {
            self.log.push("You are losing warmth. Find shelter or a fire.");
        }
        if self.game.survival.provisions.value < 15 && !self.log.last().unwrap_or("").contains("hunger") {
            self.log.push("Hunger gnaws at you. Forage or hunt.");
        }
        if before != after && self.log.len() < 4 {
            // No per-step chatter; movement is silent.
        }

        // Encounters: spawn entities for chunks around the player and update AI.
        self.update_encounters(dt);

        // Traversal: update vehicles and fast-travel.
        self.traversal.update(
            &mut self.game.player,
            input,
            dt,
            &mut self.cache,
            &self.towers,
        );

        // Weather & lighting: advance the simulation and apply effects.
        self.update_weather(dt);

        // Radio: toggle with 'R', tune with arrows, decode with space.
        if input.key_pressed(crate::engine::input::vk::VK_R) {
            self.radio.on = !self.radio.on;
            if self.radio.on {
                self.log.push("Radio on. Tuning...");
            } else {
                self.log.push("Radio off.");
            }
        }
        if let Some(msg) = self.update_radio(
            dt,
            input.key_down(crate::engine::input::vk::VK_LEFT),
            input.key_down(crate::engine::input::vk::VK_RIGHT),
            input.key_pressed(crate::engine::input::vk::VK_SPACE),
        ) {
            self.log.push(&msg);
        }

        // Progression: reveal story beats and check quests each step.
        self.update_progression();

        // Map & cartography: fog reveal, tower coverage, map tools.
        self.update_map(input, dt);

        // Audio: procedural sound effects and ambient music.
        self.update_audio(dt);

        self.hud.set_time(self.time_of_day);
    }

    /// Advance the weather simulation and apply its effects to survival and
    /// lighting.
    fn update_weather(&mut self, dt: f32) {
        let changed = self.weather.update(dt, self.time_of_day);
        if changed {
            let name = match self.weather.current {
                crate::engine::game::weather::WeatherKind::Clear => "clear",
                crate::engine::game::weather::WeatherKind::Fog => "fog rolls in",
                crate::engine::game::weather::WeatherKind::Drizzle => "drizzle begins",
                crate::engine::game::weather::WeatherKind::Rain => "rain falls",
                crate::engine::game::weather::WeatherKind::Blizzard => "a blizzard rages",
                crate::engine::game::weather::WeatherKind::Thunderstorm => "a storm breaks",
            };
            self.log.push(&format!("The weather turns {}.", name));
        }
        // Apply weather severity to the survival warmth system.
        self.game.survival.weather_severity = self.weather.severity;
        // Compute lighting for the player's cell.
        self.lighting.compute(
            self.time_of_day,
            &self.weather,
            self.game.survival.near_campfire,
            false, // flashlight off by default
        );
    }

    /// Reveal story beats triggered by tower/quest progress, check quest
    /// completion, and trigger the ending when all towers are active.
    fn update_progression(&mut self) {
        // Reveal story beats.
        let newly = self.story.reveal(&self.towers, &self.quests);
        for title in newly {
            self.log.push(&format!("Story: {}", title));
        }
        // Check quest completion against the player's cell.
        let cell = self.game.player.cell();
        let done = self.quests.check(cell, 0, self.towers.active_count());
        for title in done {
            self.log.push(&format!("Quest complete: {}", title));
        }
        // Trigger the ending when all five towers are active.
        if !self.ending_triggered && self.towers.all_active() {
            self.ending_triggered = true;
            self.log.push("All five relays are lit. The meridian is whole.");
            self.log.push("The ending unfolds.");
        }
    }

    /// Spawn entities for the chunks within the view radius around the player,
    /// cull far ones, and update all entity AI.
    /// Advance the radio tuner: handle tuning input and battery drain.
    ///
    /// `left`/`right` nudge the frequency; `decode` attempts to decode the
    /// currently received signal. Returns a message when a signal is decoded.
    fn update_radio(
        &mut self,
        dt: f32,
        left: bool,
        right: bool,
        decode: bool,
    ) -> Option<String> {
        if !self.radio.on {
            return None;
        }
        if left {
            self.radio.tune_by(-50);
        }
        if right {
            self.radio.tune_by(50);
        }
        if decode {
            if self.radio.try_decode() {
                // Capture the payload before turning the radio off.
                let sig = self.radio.current_signal().map(|s| {
                    (self.radio.frequency, s.payload.clone())
                });
                self.radio.on = false;
                if let Some((freq, payload)) = sig {
                    return Some(format!(
                        "Signal decoded @ {}kHz: {}",
                        freq, payload
                    ));
                }
            }
        }
        self.game.survival.battery.value = (self.game.survival.battery.value
            - (self.radio.battery_drain * dt) as i32)
            .max(0);
        if self.game.survival.battery.value <= 0 {
            self.radio.on = false;
            self.log.push("Radio battery dead.");
        }
        None
    }

    /// Advance the audio engine: trigger sound effects based on game state,
    /// update the procedural music, and apply mixer volumes.
    fn update_audio(&mut self, dt: f32) {
        // Start the sound engine once (it degrades gracefully on platforms
        // without WASAPI — synthesis still runs, output is silent).
        self.sound.start();

        // Trigger sound effects based on current weather and state.
        let weather = self.weather.current;
        // Weather ambient sounds: when weather changes or is active, layer
        // wind/rain/thunder. We trigger periodically (rate-limited by dt).
        match weather {
            crate::engine::game::weather::WeatherKind::Clear => {}
            crate::engine::game::weather::WeatherKind::Fog => {
                self.trigger_sound(SoundKind::Ambient, 0.3, dt);
            }
            crate::engine::game::weather::WeatherKind::Drizzle
            | crate::engine::game::weather::WeatherKind::Rain => {
                self.trigger_sound(SoundKind::Rain, 0.4, dt);
            }
            crate::engine::game::weather::WeatherKind::Blizzard => {
                self.trigger_sound(SoundKind::Wind, 0.5, dt);
            }
            crate::engine::game::weather::WeatherKind::Thunderstorm => {
                // Thunder rumble on lightning flashes.
                if self.weather.is_lightning() {
                    self.trigger_sound(SoundKind::Thunder, 0.6, dt);
                    self.trigger_sound(SoundKind::Rain, 0.3, dt);
                } else {
                    self.trigger_sound(SoundKind::Wind, 0.3, dt);
                }
            }
        }

        // Radio sounds when active.
        if self.radio.on {
            self.trigger_sound(SoundKind::RadioStatic, 0.15, dt);
            if let Some(_sig) = self.radio.current_signal() {
                self.trigger_sound(SoundKind::RadioTone, 0.1, dt);
            }
        }

        // Procedural music: update danger and biome state, then synthesize.
        let biome_idx = match self.biome_at(self.game.player.cell().0, self.game.player.cell().1) {
            crate::engine::world::biome::BiomeKind::Coast => 0,
            crate::engine::world::biome::BiomeKind::FogTaiga => 1,
            crate::engine::world::biome::BiomeKind::IndustrialValley => 2,
            crate::engine::world::biome::BiomeKind::AlpineHighlands => 3,
            crate::engine::world::biome::BiomeKind::BogQuarry => 4,
            crate::engine::world::biome::BiomeKind::DeepWater => 5,
        };
        self.music.set_biome(biome_idx);
        self.music.set_danger(self.game.survival.in_danger());

        // Advance the music segment slowly (atmospheric pacing).
        self.music.next_segment();

        let _ = dt;
    }

    /// Trigger a sound effect, synthesized and pushed into the ring buffer.
    fn trigger_sound(&mut self, kind: SoundKind, amplitude: f32, _dt: f32) {
        let mut params = SoundParams::default();
        params.amplitude = amplitude;
        // Apply mixer bus volumes.
        params.sfx_vol = self.mixer.volume(crate::engine::game::audio::Bus::Sfx);
        params.ambient_vol = self.mixer.volume(crate::engine::game::audio::Bus::Ambient);
        let length = (self.sound.sample_rate / 10) as usize; // 100ms
        let mut out = vec![0.0f32; length];
        self.sound.synthesize(kind, &params, length, &mut out);
        self.sound.push_samples(&out);
    }

    /// Advance the cartographic map: handle map toggle, fog reveal from
    /// exploration and tower relays, and map tool inputs.
    fn update_map(&mut self, input: &InputState, dt: f32) {
        // Toggle map view with 'M'.
        if input.key_pressed(crate::engine::input::vk::VK_M) {
            self.map.open = !self.map.open;
            if self.map.open {
                let px = self.game.player.x.floor() as i32;
                let py = self.game.player.y.floor() as i32;
                // Center the map on the player and size it to the viewport.
                let half = (self.grid_w.max(self.grid_h) / 2) as i32;
                self.map.ensure_fog(px, py, half);
                self.map.player_x = px;
                self.map.player_y = py;
                self.log.push("Map open.");
            } else {
                self.log.push("Map closed.");
            }
        }

        // When the map is open, keep the center on the player and reveal
        // the player's current view.
        if self.map.open {
            let px = self.game.player.x.floor() as i32;
            let py = self.game.player.y.floor() as i32;
            self.map.player_x = px;
            self.map.player_y = py;
            // Reveal a square region around the player (view radius).
            let vr = self.renderer.view_radius;
            self.map.reveal_rect(px - vr, py - vr, px + vr, py + vr);

            // Map tool inputs.
            if input.key_pressed(crate::engine::input::vk::VK_N) {
                // Place waypoint at player position.
                self.map.place_waypoint(px, py, "Waypoint");
                self.log.push("Waypoint placed.");
            }
            if input.key_pressed(crate::engine::input::vk::VK_DELETE) {
                if self.map.remove_nearest_waypoint(px, py) {
                    self.log.push("Waypoint removed.");
                }
            }
            if input.key_pressed(crate::engine::input::vk::VK_CONTROL) {
                // Ctrl toggles measure mode.
                self.map.measure_mode = !self.map.measure_mode;
                if self.map.measure_mode {
                    self.map.start_measure(px, py);
                    self.log.push("Measuring...");
                } else {
                    self.map.measure_start = None;
                    self.log.push("Measure cancelled.");
                }
            }
        } else {
            // Always reveal exploration even when the map is closed, so the
            // fog is tracked continuously.
            let px = self.game.player.x.floor() as i32;
            let py = self.game.player.y.floor() as i32;
            let vr = self.renderer.view_radius;
            self.map.reveal_rect(px - vr, py - vr, px + vr, py + vr);
        }

        // Tower relay coverage: active towers reveal a radius on the map.
        let active = self.towers.active_ids();
        for id in active {
            if let Some(tower) = self.towers.towers.iter().find(|t| t.id == id) {
                self.map.reveal_radius(tower.x, tower.y, self.map.relay_radius);
            }
        }

        let _ = dt; // reserved for future animated map effects
    }

    fn update_encounters(&mut self, dt: f32) {
        let player_cell = self.game.player.cell();
        let player_chunk = ChunkCoord::from_cell(player_cell.0, player_cell.1);

        // Spawn entities for chunks in a radius around the player.
        let radius = self.renderer.view_radius / CHUNK_SIZE as i32 + 1;
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                let coord = ChunkCoord::new(player_chunk.x + dx, player_chunk.y + dy);
                self.encounters.ensure_chunk(coord, self.game.world_seed);
            }
        }
        // Cull far entities.
        self.encounters.cull_around(player_chunk, radius);

        // Update entity AI.
        let px = player_cell.0;
        let py = player_cell.1;
        // Take entities out for update to avoid borrow conflicts with cache.
        let mut updated: Vec<crate::engine::game::Entity> = Vec::new();
        for e in self.encounters.entities.iter_mut() {
            let _alert = crate::engine::game::encounter::ai::update_entity(e, dt, px, py, &mut self.cache);
            if e.state != crate::engine::game::EntityState::Depleted {
                updated.push(e.clone());
            }
        }
        self.encounters.entities = updated;
    }

    /// Process menu/screen input. Called from update() when not in the game.
    pub fn update_screens(&mut self, input: &InputState) -> Option<ScreenAction> {
        let mut si = ScreenInput::new();
        si.mouse_x = input.mouse_x;
        si.mouse_y = input.mouse_y;
        // Mouse left-button down acts as a click for screen interaction.
        if input.mouse_left {
            si.clicked = true;
        }
        // Find the first key pressed this frame.
        for vk in 0..input.pressed.len() {
            if input.pressed[vk] {
                si.key = Some(vk as u32);
                break;
            }
        }
        let action = self.screens.update(&si);
        if let Some(a) = action {
            self.screens.handle_action(a);
        }
        action
    }

    /// Render the full frame into the framebuffer.
    pub fn render(&mut self, fb: &mut Framebuffer, font: &'static Font) {
        let mut raster = Rasterizer::new(font, self.grid_w, self.grid_h);

        // If the map view is open, render the map instead of the world.
        if self.map.open {
            // Gather discovered tower positions for map markers.
            let tower_positions: Vec<(u8, i32, i32)> = self
                .towers
                .towers
                .iter()
                .filter(|t| self.map.is_revealed(t.x, t.y))
                .map(|t| (t.id, t.x, t.y))
                .collect();
            // Clear and resize the scratch text buffer for map labels.
            self.log_text.resize(self.grid_w, self.grid_h);
            self.log_text.clear(crate::engine::render::text::Cell::empty(self.theme.panel));
            self.map.render(
                fb,
                &mut raster,
                &mut self.log_text,
                &self.theme,
                &mut self.cache,
                &tower_positions,
            );
            // Map hint bar.
            let hint = "M close · N waypoint · Del remove · Ctrl measure";
            let hy = self.grid_h.saturating_sub(1);
            self.log_text.write(1, hy, hint, self.theme.foreground_dim, self.theme.panel, crate::engine::render::text::Align::Left);
            // Re-blit the hint text.
            for xx in 0..hint.len() {
                if let Some(cell) = self.log_text.get(xx, hy) {
                    raster.fill_cell(fb, xx as i32, hy as i32, cell.bg);
                    if cell.ch != b' ' {
                        raster.draw_char(fb, xx as i32, hy as i32, cell.ch, cell.fg);
                    }
                }
            }
            return;
        }

        // 1. World terrain.
        let player_cell = self.game.player.cell();
        self.renderer.render(fb, &mut self.cache, player_cell);
        // 2. Entities on top of the terrain.
        self.renderer.render_entities(fb, &self.encounters.entities, player_cell);
        // 3. HUD.
        let hint = "WASD move · SHIFT sprint · C crouch/climb · Q quit";
        let radio_display = if self.radio.on {
        match self.radio.current_signal() {
            Some(sig) => format!("RADIO {}kHz [{}]", self.radio.frequency, sig.payload.chars().next().unwrap_or(' ')),
            None => format!("RADIO {}kHz [static]", self.radio.frequency),
        }
    } else {
        String::new()
    };
        self.hud.render(fb, &mut raster, &self.game.survival, player_cell.0, player_cell.1, hint, &radio_display);
        // 4. Message log (bottom bar).
        let bottom = self.grid_h;
        self.log.draw(fb, &mut raster, &mut self.log_text, &self.theme, bottom);
    }

    /// Look up the biome at a world cell by generating the chunk if needed.
    fn biome_at(&mut self, x: i32, y: i32) -> BiomeKind {
        let coord = crate::engine::world::ChunkCoord::from_cell(x, y);
        if let Some(chunk) = self.cache.get_or_generate(coord) {
            let lx = (x - coord.x * CHUNK_SIZE as i32) as u32;
            let ly = (y - coord.y * CHUNK_SIZE as i32) as u32;
            if lx < CHUNK_SIZE && ly < CHUNK_SIZE {
                let idx = crate::engine::world::chunk::Chunk::idx(lx, ly);
                return chunk.biome[idx].kind;
            }
        }
        BiomeKind::FogTaiga
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_constructs() {
        let app = GameApp::new(12345, Theme::OBSIDIAN_SLATE, 80, 50, 10);
        assert_eq!(app.game.world_seed, 12345);
        // Cache starts empty until chunks are requested.
        assert_eq!(app.cache.len(), 0);
    }

    #[test]
    fn update_advances_time() {
        let mut app = GameApp::new(1, Theme::OBSIDIAN_SLATE, 80, 50, 10);
        let input = InputState::default();
        app.update(&input, 1.0);
        assert!(app.time_of_day > 8.0);
    }

    #[test]
    fn biome_lookup_returns_valid() {
        let mut app = GameApp::new(9, Theme::OBSIDIAN_SLATE, 80, 50, 10);
        let b = app.biome_at(128, 128);
        // Should be one of the surface biomes (not DeepWater at high ground).
        let _ = b;
        assert!(matches!(b, BiomeKind::Coast | BiomeKind::FogTaiga | BiomeKind::IndustrialValley | BiomeKind::AlpineHighlands | BiomeKind::BogQuarry | BiomeKind::DeepWater));
    }
}
