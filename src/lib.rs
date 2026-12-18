//! WinmeiWorld — RPG gameplay rules built exclusively on `winmei-engine`.

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use winmei_engine::glam::{Mat4, Vec3};
use winmei_engine::terrain::{TerrainChunk, TerrainConfig, WorldTerrain};
use winmei_engine::winit::keyboard::KeyCode;
use winmei_engine::{
    AssetRenderScene, DebugBox, GameApp, InputState, RenderCamera, RenderFrame, UiRect,
};

pub const ASSETS_ENV_VAR: &str = "WINMEI_WORLD_ASSETS_DIR";
pub const GRAVITY: f32 = -20.0;
pub const PLAYER_MOVE_SPEED: f32 = 6.0;
pub const PLAYER_JUMP_SPEED: f32 = 7.5;
pub const SPEAR_PICKUP_RANGE: f32 = 2.5;
pub const SPEAR_THRUST_RANGE: f32 = 3.0;
pub const BASE_SPEAR_DAMAGE: i32 = 25;
pub const MAX_INVENTORY_SLOTS: usize = 16;
pub const MAX_HUD_NOTIFICATIONS: usize = 5;
pub const MAX_LEVEL: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EquipmentSlot {
    MainHand,
    Chest,
    Head,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub slot: Option<EquipmentSlot>,
    pub bonus_damage: i32,
    pub bonus_max_hp: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldLootDrop {
    pub drop_id: u64,
    pub item: ItemDef,
    pub position: [f32; 3],
    pub collected: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Inventory {
    pub capacity: usize,
    pub items: Vec<ItemDef>,
    pub equipped: HashMap<EquipmentSlot, ItemDef>,
}

impl Inventory {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            items: Vec::new(),
            equipped: HashMap::new(),
        }
    }

    pub fn add_item(&mut self, item: ItemDef) -> Result<(), &'static str> {
        if self.items.len() >= self.capacity {
            return Err("inventory full");
        }
        self.items.push(item);
        Ok(())
    }

    pub fn equip_item(&mut self, item_id: &str) -> Result<EquipmentSlot, &'static str> {
        let idx = self
            .items
            .iter()
            .position(|i| i.id == item_id)
            .ok_or("item not found in inventory")?;
        let slot = self.items[idx].slot.ok_or("item is not equippable")?;
        let item = self.items.remove(idx);
        if let Some(previous) = self.equipped.insert(slot, item) {
            self.items.push(previous);
        }
        Ok(slot)
    }

    pub fn unequip_slot(&mut self, slot: EquipmentSlot) -> Result<(), &'static str> {
        if self.items.len() >= self.capacity {
            return Err("inventory full");
        }
        let item = self.equipped.remove(&slot).ok_or("slot is empty")?;
        self.items.push(item);
        Ok(())
    }

    pub fn total_bonus_damage(&self) -> i32 {
        self.equipped.values().map(|i| i.bonus_damage).sum()
    }

    pub fn total_bonus_max_hp(&self) -> i32 {
        self.equipped.values().map(|i| i.bonus_max_hp).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Progression {
    pub level: u32,
    pub xp: u32,
    pub claimed_xp_events: HashSet<u64>,
}

impl Progression {
    pub fn new() -> Self {
        Self {
            level: 1,
            xp: 0,
            claimed_xp_events: HashSet::new(),
        }
    }

    pub fn xp_for_next_level(level: u32) -> u32 {
        100 * level.max(1)
    }

    /// Grants XP with event deduplication, supporting multi-level up and level cap.
    pub fn grant_xp(&mut self, event_id: u64, amount: u32) -> bool {
        if amount == 0 || !self.claimed_xp_events.insert(event_id) {
            return false;
        }
        if self.level >= MAX_LEVEL {
            return true;
        }
        self.xp = self.xp.saturating_add(amount);
        while self.level < MAX_LEVEL {
            let needed = Self::xp_for_next_level(self.level);
            if self.xp >= needed {
                self.xp -= needed;
                self.level += 1;
            } else {
                break;
            }
        }
        if self.level >= MAX_LEVEL {
            self.xp = 0;
        }
        true
    }
}

impl Default for Progression {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostileNpc {
    pub id: u64,
    pub name: String,
    pub spawn_position: [f32; 3],
    pub position: [f32; 3],
    pub hp: i32,
    pub max_hp: i32,
    pub attack_damage: i32,
    pub life_generation: u32,
    pub dropped_for_life: bool,
    pub respawn_timer: f32,
}

impl HostileNpc {
    pub fn is_alive(&self) -> bool {
        self.hp > 0
    }

    pub fn take_damage(&mut self, amount: i32) -> bool {
        if !self.is_alive() || amount <= 0 {
            return false;
        }
        self.hp = (self.hp - amount).max(0);
        if self.hp == 0 {
            self.respawn_timer = 5.0;
        }
        true
    }

    pub fn tick_respawn(&mut self, dt: f32) -> bool {
        if self.is_alive() {
            return false;
        }
        self.respawn_timer = (self.respawn_timer - dt).max(0.0);
        if self.respawn_timer == 0.0 {
            self.hp = self.max_hp;
            self.position = self.spawn_position;
            self.life_generation += 1;
            self.dropped_for_life = false;
            return true;
        }
        false
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HudNotification {
    pub message: String,
    pub ttl_seconds: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerSaveState {
    pub version: u32,
    pub position: [f32; 3],
    pub hp: i32,
    pub max_hp: i32,
    pub has_spear: bool,
    pub spear_equipped: bool,
    pub dummy_hp: i32,
    pub inventory: Inventory,
    pub progression: Progression,
}

#[derive(Clone, Debug)]
pub struct GroundSpear {
    pub position: Vec3,
    pub collected: bool,
}

#[derive(Clone, Debug)]
pub struct TrainingDummy {
    pub position: Vec3,
    pub hp: i32,
    pub max_hp: i32,
}

pub struct WinmeiWorldApp {
    pub terrain: WorldTerrain,
    cached_terrain_chunks: Vec<TerrainChunk>,
    cached_terrain_revision: u64,
    pub player_pos: Vec3,
    pub player_vel: Vec3,
    pub player_yaw: f32,
    pub grounded: bool,
    pub player_hp: i32,
    pub base_max_hp: i32,
    pub has_spear: bool,
    pub spear_equipped: bool,
    pub attack_cooldown: f32,
    pub spear: GroundSpear,
    pub dummy: TrainingDummy,
    pub inventory: Inventory,
    pub progression: Progression,
    pub npcs: Vec<HostileNpc>,
    pub world_loot: Vec<WorldLootDrop>,
    next_drop_id: u64,
    pub notifications: VecDeque<HudNotification>,
    pub camera_yaw: f32,
    pub camera_pitch: f32,
    pub camera_distance: f32,
}

impl WinmeiWorldApp {
    pub fn new_starter_village() -> Self {
        let mut terrain = WorldTerrain::new(TerrainConfig::default())
            .expect("default terrain config is valid");
        let _ = terrain.update_interest(0.0, 0.0);
        let ground_y = terrain.height_at(0.0, 0.0).unwrap_or(0.0) as f32;
        let spear_y = terrain.height_at(2.5, 0.0).unwrap_or(f64::from(ground_y)) as f32;
        let dummy_y = terrain.height_at(0.0, -5.0).unwrap_or(f64::from(ground_y)) as f32;
        let npc_y = terrain.height_at(6.0, -6.0).unwrap_or(f64::from(ground_y)) as f32;

        let cached_terrain_chunks: Vec<TerrainChunk> = terrain.active_chunks().cloned().collect();
        let cached_terrain_revision = terrain.surface_revision();

        Self {
            terrain,
            cached_terrain_chunks,
            cached_terrain_revision,
            player_pos: Vec3::new(0.0, ground_y + 0.9, 0.0),
            player_vel: Vec3::ZERO,
            player_yaw: 0.0,
            grounded: true,
            player_hp: 100,
            base_max_hp: 100,
            has_spear: false,
            spear_equipped: false,
            attack_cooldown: 0.0,
            spear: GroundSpear {
                position: Vec3::new(2.5, spear_y + 0.2, 0.0),
                collected: false,
            },
            dummy: TrainingDummy {
                position: Vec3::new(0.0, dummy_y + 0.9, -5.0),
                hp: 100,
                max_hp: 100,
            },
            inventory: Inventory::new(MAX_INVENTORY_SLOTS),
            progression: Progression::new(),
            npcs: vec![HostileNpc {
                id: 1,
                name: "Bandit Scout".to_owned(),
                spawn_position: [6.0, npc_y + 0.9, -6.0],
                position: [6.0, npc_y + 0.9, -6.0],
                hp: 60,
                max_hp: 60,
                attack_damage: 15,
                life_generation: 1,
                dropped_for_life: false,
                respawn_timer: 0.0,
            }],
            world_loot: Vec::new(),
            next_drop_id: 1,
            notifications: VecDeque::new(),
            camera_yaw: 0.0,
            camera_pitch: 0.35,
            camera_distance: 8.5,
        }
    }

    pub fn effective_max_hp(&self) -> i32 {
        self.base_max_hp
            + ((self.progression.level.saturating_sub(1)) as i32) * 10
            + self.inventory.total_bonus_max_hp()
    }

    pub fn effective_attack_damage(&self) -> i32 {
        BASE_SPEAR_DAMAGE
            + ((self.progression.level.saturating_sub(1)) as i32) * 3
            + self.inventory.total_bonus_damage()
    }

    pub fn push_notification(&mut self, message: impl Into<String>, ttl_seconds: f32) {
        if self.notifications.len() >= MAX_HUD_NOTIFICATIONS {
            self.notifications.pop_front();
        }
        self.notifications.push_back(HudNotification {
            message: message.into(),
            ttl_seconds: ttl_seconds.max(0.0),
        });
    }

    pub fn tick_notifications(&mut self, dt: f32) {
        for n in &mut self.notifications {
            n.ttl_seconds -= dt;
        }
        while let Some(front) = self.notifications.front() {
            if front.ttl_seconds <= 0.0 {
                self.notifications.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn try_pickup_spear(&mut self) -> bool {
        if self.spear.collected {
            return false;
        }
        let dist = (self.player_pos - self.spear.position).length();
        if dist <= SPEAR_PICKUP_RANGE {
            self.spear.collected = true;
            self.has_spear = true;
            self.spear_equipped = true;
            let spear_item = ItemDef {
                id: "training_spear".to_owned(),
                name: "Training Spear".to_owned(),
                slot: Some(EquipmentSlot::MainHand),
                bonus_damage: 5,
                bonus_max_hp: 0,
            };
            let _ = self.inventory.add_item(spear_item);
            let _ = self.inventory.equip_item("training_spear");
            self.push_notification("Equipped Training Spear", 3.0);
            true
        } else {
            false
        }
    }

    pub fn try_pickup_nearest_loot(&mut self) -> Result<u64, &'static str> {
        let pos = self.player_pos;
        let idx = self
            .world_loot
            .iter()
            .enumerate()
            .filter(|(_, d)| !d.collected)
            .find(|(_, d)| (Vec3::from_array(d.position) - pos).length() <= SPEAR_PICKUP_RANGE)
            .map(|(i, _)| i)
            .ok_or("no loot in pickup range")?;

        let item = self.world_loot[idx].item.clone();
        self.inventory.add_item(item)?;
        self.world_loot[idx].collected = true;
        let id = self.world_loot[idx].drop_id;
        self.push_notification("Collected loot", 3.0);
        Ok(id)
    }

    pub fn try_spear_thrust(&mut self) -> bool {
        if !self.spear_equipped || self.attack_cooldown > 0.0 || self.player_hp <= 0 {
            return false;
        }
        self.attack_cooldown = 0.4;
        let dmg = self.effective_attack_damage();

        // 1. Try nearest living hostile NPC in range
        let player_pos = self.player_pos;
        let nearest_npc = self
            .npcs
            .iter()
            .enumerate()
            .filter(|(_, npc)| npc.is_alive())
            .filter_map(|(i, npc)| {
                let d = (Vec3::from_array(npc.position) - player_pos).length();
                (d <= SPEAR_THRUST_RANGE).then_some((i, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);

        if let Some(idx) = nearest_npc {
            let killed = {
                let npc = &mut self.npcs[idx];
                npc.take_damage(dmg);
                !npc.is_alive()
            };
            if killed {
                let (npc_id, life_gen, drop_pos, should_drop) = {
                    let npc = &mut self.npcs[idx];
                    let should = !npc.dropped_for_life;
                    if should {
                        npc.dropped_for_life = true;
                    }
                    (npc.id, npc.life_generation, npc.position, should)
                };
                let xp_event = npc_id * 1000 + u64::from(life_gen);
                self.progression.grant_xp(xp_event, 60);
                if should_drop {
                    let drop_id = self.next_drop_id;
                    self.next_drop_id += 1;
                    self.world_loot.push(WorldLootDrop {
                        drop_id,
                        item: ItemDef {
                            id: format!("guard_tunic_{drop_id}"),
                            name: "Guard Tunic".to_owned(),
                            slot: Some(EquipmentSlot::Chest),
                            bonus_damage: 0,
                            bonus_max_hp: 20,
                        },
                        position: drop_pos,
                        collected: false,
                    });
                }
            }
            return true;
        }

        // 2. Otherwise try training dummy
        let dist = (self.player_pos - self.dummy.position).length();
        if dist <= SPEAR_THRUST_RANGE && self.dummy.hp > 0 {
            self.dummy.hp = (self.dummy.hp - dmg).max(0);
            true
        } else {
            false
        }
    }

    pub fn apply_hostile_damage_to_player(&mut self, amount: i32) {
        if amount <= 0 {
            return;
        }
        self.player_hp = (self.player_hp - amount).max(0);
    }

    pub fn respawn_player(&mut self) {
        let ground_y = self.terrain.height_at(0.0, 0.0).unwrap_or(0.0) as f32;
        self.player_pos = Vec3::new(0.0, ground_y + 0.9, 0.0);
        self.player_vel = Vec3::ZERO;
        self.grounded = true;
        self.player_hp = self.effective_max_hp();
    }

    pub fn reset_training_dummy(&mut self) {
        self.dummy.hp = self.dummy.max_hp;
    }

    /// Computes right-hand socket transform for the equipped spear.
    pub fn equipped_spear_socket_transform(&self) -> Mat4 {
        let local_offset = Vec3::new(0.45, 0.15, -0.55);
        Mat4::from_translation(self.player_pos)
            * Mat4::from_rotation_y(self.player_yaw)
            * Mat4::from_translation(local_offset)
    }

    pub fn to_save_state(&self) -> PlayerSaveState {
        PlayerSaveState {
            version: 2,
            position: self.player_pos.to_array(),
            hp: self.player_hp,
            max_hp: self.effective_max_hp(),
            has_spear: self.has_spear,
            spear_equipped: self.spear_equipped,
            dummy_hp: self.dummy.hp,
            inventory: self.inventory.clone(),
            progression: self.progression.clone(),
        }
    }

    pub fn apply_save_state(&mut self, state: &PlayerSaveState) {
        self.player_pos = Vec3::from_array(state.position);
        self.inventory = state.inventory.clone();
        self.progression = state.progression.clone();
        self.player_hp = state.hp.clamp(0, self.effective_max_hp());
        self.has_spear = state.has_spear;
        self.spear_equipped = state.spear_equipped;
        self.spear.collected = state.has_spear;
        self.dummy.hp = state.dummy_hp.clamp(0, self.dummy.max_hp);
    }

    pub fn save_to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&self.to_save_state())
    }

    pub fn load_from_json(&mut self, raw: &str) -> Result<(), serde_json::Error> {
        let state: PlayerSaveState = serde_json::from_str(raw)?;
        self.apply_save_state(&state);
        Ok(())
    }

    /// Refreshes cached terrain chunks ONLY when `terrain.surface_revision()` changes,
    /// avoiding per-frame cloning at 60 FPS.
    pub fn sync_terrain_cache(&mut self) -> bool {
        let rev = self.terrain.surface_revision();
        if rev != self.cached_terrain_revision {
            self.cached_terrain_chunks = self.terrain.active_chunks().cloned().collect();
            self.cached_terrain_revision = rev;
            true
        } else {
            false
        }
    }

    pub fn cached_terrain_revision(&self) -> u64 {
        self.cached_terrain_revision
    }

    pub fn build_hud_rects(&self) -> Vec<UiRect> {
        let mut rects = Vec::new();
        rects.push(UiRect {
            min_ndc: [-0.95, 0.84],
            max_ndc: [-0.45, 0.92],
            color: [0.12, 0.12, 0.14, 0.85],
        });
        let hp_frac =
            (self.player_hp as f32 / self.effective_max_hp().max(1) as f32).clamp(0.0, 1.0);
        rects.push(UiRect {
            min_ndc: [-0.94, 0.85],
            max_ndc: [-0.94 + 0.48 * hp_frac, 0.91],
            color: [0.85, 0.18, 0.18, 0.95],
        });

        rects.push(UiRect {
            min_ndc: [-0.25, 0.84],
            max_ndc: [0.25, 0.92],
            color: [0.12, 0.12, 0.14, 0.85],
        });
        let dummy_frac = (self.dummy.hp as f32 / self.dummy.max_hp.max(1) as f32).clamp(0.0, 1.0);
        rects.push(UiRect {
            min_ndc: [-0.24, 0.85],
            max_ndc: [-0.24 + 0.48 * dummy_frac, 0.91],
            color: [0.92, 0.62, 0.15, 0.95],
        });

        if self.spear_equipped {
            rects.push(UiRect {
                min_ndc: [-0.95, -0.92],
                max_ndc: [-0.75, -0.82],
                color: [0.22, 0.68, 0.92, 0.9],
            });
        }
        rects
    }
}

impl GameApp for WinmeiWorldApp {
    fn fixed_update(&mut self, dt_seconds: f64, input: &InputState) {
        let dt = dt_seconds as f32;
        self.tick_notifications(dt);
        for npc in &mut self.npcs {
            npc.tick_respawn(dt);
        }

        if self.attack_cooldown > 0.0 {
            self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);
        }

        if self.player_hp <= 0 {
            return;
        }

        let mut move_dir = Vec3::ZERO;
        if input.is_pressed(KeyCode::KeyW) {
            move_dir.z -= 1.0;
        }
        if input.is_pressed(KeyCode::KeyS) {
            move_dir.z += 1.0;
        }
        if input.is_pressed(KeyCode::KeyA) {
            move_dir.x -= 1.0;
        }
        if input.is_pressed(KeyCode::KeyD) {
            move_dir.x += 1.0;
        }
        if move_dir.length_squared() > 0.0 {
            move_dir = move_dir.normalize();
            self.player_yaw = move_dir.x.atan2(move_dir.z);
        }

        self.player_vel.x = move_dir.x * PLAYER_MOVE_SPEED;
        self.player_vel.z = move_dir.z * PLAYER_MOVE_SPEED;

        if self.grounded && input.just_pressed(KeyCode::Space) {
            self.player_vel.y = PLAYER_JUMP_SPEED;
            self.grounded = false;
        }
        self.player_vel.y += GRAVITY * dt;
        self.player_pos += self.player_vel * dt;

        let ground_y = self
            .terrain
            .height_at(f64::from(self.player_pos.x), f64::from(self.player_pos.z))
            .unwrap_or(0.0) as f32;
        if self.player_pos.y <= ground_y + 0.9 {
            self.player_pos.y = ground_y + 0.9;
            self.player_vel.y = 0.0;
            self.grounded = true;
        }

        self.sync_terrain_cache();

        if input.just_pressed(KeyCode::KeyE) && !self.try_pickup_spear() {
            let _ = self.try_pickup_nearest_loot();
        }
        if input.just_pressed(KeyCode::KeyF) {
            self.try_spear_thrust();
        }
    }

    fn build_render_frame(&self) -> RenderFrame {
        let mut boxes = vec![
            DebugBox {
                center: self.player_pos.to_array(),
                half_extents: [0.4, 0.9, 0.4],
                color: [0.2, 0.45, 0.85],
            },
            DebugBox {
                center: self.dummy.position.to_array(),
                half_extents: [0.45, 0.9, 0.45],
                color: if self.dummy.hp > 0 {
                    [0.75, 0.45, 0.2]
                } else {
                    [0.35, 0.35, 0.35]
                },
            },
            DebugBox {
                center: [-8.0, 2.5, -8.0],
                half_extents: [3.0, 2.5, 3.0],
                color: [0.65, 0.58, 0.48],
            },
        ];

        for npc in &self.npcs {
            if npc.is_alive() {
                boxes.push(DebugBox {
                    center: npc.position,
                    half_extents: [0.45, 0.9, 0.45],
                    color: [0.85, 0.2, 0.2],
                });
            }
        }

        if !self.spear.collected {
            boxes.push(DebugBox {
                center: self.spear.position.to_array(),
                half_extents: [0.1, 0.1, 0.9],
                color: [0.85, 0.85, 0.2],
            });
        } else if self.spear_equipped {
            let socket_pos = self.equipped_spear_socket_transform().w_axis.truncate();
            boxes.push(DebugBox {
                center: socket_pos.to_array(),
                half_extents: [0.08, 0.08, 0.8],
                color: [0.95, 0.85, 0.25],
            });
        }

        // Only send terrain_chunks on initial frame or revision change; renderer caches by revision.
        let terrain_chunks = if self.cached_terrain_revision == 0 {
            self.cached_terrain_chunks.clone()
        } else {
            Vec::new()
        };

        RenderFrame {
            camera: RenderCamera::from_orbit(
                (self.player_pos + Vec3::Y * 0.6).to_array(),
                self.camera_yaw,
                self.camera_pitch,
                self.camera_distance,
            ),
            terrain_chunks,
            terrain_revision: self.cached_terrain_revision,
            debug_boxes: boxes,
            assets: AssetRenderScene::new(),
            ui_rects: self.build_hud_rects(),
            clear_color: [0.46, 0.68, 0.90, 1.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deve_coletar_e_equipar_lanca_quando_jogador_esta_no_alcance() {
        let mut app = WinmeiWorldApp::new_starter_village();
        assert!(!app.has_spear);
        app.player_pos = app.spear.position + Vec3::new(0.5, 0.7, 0.0);
        assert!(app.try_pickup_spear());
        assert!(app.has_spear && app.spear_equipped);
        assert!(app.inventory.equipped.contains_key(&EquipmentSlot::MainHand));
    }

    #[test]
    fn deve_recusar_coleta_de_lanca_quando_jogador_esta_fora_de_alcance() {
        let mut app = WinmeiWorldApp::new_starter_village();
        app.player_pos = app.spear.position + Vec3::new(10.0, 0.0, 0.0);
        assert!(!app.try_pickup_spear());
        assert!(!app.has_spear);
    }

    #[test]
    fn deve_aplicar_dano_no_boneco_quando_estocada_esta_em_alcance() {
        let mut app = WinmeiWorldApp::new_starter_village();
        app.player_pos = app.spear.position;
        assert!(app.try_pickup_spear());
        app.player_pos = app.dummy.position + Vec3::new(0.0, 0.0, 1.5);
        assert!(app.try_spear_thrust());
        assert_eq!(app.dummy.hp, 100 - app.effective_attack_damage());
    }

    #[test]
    fn deve_respeitar_cooldown_quando_estocada_e_disparada_em_sequencia() {
        let mut app = WinmeiWorldApp::new_starter_village();
        app.player_pos = app.spear.position;
        app.try_pickup_spear();
        app.player_pos = app.dummy.position + Vec3::new(0.0, 0.0, 1.5);
        assert!(app.try_spear_thrust());
        assert!(!app.try_spear_thrust());
    }

    #[test]
    fn deve_bloquear_ataque_quando_lanca_nao_esta_equipada() {
        let mut app = WinmeiWorldApp::new_starter_village();
        app.player_pos = app.dummy.position + Vec3::new(0.0, 0.0, 1.0);
        assert!(!app.try_spear_thrust());
        assert_eq!(app.dummy.hp, 100);
    }

    #[test]
    fn deve_limitar_hp_do_boneco_em_zero_e_permitir_reset_quando_recebe_dano_letal() {
        let mut app = WinmeiWorldApp::new_starter_village();
        app.player_pos = app.spear.position;
        app.try_pickup_spear();
        app.player_pos = app.dummy.position + Vec3::new(0.0, 0.0, 1.0);
        for _ in 0..5 {
            app.attack_cooldown = 0.0;
            app.try_spear_thrust();
        }
        assert_eq!(app.dummy.hp, 0);
        app.reset_training_dummy();
        assert_eq!(app.dummy.hp, app.dummy.max_hp);
    }

    #[test]
    fn deve_matar_npc_gerar_drop_unico_e_novo_drop_apos_respawn() {
        let mut app = WinmeiWorldApp::new_starter_village();
        app.player_pos = app.spear.position;
        app.try_pickup_spear();
        let npc_pos = Vec3::from_array(app.npcs[0].position);
        app.player_pos = npc_pos + Vec3::new(0.0, 0.0, 1.0);

        for _ in 0..3 {
            app.attack_cooldown = 0.0;
            app.try_spear_thrust();
        }
        assert!(!app.npcs[0].is_alive());
        assert_eq!(app.world_loot.len(), 1);
        assert!(app.progression.xp > 0);

        // Respawn NPC and kill again -> must generate second drop
        assert!(app.npcs[0].tick_respawn(5.0));
        assert!(app.npcs[0].is_alive());
        assert_eq!(app.npcs[0].life_generation, 2);
        for _ in 0..3 {
            app.attack_cooldown = 0.0;
            app.try_spear_thrust();
        }
        assert_eq!(app.world_loot.len(), 2);
    }

    #[test]
    fn deve_coletar_loot_no_mundo_e_aplicar_bonus_ao_equipar() {
        let mut app = WinmeiWorldApp::new_starter_village();
        app.player_pos = app.spear.position;
        app.try_pickup_spear();
        let npc_pos = Vec3::from_array(app.npcs[0].position);
        app.player_pos = npc_pos + Vec3::new(0.0, 0.0, 1.0);
        for _ in 0..3 {
            app.attack_cooldown = 0.0;
            app.try_spear_thrust();
        }
        let max_hp_before = app.effective_max_hp();
        let drop_id = app.try_pickup_nearest_loot().unwrap();
        assert_eq!(drop_id, 1);
        let item_id = app.inventory.items[0].id.clone();
        assert_eq!(app.inventory.equip_item(&item_id).unwrap(), EquipmentSlot::Chest);
        assert_eq!(app.effective_max_hp(), max_hp_before + 20);
    }

    #[test]
    fn deve_rejeitar_adicao_no_inventario_quando_capacidade_esta_cheia() {
        let mut inv = Inventory::new(1);
        let item = ItemDef {
            id: "a".into(),
            name: "A".into(),
            slot: None,
            bonus_damage: 0,
            bonus_max_hp: 0,
        };
        assert!(inv.add_item(item.clone()).is_ok());
        assert!(inv.add_item(item).is_err());
    }

    #[test]
    fn deve_trocar_e_desequipar_item_sem_duplicar_modificadores() {
        let mut inv = Inventory::new(4);
        let s1 = ItemDef { id: "s1".into(), name: "S1".into(), slot: Some(EquipmentSlot::MainHand), bonus_damage: 5, bonus_max_hp: 0 };
        let s2 = ItemDef { id: "s2".into(), name: "S2".into(), slot: Some(EquipmentSlot::MainHand), bonus_damage: 12, bonus_max_hp: 0 };
        inv.add_item(s1).unwrap();
        inv.add_item(s2).unwrap();
        inv.equip_item("s1").unwrap();
        assert_eq!(inv.total_bonus_damage(), 5);
        inv.equip_item("s2").unwrap();
        assert_eq!(inv.total_bonus_damage(), 12);
        inv.unequip_slot(EquipmentSlot::MainHand).unwrap();
        assert_eq!(inv.total_bonus_damage(), 0);
    }

    #[test]
    fn deve_deduplicar_xp_subir_multiplos_niveis_e_respeitar_cap() {
        let mut prog = Progression::new();
        assert!(prog.grant_xp(1, 350)); // 100 (lv2) + 200 (lv3) + 50 rem
        assert_eq!(prog.level, 3);
        assert_eq!(prog.xp, 50);
        // Duplicate event_id rejected
        assert!(!prog.grant_xp(1, 500));
        assert_eq!(prog.level, 3);
        // Cap at MAX_LEVEL
        assert!(prog.grant_xp(2, 100_000));
        assert_eq!(prog.level, MAX_LEVEL);
        assert_eq!(prog.xp, 0);
    }

    #[test]
    fn deve_parar_movimentacao_quando_jogador_morre_e_restaurar_no_respawn() {
        let mut app = WinmeiWorldApp::new_starter_village();
        app.apply_hostile_damage_to_player(999);
        assert_eq!(app.player_hp, 0);
        let pos_dead = app.player_pos;
        let mut input = InputState::default();
        input.set_key(KeyCode::KeyW, true);
        app.fixed_update(1.0 / 60.0, &input);
        assert_eq!(app.player_pos, pos_dead);
        app.respawn_player();
        assert_eq!(app.player_hp, app.effective_max_hp());
    }

    #[test]
    fn deve_limitar_e_expirar_notificacoes_do_hud_independentemente() {
        let mut app = WinmeiWorldApp::new_starter_village();
        for i in 0..8 {
            app.push_notification(format!("msg {i}"), 1.0);
        }
        assert_eq!(app.notifications.len(), MAX_HUD_NOTIFICATIONS);
        app.tick_notifications(1.5);
        assert!(app.notifications.is_empty());
    }

    #[test]
    fn deve_preservar_estado_completo_no_roundtrip_de_persistencia_json() {
        let mut app = WinmeiWorldApp::new_starter_village();
        app.player_pos = app.spear.position;
        app.try_pickup_spear();
        app.progression.grant_xp(99, 120);
        let json = app.save_to_json().unwrap();

        let mut restored = WinmeiWorldApp::new_starter_village();
        restored.load_from_json(&json).unwrap();
        assert_eq!(restored.to_save_state(), app.to_save_state());
    }

    #[test]
    fn deve_retornar_erro_quando_json_de_persistencia_esta_corrompido() {
        let mut app = WinmeiWorldApp::new_starter_village();
        assert!(app.load_from_json("{invalid json").is_err());
    }

    #[test]
    fn deve_retornar_ao_solo_quando_jogador_pula_sob_gravidade() {
        let mut app = WinmeiWorldApp::new_starter_village();
        let mut input = InputState::default();
        input.set_key(KeyCode::Space, true);
        app.fixed_update(1.0 / 60.0, &input);
        assert!(!app.grounded);
        input.end_step();
        input.set_key(KeyCode::Space, false);

        for _ in 0..90 {
            app.fixed_update(1.0 / 60.0, &input);
        }
        assert!(app.grounded);
    }

    #[test]
    fn deve_evitar_clone_de_chunks_quando_revisao_do_terreno_nao_muda() {
        let mut app = WinmeiWorldApp::new_starter_village();
        assert!(!app.sync_terrain_cache());
        let frame = app.build_render_frame();
        assert_eq!(frame.terrain_revision, app.cached_terrain_revision());
    }
}
