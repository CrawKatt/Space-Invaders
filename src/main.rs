use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use bevy::app::AppExit;
use bevy::window::{PrimaryWindow, WindowResized};
use wasm_bindgen::prelude::wasm_bindgen;
use std::collections::HashSet;

use components::*;
use enemy::EnemyPlugin;
use player::PlayerPlugin;

mod components;
mod enemy;
mod player;

#[derive(Component)]
struct ScoreText;

// ... constants ...
const TIME_STEP: f32 = 1. / 60.;
const BASE_SPEED: f32 = 500.;

const PLAYER_SHOOT_SOUND: &str = "player_shoot.ogg";
const PLAYER_EXPLOSION_SOUND : &str = "player_explosion.ogg";

const PLAYER_SPRITE: &str = "player_a_01.png";
const PLAYER_SIZE: (f32, f32) = (144., 75.);
const PLAYER_LASER_SPRITE: &str = "player_laser_a_01.png";
const PLAYER_LASER_SIZE: (f32, f32) = (9., 54.);

const ENEMY_SPRITE: &str = "enemy_a_01.png";
const ENEMY_SIZE: (f32, f32) = (144., 75.);
const ENEMY_LASER_SPRITE: &str = "enemy_laser_a_01.png";
const ENEMY_LASER_SIZE: (f32, f32) = (17., 55.);

const EXPLOSION_SHEET: &str = "explo_a_sheet.png";
const EXPLOSION_LEN: usize = 16;

const SPRITE_SCALE: f32 = 0.5;

const PLAYER_RESPAWN_DELAY: f64 = 2.;
const PLAYER_INVINCIBLE_TIME: f32 = 1.5;
const ENEMY_MAX: u32 = 2;
const FORMATION_MEMBERS_MAX: u32 = 2;
const SCOREBOARD_FONT_SIZE: f32 = 40.;
const SCOREBOARD_TEXT_PADDING: Val = Val::Px(5.0);
const SCORE_COLOR: Color = Color::srgb(1.0, 0.5, 0.5);
const TEXT_COLOR: Color = Color::srgb(0.5, 0.5, 0.5);
const BACKGROUND_IMAGE : &str = "background.png";

#[derive(Resource)]
struct ExplosionSound(Handle<AudioSource>);

#[derive(Resource)]
pub struct PlayerShootSound(Handle<AudioSource>);

#[derive(Resource)]
struct Scoreboard {
    score: usize,
}

#[derive(Resource)]
pub struct WinSize {
    pub w: f32,
    pub h: f32,
}

#[derive(Resource)]
struct GameTextures {
    player: Handle<Image>,
    player_laser: Handle<Image>,
    enemy: Handle<Image>,
    enemy_laser: Handle<Image>,
    explosion: Handle<TextureAtlasLayout>,
    explosion_image: Handle<Image>,
}

#[derive(Resource)]
struct EnemyCount(u32);

#[derive(Resource)]
struct PlayerState {
    on: bool,       // jugador activo
    last_shot: f64, // -1 si no ha disparado
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            on: false,
            last_shot: -1.,
        }
    }
}

impl PlayerState {
    pub fn shot(&mut self, time: f64) {
        self.on = false;
        self.last_shot = time;
    }

    pub fn spawned(&mut self) {
        self.on = true;
        self.last_shot = -1.;
    }
}

fn main() {
    run()
}

#[wasm_bindgen]
pub fn run() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.04, 0.04, 0.04)))
        .insert_resource(Scoreboard { score: 0 })
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Spade Invaders!".into(),
                resizable: true,
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(PlayerPlugin)
        .add_plugins(EnemyPlugin)
        .add_systems(Startup, setup_system)
        .add_systems(Update, movable_system)
        .add_systems(Update, player_laser_hit_enemy_system)
        .add_systems(Update, enemy_laser_hit_player_system)
        .add_systems(Update, explosion_to_spawn_system)
        .add_systems(Update, explosion_animation_system)
        .add_systems(Update, (update_scoreboard_system, close_on_esc))
        .add_systems(Update, on_window_resize)
        .run();
}

fn setup_system(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    query: Query<&Window, With<PrimaryWindow>>,
) {
    let player_shoot_sound = asset_server.load(PLAYER_SHOOT_SOUND);
    commands.insert_resource(PlayerShootSound(player_shoot_sound));

    let explosion_sound = asset_server.load(PLAYER_EXPLOSION_SOUND);
    commands.insert_resource(ExplosionSound(explosion_sound));

    // camara del juego
    commands.spawn(Camera2d);

    // insertar fondo
    commands.spawn((
        Sprite {
            image: asset_server.load(BACKGROUND_IMAGE),
            ..default()
        }, Background)
    );

    // Scoreboard
    commands.spawn((
        Text::default(),
        Node {
            position_type: PositionType::Absolute,
            top: SCOREBOARD_TEXT_PADDING,
            left: SCOREBOARD_TEXT_PADDING,
            ..default()
        },
    )).with_children(|parent| {
        parent.spawn((
            TextSpan::new("Score: "),
            TextFont {
                font_size: SCOREBOARD_FONT_SIZE,
                ..default()
            },
            TextColor(TEXT_COLOR),
        ));
        parent.spawn((
            TextSpan::new("0"),
            TextFont {
                font_size: SCOREBOARD_FONT_SIZE,
                ..default()
            },
            TextColor(SCORE_COLOR),
            ScoreText,
        ));
    });

    let Ok(primary) = query.single() else {
        return;
    };

    let win_size = WinSize { w: primary.width(), h: primary.height() };
    commands.insert_resource(win_size);

    let texture_handle = asset_server.load(EXPLOSION_SHEET);
    let layout = TextureAtlasLayout::from_grid(UVec2::splat(64), 4, 4, None, None);
    let explosion = texture_atlas_layouts.add(layout);

    let game_textures = GameTextures {
        player: asset_server.load(PLAYER_SPRITE),
        player_laser: asset_server.load(PLAYER_LASER_SPRITE),
        enemy: asset_server.load(ENEMY_SPRITE),
        enemy_laser: asset_server.load(ENEMY_LASER_SPRITE),
        explosion,
        explosion_image: texture_handle,
    };
    commands.insert_resource(game_textures);
    commands.insert_resource(EnemyCount(0));
}

pub fn movable_system(
    mut commands: Commands,
    win_size: Res<WinSize>,
    mut query: Query<(Entity, &Velocity, &mut Transform, &Movable)>,
) {
    for (entity, velocity, mut transform, movable) in query.iter_mut() {
        let translation = &mut transform.translation;
        translation.x += velocity.x * TIME_STEP * BASE_SPEED;
        translation.y += velocity.y * TIME_STEP * BASE_SPEED;

        if movable.auto_despawn {
            const MARGIN: f32 = 200.;
            if translation.y > win_size.h / 2. + MARGIN
                || translation.y < -win_size.h / 2. - MARGIN
                || translation.x > win_size.w / 2. + MARGIN
                || translation.x < -win_size.w / 2. - MARGIN
            {
                commands.entity(entity).despawn();
            }
        }
    }
}

fn collide(a_pos: Vec3, a_size: Vec2, b_pos: Vec3, b_size: Vec2) -> Option<()> {
    let a_min = a_pos.xy() - a_size / 2.0;
    let a_max = a_pos.xy() + a_size / 2.0;
    let b_min = b_pos.xy() - b_size / 2.0;
    let b_max = b_pos.xy() + b_size / 2.0;

    if a_min.x < b_max.x && a_max.x > b_min.x && a_min.y < b_max.y && a_max.y > b_min.y {
        Some(())
    } else {
        None
    }
}

fn player_laser_hit_enemy_system(
    mut commands: Commands,
    mut enemy_count: ResMut<EnemyCount>,
    mut scoreboard: ResMut<Scoreboard>,
    laser_query: Query<(Entity, &Transform, &SpriteSize), (With<Laser>, With<FromPlayer>)>,
    enemy_query: Query<(Entity, &Transform, &SpriteSize), With<Enemy>>,
) {
    let mut despawned_entities: HashSet<Entity> = HashSet::new();
    for (laser_entity, laser_tf, laser_size) in laser_query.iter() {
        if despawned_entities.contains(&laser_entity) { continue; }
        let laser_scale = laser_tf.scale.xy();
        for (enemy_entity, enemy_tf, enemy_size) in enemy_query.iter() {
            if despawned_entities.contains(&enemy_entity) || despawned_entities.contains(&laser_entity) { continue; }
            let enemy_scale = enemy_tf.scale.xy();
            if let Some(_) = collide(laser_tf.translation, laser_size.0 * laser_scale, enemy_tf.translation, enemy_size.0 * enemy_scale) {
                commands.entity(enemy_entity).despawn();
                despawned_entities.insert(enemy_entity);
                enemy_count.0 -= 1;
                commands.entity(laser_entity).despawn();
                despawned_entities.insert(laser_entity);
                commands.spawn(ExplosionToSpawn(enemy_tf.translation.clone()));
                scoreboard.score += 1;
            }
        }
    }
}

fn enemy_laser_hit_player_system(
    mut commands: Commands,
    mut player_state: ResMut<PlayerState>,
    mut player_invincible_query: Query<(Entity, &mut PlayerInvincible)>,
    time: Res<Time>,
    laser_query: Query<(Entity, &Transform, &SpriteSize), (With<Laser>, With<FromEnemy>)>,
    player_query: Query<(Entity, &Transform, &SpriteSize), With<Player>>,
) {
    for(player_entity, mut player_invincible) in player_invincible_query.iter_mut() {
        player_invincible.time_left -= time.delta_secs();
        if player_invincible.time_left <= 0. {
            commands.entity(player_entity).remove::<PlayerInvincible>();
        }
    }

    if let Ok((player_entity, player_tf, player_size)) = player_query.single() {
        let player_scale = player_tf.scale.xy();
        for (laser_entity, laser_tf, laser_size) in laser_query.iter() {
            let laser_scale = laser_tf.scale.xy();
            if let Some(_) = collide(laser_tf.translation, laser_size.0 * laser_scale, player_tf.translation, player_size.0 * player_scale) {
                if player_invincible_query.get(player_entity).is_err() {
                    commands.entity(player_entity).despawn();
                    player_state.shot(time.elapsed_secs_f64());
                    commands.entity(laser_entity).despawn();
                    commands.spawn(ExplosionToSpawn(player_tf.translation.clone()));
                    break;
                } else {
                    commands.entity(laser_entity).despawn();
                }
            }
        }
    }
}

fn close_on_esc(
    mut exit: MessageWriter<AppExit>,
    input: Res<ButtonInput<KeyCode>>,
) {
    if input.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}

fn explosion_to_spawn_system(
    mut commands: Commands,
    game_texture: Res<GameTextures>,
    query: Query<(Entity, &ExplosionToSpawn)>,
    sound: Res<ExplosionSound>,
) {
    for (explosion_spawn_entity, explosion_to_spawn) in query.iter() {
        commands.spawn((
            Sprite {
                image: game_texture.explosion_image.clone(),
                texture_atlas: Some(TextureAtlas {
                    layout: game_texture.explosion.clone(),
                    index: 0,
                }),
                ..default()
            },
            Transform::from_translation(explosion_to_spawn.0),
        )).insert(Explosion).insert(ExplosionTimer::default());

        commands.spawn((
            AudioPlayer(sound.0.clone()),
            PlaybackSettings::DESPAWN,
        ));
        commands.entity(explosion_spawn_entity).despawn();
    }
}

fn explosion_animation_system(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut ExplosionTimer, &mut Sprite), With<Explosion>>,
) {
    for (entity, mut timer, mut sprite) in query.iter_mut() {
        timer.0.tick(time.delta());
        if timer.0.just_finished() {
            if let Some(atlas) = &mut sprite.texture_atlas {
                atlas.index += 1;
                if atlas.index >= EXPLOSION_LEN {
                    commands.entity(entity).despawn();
                }
            }
        }
    }
}

fn update_scoreboard_system(
    scoreboard: Res<Scoreboard>,
    mut query: Query<&mut TextSpan, With<ScoreText>>,
) {
    if let Ok(mut span) = query.single_mut() {
        **span = scoreboard.score.to_string();
    }
}

fn on_window_resize(
    mut win_size: ResMut<WinSize>,
    mut resize_reader: MessageReader<WindowResized>,
    mut query: Query<(&mut Transform, &Sprite), With<Background>>,
    assets: Res<Assets<Image>>,
) {
    for e in resize_reader.read() {
        win_size.w = e.width;
        win_size.h = e.height;

        for (mut transform, sprite) in query.iter_mut() {
            if let Some(image) = assets.get(&sprite.image) {
                let size = image.size_f32();
                transform.scale = Vec3::new(
                    win_size.w / size.x,
                    win_size.h / size.y,
                    1.0,
                );
            }
        }
    }
}
