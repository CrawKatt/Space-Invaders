use crate::components::{FromPlayer, Laser, Movable, Player, PlayerInvincible, SpriteSize, Velocity};
use crate::{GameTextures, PlayerState, WinSize, PLAYER_INVINCIBLE_TIME, PLAYER_LASER_SIZE, PLAYER_RESPAWN_DELAY, PLAYER_SIZE, SPRITE_SCALE, PlayerShootSound, movable_system};

use bevy::prelude::*;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(PlayerState::default())
            .add_systems(Update, player_spawn_system)
            .add_systems(Update, player_keyboard_event_system)
            .add_systems(Update, player_fire_system)
            .add_systems(Update, restrict_border_system.after(movable_system));
    }
}

// Evita que el jugador se salga de la pantalla
fn restrict_border_system(
    win_size: Res<WinSize>,
    mut query: Query<(&mut Transform, &SpriteSize), With<Player>>,
) {
    if let Ok((mut transform, sprite_size)) = query.single_mut() {
        let (win_w, win_h) = (win_size.w, win_size.h);
        let sprite_half_w = (sprite_size.0.x * SPRITE_SCALE) / 2.0;
        let sprite_half_h = (sprite_size.0.y * SPRITE_SCALE) / 2.0;

        let translation = &mut transform.translation;

        let x_min = -win_w / 2.0 + sprite_half_w;
        let x_max = win_w / 2.0 - sprite_half_w;
        translation.x = translation.x.clamp(x_min, x_max);

        let y_min = -win_h / 2.0 + sprite_half_h;
        let y_max = win_h / 2.0 - sprite_half_h;
        translation.y = translation.y.clamp(y_min, y_max);
    }
}

fn player_spawn_system(
    mut commands: Commands,
    mut player_state: ResMut<PlayerState>,
    time: Res<Time>,
    game_textures: Res<GameTextures>,
    win_size: Res<WinSize>,
) {
    let now = time.elapsed_secs_f64();
    let last_shot = player_state.last_shot;

    if !player_state.on && (last_shot == -1. || now > last_shot + PLAYER_RESPAWN_DELAY) {
        let bottom = -win_size.h / 2.;
        commands
            .spawn((
                Sprite {
                    image: game_textures.player.clone(),
                    ..default()
                },
                Transform {
                    translation: Vec3::new(
                        0.,
                        bottom + PLAYER_SIZE.1 / 2. * SPRITE_SCALE + 5.,
                        10.,
                    ),
                    scale: Vec3::new(SPRITE_SCALE, SPRITE_SCALE, 1.),
                    ..Default::default()
                },
            ))
            .insert(Player)
            .insert(SpriteSize::from(PLAYER_SIZE))
            .insert(Movable {
                auto_despawn: false,
            })
            .insert(Velocity { x: 0., y: 0. })
            .insert(PlayerInvincible {
                time_left: PLAYER_INVINCIBLE_TIME,
                invincible: true,
            });

        player_state.spawned();
    }
}

fn player_fire_system(
    mut commands: Commands,
    kb: Res<ButtonInput<KeyCode>>,
    game_textures: Res<GameTextures>,
    query: Query<&Transform, With<Player>>,
    sound: Res<PlayerShootSound>
) {
    if let Ok(player_tf) = query.single() {
        if kb.just_pressed(KeyCode::Space) {
            let (x, y) = (player_tf.translation.x, player_tf.translation.y);
            let x_offset = PLAYER_SIZE.0 / 2. * SPRITE_SCALE - 5.;

            let mut spawn_laser = |x_offset: f32| {
                commands
                    .spawn((
                        Sprite {
                            image: game_textures.player_laser.clone(),
                            ..default()
                        },
                        Transform {
                            translation: Vec3::new(x + x_offset, y + 15., 0.),
                            scale: Vec3::new(SPRITE_SCALE, SPRITE_SCALE, 1.),
                            ..Default::default()
                        },
                    ))
                    .insert(Laser)
                    .insert(FromPlayer)
                    .insert(SpriteSize::from(PLAYER_LASER_SIZE))
                    .insert(Movable { auto_despawn: true })
                    .insert(Velocity { x: 0., y: 1. });
            };

            spawn_laser(x_offset);
            spawn_laser(-x_offset);
            commands.spawn((
                AudioPlayer(sound.0.clone()),
                PlaybackSettings::default(),
            ));
        }
    }
}

fn player_keyboard_event_system(
    kb: Res<ButtonInput<KeyCode>>,
    mut query: Query<&mut Velocity, With<Player>>,
) {
    // funciones para el eje X (izquierda y derecha)
    if let Ok(mut velocity) = query.single_mut() {
        velocity.x = if kb.pressed(KeyCode::KeyA) {
            -0.8
        } else if kb.pressed(KeyCode::KeyD) {
            0.8
        } else {
            0.
        }
    }

    // funciones para el eje Y (arriba y abajo)
    if let Ok(mut velocity) = query.single_mut() {
        velocity.y = if kb.pressed(KeyCode::KeyW) {
            0.5
        } else if kb.pressed(KeyCode::KeyS) {
            -0.5
        } else {
            0.
        }
    }
}
