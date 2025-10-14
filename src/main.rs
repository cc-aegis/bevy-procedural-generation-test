#![feature(generic_const_exprs)]

mod noise;

use std::ops::{Add, Rem, Sub};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
    render::render_resource::PrimitiveTopology,
};
use bevy::prelude::AlphaMode::{AlphaToCoverage, Blend};
use rand::Rng;

// Define a "marker" component to mark the custom mesh. Marker components are often used in Bevy for
// filtering entities in queries with `With`, they're usually not queried directly since they don't
// contain information within them.
#[derive(Component)]
struct CustomUV;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_systems(Startup, setup)
        .add_systems(Update, input_handler)
        //.add_systems(Update, fade_transparency)
        .run();
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // Import the custom texture.
    let custom_texture_handle: Handle<Image> = asset_server.load("textures/array_texture.png");
    // Create and save a handle to the mesh.
    let cube_mesh_handle: Handle<Mesh> = meshes.add(create_terrain_mesh(0));
    //let water_mesh_handle: Handle<Mesh> = meshes.add(create_water(0));

    // Render the mesh with the custom texture, and add the marker.
    commands.spawn((
        Mesh3d(cube_mesh_handle),
        MeshMaterial3d(materials.add(StandardMaterial {
            //base_color_texture: Some(custom_texture_handle),
            ..default()
        })),
        CustomUV,
    ));

    /*commands.spawn((
        Mesh3d(water_mesh_handle),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.0, 0.0, 1.0, 0.1),
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        CustomUV,
    ));*/

    commands.spawn((
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::new(512.0, 512.0)))),
        MeshMaterial3d(materials.add(Color::srgba(0.0, 0.5, 1.0, 0.5))),
        Transform::from_xyz(0.0, -50.0, 0.0),
        CustomUV,
    ));

    // Transform for the camera and lighting, looking at (0,0,0) (the position of the mesh).
    let camera_transform =
        Transform::from_xyz(0.0, 80.0, 0.0).looking_at(Vec3::new(100.0, 50.0, 0.0), Vec3::Y);

    let light_transform =
        Transform::from_xyz(0.0, 500.0, 2000.0).looking_at(Vec3::new(20.0, 50.0, 0.0), Vec3::Y);

    // Camera in 3D space.
    commands.spawn((Camera3d::default(), camera_transform));

    // Light up the scene.
    commands.spawn((
        PointLight {
            shadows_enabled: true,
            ..default()
        },
        light_transform
    ));

    // Text to describe the controls.
    commands.spawn((
        Text::new("Controls:\nSpace: Change UVs\nX/Y/Z: Rotate\nR: Reset orientation"),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(12),
            ..default()
        },
    ));
}

// System to receive input from the user,
// check out examples/input/ for more examples about user input.
fn input_handler(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mesh_query: Query<&Mesh3d, With<CustomUV>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut query: Query<&mut Transform, With<CustomUV>>,
    time: Res<Time>,
) {
    if keyboard_input.just_pressed(KeyCode::Space) {
        let mesh_handle = mesh_query.single().expect("Query not successful");
        let mesh = meshes.get_mut(mesh_handle).unwrap();
        toggle_texture(mesh);
    }
    if keyboard_input.pressed(KeyCode::KeyX) {
        for mut transform in &mut query {
            transform.rotate_x(time.delta_secs() / 1.2);
        }
    }
    if keyboard_input.pressed(KeyCode::KeyY) {
        for mut transform in &mut query {
            transform.rotate_y(time.delta_secs() / 1.2);
        }
    }
    if keyboard_input.pressed(KeyCode::KeyZ) {
        for mut transform in &mut query {
            transform.rotate_z(time.delta_secs() / 1.2);
        }
    }
    if keyboard_input.pressed(KeyCode::KeyR) {
        for mut transform in &mut query {
            transform.look_to(Vec3::NEG_Z, Vec3::Y);
        }
    }
}

struct PRNG {
    seed: u16
}

impl PRNG {
    fn next(&mut self) -> u16 {
        self.seed = (self.seed >> 1) ^ ((self.seed & 1) * 46080);
        self.seed
    }
}

fn generate_height_map<const W: usize, const H: usize>(seed: u16) -> Box<[f32; W * H]> {
    let mut rng = rand::rng();
    let mut result = Box::new([0.0; W * H]);
    for y in 0..H {
        for x in 0..W {
            result[y * W + x] = rng.random::<u16>() as f32;
        }
    }
    for _iter in 0..8 {
        for y in 0..H {
            for x in 0..W {
                result[y * W + x] = 0.2 * (
                    result[y * W + x]
                        + result[y.add(1).rem(H) * W + x]
                        + result[y.wrapping_sub(1).rem(H) * W + x]
                        + result[y * W + x.add(1).rem(W)]
                        + result[y * W + x.wrapping_sub(1).rem(W)]
                )
            }
        }
    }
    dbg!(&result);
    result
}

fn generate_height_map_perlin<const W: usize, const H: usize>(seed: u16) -> Box<[f32; W * H]> {
    let mut result = Box::new([0.0; W * H]);
    for y in 0..H {
        for x in 0..W {
            result[y * W + x] = noise::layered(x as f32 / 8.0 + 1000.0, y as f32 / 8.0);
        }
    }
    result
}

fn create_terrain_mesh(seed: u16) -> Mesh {
    const SIZE: usize = 1028;

    let height_map: Box<[f32; _]> = generate_height_map_perlin::<SIZE, SIZE>(12345);

    let mut result = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);

    result.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        height_map
            .iter()
            .enumerate()
            .map(|(idx, height)| [(idx / SIZE) as f32 - 512.0, *height * 2.0 - 42.0, (idx % SIZE) as f32 - 512.0])
            .collect::<Vec<_>>(),
    );

    result.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        height_map
            .iter()
            .enumerate()
            .map(|(idx, height)| {
                let x = idx / SIZE;
                let z = idx % SIZE;
                //let color = [(idx / SIZE) as f32 / SIZE as f32, *height as f32 / 65536.0, (idx % SIZE) as f32 / SIZE as f32, 0.0];
                let color = if ((x >> 4) + (z >> 4)) & 1 == 1 {
                    [0.0, 1.0, 0.0, 0.0]
                } else {
                    [0.0, 0.5, 0.0, 0.0]
                };
                color
            })
            .collect::<Vec<_>>(),
    );

    const SIZE_U32: u32 = SIZE as u32;

    result.insert_indices(Indices::U32(
        (0..SIZE_U32 - 1)
            .flat_map(|x| (0..SIZE_U32 - 1).map(move |y| (x, y)))
            .flat_map(|(x, y)| [
                y * SIZE_U32 + x,
                y * SIZE_U32 + x + 1,
                y * SIZE_U32 + x + SIZE_U32,
                y * SIZE_U32 + x + 1,
                y * SIZE_U32 + x + SIZE_U32 + 1,
                y * SIZE_U32 + x + SIZE_U32,
            ])
            .collect()
    ));

    result.compute_normals();

    result
}

fn create_water(seed: u16) -> Mesh {
    const SIZE: usize = 1028;

    let xys = (0..SIZE)
        .flat_map(|x| (0..SIZE)
            .map(move |y| (x, y))
        );

    let mut result = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);

    result.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        xys
            .clone()
            .map(|(x, y)| [x as f32 - 512.0, -50.0, y as f32 - 512.0])
            .collect::<Vec<_>>(),
    );

    result.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        xys
            .clone()
            .map(|(x, y)| {
                [0.0, 0.0, 1.0, 0.1]
            })
            .collect::<Vec<_>>(),
    );

    const SIZE_U32: u32 = SIZE as u32;

    result.insert_indices(Indices::U32(
        (0..SIZE_U32 - 1)
            .flat_map(|x| (0..SIZE_U32 - 1).map(move |y| (x, y)))
            .flat_map(|(x, y)| [
                y * SIZE_U32 + x,
                y * SIZE_U32 + x + 1,
                y * SIZE_U32 + x + SIZE_U32,
                y * SIZE_U32 + x + 1,
                y * SIZE_U32 + x + SIZE_U32 + 1,
                y * SIZE_U32 + x + SIZE_U32,
            ])
            .collect()
    ));

    result.compute_normals();

    result
}

#[rustfmt::skip]
fn create_cube_mesh() -> Mesh {
    // Keep the mesh data accessible in future frames to be able to mutate it in toggle_texture.
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        // Each array is an [x, y, z] coordinate in local space.
        // The camera coordinate space is right-handed x-right, y-up, z-back. This means "forward" is -Z.
        // Meshes always rotate around their local [0, 0, 0] when a rotation is applied to their Transform.
        // By centering our mesh around the origin, rotating the mesh preserves its center of mass.
        vec![
            // top (facing towards +y)
            [-0.5, 0.5, -0.5], // vertex with index 0
            [0.5, 0.5, -0.5], // vertex with index 1
            [0.5, 0.5, 0.5], // etc. until 23
            [-0.5, 0.5, 0.5],
            // bottom   (-y)
            [-0.5, -0.5, -0.5],
            [0.5, -0.5, -0.5],
            [0.5, -0.5, 0.5],
            [-0.5, -0.5, 0.5],
            // right    (+x)
            [0.5, -0.5, -0.5],
            [0.5, -0.5, 0.5],
            [0.5, 0.5, 0.5], // This vertex is at the same position as vertex with index 2, but they'll have different UV and normal
            [0.5, 0.5, -0.5],
            // left     (-x)
            [-0.5, -0.5, -0.5],
            [-0.5, -0.5, 0.5],
            [-0.5, 0.5, 0.5],
            [-0.5, 0.5, -0.5],
            // back     (+z)
            [-0.5, -0.5, 0.5],
            [-0.5, 0.5, 0.5],
            [0.5, 0.5, 0.5],
            [0.5, -0.5, 0.5],
            // forward  (-z)
            [-0.5, -0.5, -0.5],
            [-0.5, 0.5, -0.5],
            [0.5, 0.5, -0.5],
            [0.5, -0.5, -0.5],
        ],
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![
            // Assigning the UV coords for the top side.
            [0.0, 0.2], [0.0, 0.0], [1.0, 0.0], [1.0, 0.2],
            // Assigning the UV coords for the bottom side.
            [0.0, 0.45], [0.0, 0.25], [1.0, 0.25], [1.0, 0.45],
            // Assigning the UV coords for the right side.
            [1.0, 0.45], [0.0, 0.45], [0.0, 0.2], [1.0, 0.2],
            // Assigning the UV coords for the left side.
            [1.0, 0.45], [0.0, 0.45], [0.0, 0.2], [1.0, 0.2],
            // Assigning the UV coords for the back side.
            [0.0, 0.45], [0.0, 0.2], [1.0, 0.2], [1.0, 0.45],
            // Assigning the UV coords for the forward side.
            [0.0, 0.45], [0.0, 0.2], [1.0, 0.2], [1.0, 0.45],
        ],
    )
    .with_computed_normals()
    .with_inserted_indices(Indices::U32(vec![
        0,3,1 , 1,3,2, // triangles making up the top (+y) facing side.
        4,5,7 , 5,6,7, // bottom (-y)
        8,11,9 , 9,11,10, // right (+x)
        12,13,15 , 13,14,15, // left (-x)
        16,19,17 , 17,19,18, // back (+z)
        20,21,23 , 21,22,23, // forward (-z)
    ]))
}

// Function that changes the UV mapping of the mesh, to apply the other texture.
fn toggle_texture(mesh_to_change: &mut Mesh) {
    // Get a mutable reference to the values of the UV attribute, so we can iterate over it.
    let uv_attribute = mesh_to_change.attribute_mut(Mesh::ATTRIBUTE_UV_0).unwrap();
    // The format of the UV coordinates should be Float32x2.
    let VertexAttributeValues::Float32x2(uv_attribute) = uv_attribute else {
        panic!("Unexpected vertex format, expected Float32x2.");
    };

    // Iterate over the UV coordinates, and change them as we want.
    for uv_coord in uv_attribute.iter_mut() {
        // If the UV coordinate points to the upper, "dirt+grass" part of the texture...
        if (uv_coord[1] + 0.5) < 1.0 {
            // ... point to the equivalent lower, "sand+water" part instead,
            uv_coord[1] += 0.5;
        } else {
            // else, point back to the upper, "dirt+grass" part.
            uv_coord[1] -= 0.5;
        }
    }
}

pub fn fade_transparency(time: Res<Time>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let alpha = (ops::sin(time.elapsed_secs()) / 2.0) + 0.5;
    for (_, material) in materials.iter_mut() {
        material.base_color.set_alpha(alpha);
    }
}