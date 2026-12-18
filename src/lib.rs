//! WinmeiWorld — RPG gameplay rules built exclusively on `winmei-engine`.

use serde::{Deserialize, Serialize};
use winmei_engine::glam::{Mat4, Vec3};
use winmei_engine::terrain::{TerrainConfig, WorldTerrain};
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
pub const SPEAR_DAMAGE: i32 = 25;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerSaveState {
    pub position: [f32; 3],
    pub hp: i32,
    pub max_hp: i32,
    pub has_spear: bool,
    pub spear_equipped: bool,
    pub dummy_hp: i32,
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
    pub player_pos: Vec3,
    pub player_vel: Vec3,
    pub player_yaw: f32,
    pub grounded: bool,
    pub player_hp: i32,
    pub player_max_hp: i32,
    pub has_spear: bool,
    pub spear_equipped: bool,
    pub attack_cooldown: f32,
    pub spear: GroundSpear,
    pub dummy: TrainingDummy,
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

        Self {
            terrain,
            player_pos: Vec3::new(0.0, ground_y + 0.9, 0.0),
            player_vel: Vec3::ZERO,
            player_yaw: 0.0,
            grounded: true,
            player_hp: 100,
            player_max_hp: 100,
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
            camera_yaw: 0.0,
            camera_pitch: 0.35,
            camera_distance: 8.5,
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
            true
        } else {
            false
        }
    }

    pub fn try_spear_thrust(&mut self) -> bool {
        if !self.spear_equipped || self.attack_cooldown > 0.0 {
            return false;
        }
        self.attack_cooldown = 0.4;
        let dist = (self.player_pos - self.dummy.position).length();
        if dist <= SPEAR_THRUST_RANGE && self.dummy.hp > 0 {
            self.dummy.hp = (self.dummy.hp - SPEAR_DAMAGE).max(0);
            true
        } else {
            false
        }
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
            position: self.player_pos.to_array(),
            hp: self.player_hp,
            max_hp: self.player_max_hp,
            has_spear: self.has_spear,
            spear_equipped: self.spear_equipped,
            dummy_hp: self.dummy.hp,
        }
    }

    pub fn apply_save_state(&mut self, state: &PlayerSaveState) {
        self.player_pos = Vec3::from_array(state.position);
        self.player_hp = state.hp;
        self.player_max_hp = state.max_hp;
        self.has_spear = state.has_spear;
        self.spear_equipped = state.spear_equipped;
        self.spear.collected = state.has_spear;
        self.dummy.hp = state.dummy_hp;
    }

    pub fn build_hud_rects(&self) -> Vec<UiRect> {
        let mut rects = Vec::new();
        // Player HP bar background + fill (top-left)
        rects.push(UiRect {
            min_ndc: [-0.95, 0.84],
            max_ndc: [-0.45, 0.92],
            color: [0.12, 0.12, 0.14, 0.85],
        });
        let hp_frac = (self.player_hp as f32 / self.player_max_hp.max(1) as f32).clamp(0.0, 1.0);
        rects.push(UiRect {
            min_ndc: [-0.94, 0.85],
            max_ndc: [-0.94 + 0.48 * hp_frac, 0.91],
            color: [0.85, 0.18, 0.18, 0.95],
        });

        // Target training dummy HP bar (top-center)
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

        // Equipped weapon indicator (bottom-left)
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
        if self.attack_cooldown > 0.0 {
            self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);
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

        if input.just_pressed(KeyCode::KeyE) {
            self.try_pickup_spear();
        }
        if input.just_pressed(KeyCode::KeyF) {
            self.try_spear_thrust();
        }
    }

    fn build_render_frame(&self) -> RenderFrame {
        let mut boxes = vec![
            // Player proxy
            DebugBox {
                center: self.player_pos.to_array(),
                half_extents: [0.4, 0.9, 0.4],
                color: [0.2, 0.45, 0.85],
            },
            // Training dummy
            DebugBox {
                center: self.dummy.position.to_array(),
                half_extents: [0.45, 0.9, 0.45],
                color: if self.dummy.hp > 0 {
                    [0.75, 0.45, 0.2]
                } else {
                    [0.35, 0.35, 0.35]
                },
            },
            // Starter village house proxy
            DebugBox {
                center: [-8.0, 2.5, -8.0],
                half_extents: [3.0, 2.5, 3.0],
                color: [0.65, 0.58, 0.48],
            },
        ];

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

        RenderFrame {
            camera: RenderCamera::from_orbit(
                (self.player_pos + Vec3::Y * 0.6).to_array(),
                self.camera_yaw,
                self.camera_pitch,
                self.camera_distance,
            ),
            terrain_chunks: self.terrain.active_chunks().cloned().collect(),
            terrain_revision: self.terrain.surface_revision(),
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
    fn starter_village_spear_pickup_equip_and_dummy_damage() {
        let mut app = WinmeiWorldApp::new_starter_village();
        assert!(!app.has_spear);
        assert!(!app.try_spear_thrust());

        // Move near spear and pick up
        app.player_pos = app.spear.position + Vec3::new(0.5, 0.7, 0.0);
        assert!(app.try_pickup_spear());
        assert!(app.has_spear && app.spear_equipped);

        // Move near dummy and thrust
        app.player_pos = app.dummy.position + Vec3::new(0.0, 0.0, 1.5);
        assert!(app.try_spear_thrust());
        assert_eq!(app.dummy.hp, 100 - SPEAR_DAMAGE);
    }

    #[test]
    fn persistence_roundtrip_via_serde_json() {
        let mut app = WinmeiWorldApp::new_starter_village();
        app.player_pos = app.spear.position;
        app.try_pickup_spear();
        let saved = app.to_save_state();
        let json = serde_json::to_string(&saved).unwrap();
        let loaded: PlayerSaveState = serde_json::from_str(&json).unwrap();

        let mut restored = WinmeiWorldApp::new_starter_village();
        restored.apply_save_state(&loaded);
        assert_eq!(restored.to_save_state(), saved);
    }

    #[test]
    fn jump_and_gravity_return_player_to_ground() {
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
}
