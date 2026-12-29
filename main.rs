use macroquad::prelude::*;

const W: i32 = 64;
const H: i32 = 32;
const D: i32 = 64;
const CHUNK: i32 = 16;

const AIR: u8 = 0;
const DIRT: u8 = 1;
const GRASS: u8 = 2;
const COBBLE: u8 = 3;
const WOOD: u8 = 4;
const LEAVES: u8 = 5;

const HOTBAR: [(u8, &str); 4] = [(DIRT, "Dirt"), (GRASS, "Grass"), (COBBLE, "Cobblestone"), (WOOD, "Wood")];

fn hash(x: i32, z: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(374761393) ^ (z as u32).wrapping_mul(668265263) ^ seed;
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

fn noise(x: f32, z: f32, seed: u32) -> f32 {
    let (xi, zi) = (x.floor() as i32, z.floor() as i32);
    let (fx, fz) = (x - x.floor(), z - z.floor());
    let (sx, sz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let a = hash(xi, zi, seed) * (1.0 - sx) + hash(xi + 1, zi, seed) * sx;
    let b = hash(xi, zi + 1, seed) * (1.0 - sx) + hash(xi + 1, zi + 1, seed) * sx;
    a * (1.0 - sz) + b * sz
}

// Order matters: the numbers are used by face_texture().
const BLOCK_FILES: [&str; 7] = ["dirt", "grass_top", "grass_side", "cobblestone", "wood_top", "wood_side", "leaves"];

fn face_texture(block: u8, dir_y: i32) -> usize {
    match block {
        DIRT => 0,
        GRASS if dir_y == 1 => 1,
        GRASS if dir_y == -1 => 0,
        GRASS => 2,
        COBBLE => 3,
        WOOD if dir_y != 0 => 4,
        WOOD => 5,
        _ => 6,
    }
}

async fn tex(path: &str) -> Texture2D {
    let full = format!("textures/{path}.png");
    let t = load_texture(&full).await.unwrap_or_else(|e| panic!("can't load {full}: {e}"));
    t.set_filter(FilterMode::Nearest);
    t
}

fn icon(t: &Texture2D, x: f32, y: f32, size: f32) {
    draw_texture_ex(t, x, y, WHITE, DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
}

struct World {
    blocks: Vec<u8>,
}

impl World {
    fn index(x: i32, y: i32, z: i32) -> usize {
        (x + z * W + y * W * D) as usize
    }

    fn inside(x: i32, y: i32, z: i32) -> bool {
        x >= 0 && x < W && y >= 0 && y < H && z >= 0 && z < D
    }

    // Outside the sides and bottom counts as solid, so you can't fall off.
    fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if Self::inside(x, y, z) {
            self.blocks[Self::index(x, y, z)]
        } else if y >= H {
            AIR
        } else {
            COBBLE
        }
    }

    fn set(&mut self, x: i32, y: i32, z: i32, b: u8) {
        if Self::inside(x, y, z) {
            self.blocks[Self::index(x, y, z)] = b;
        }
    }

    fn surface(&self, x: i32, z: i32) -> i32 {
        (0..H).rev().find(|&y| self.get(x, y, z) != AIR).unwrap_or(0)
    }

    fn generate(seed: u32) -> World {
        let mut w = World { blocks: vec![AIR; (W * H * D) as usize] };
        for x in 0..W {
            for z in 0..D {
                let n = noise(x as f32 / 20.0, z as f32 / 20.0, seed) * 10.0
                    + noise(x as f32 / 7.0, z as f32 / 7.0, seed ^ 99) * 3.0;
                let top = 8 + n as i32;
                for y in 0..=top {
                    let b = if y == top { GRASS } else if y > top - 4 { DIRT } else { COBBLE };
                    w.set(x, y, z, b);
                }
            }
        }
        for x in 3..W - 3 {
            for z in 3..D - 3 {
                if hash(x, z, seed ^ 0xBEEF) > 0.988 {
                    let base = w.surface(x, z);
                    if w.get(x, base, z) != GRASS {
                        continue;
                    }
                    for dx in -2..=2i32 {
                        for dz in -2..=2i32 {
                            for dy in 3..=5 {
                                if dx.abs() + dz.abs() + (dy - 4i32).abs() <= 3 {
                                    w.set(x + dx, base + dy, z + dz, LEAVES);
                                }
                            }
                        }
                    }
                    for dy in 1..=4 {
                        w.set(x, base + dy, z, WOOD);
                    }
                }
            }
        }
        w
    }

    // Build meshes for one 16x16 column, only for faces that touch air.
    fn mesh_chunk(&self, cx: i32, cz: i32, textures: &[Texture2D]) -> Vec<Mesh> {
        let faces: [([i32; 3], [[f32; 3]; 4], f32); 6] = [
            ([0, 1, 0], [[0., 1., 0.], [1., 1., 0.], [1., 1., 1.], [0., 1., 1.]], 1.0),
            ([0, -1, 0], [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]], 0.5),
            ([1, 0, 0], [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]], 0.8),
            ([-1, 0, 0], [[0., 0., 0.], [0., 1., 0.], [0., 1., 1.], [0., 0., 1.]], 0.8),
            ([0, 0, 1], [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]], 0.65),
            ([0, 0, -1], [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]], 0.65),
        ];
        let mut meshes = Vec::new();
        let mut buffers: Vec<(Vec<Vertex>, Vec<u16>)> = vec![Default::default(); textures.len()];
        for y in 0..H {
            for z in cz * CHUNK..(cz + 1) * CHUNK {
                for x in cx * CHUNK..(cx + 1) * CHUNK {
                    let b = self.get(x, y, z);
                    if b == AIR {
                        continue;
                    }
                    for (dir, corners, shade) in faces.iter() {
                        if self.get(x + dir[0], y + dir[1], z + dir[2]) != AIR {
                            continue;
                        }
                        let t = face_texture(b, dir[1]);
                        let (vertices, indices) = &mut buffers[t];
                        let s = shade * (0.9 + 0.1 * hash(x + y * 71, z, 7));
                        let c = Color::new(s, s, s, 1.0);
                        let start = vertices.len() as u16;
                        for p in corners {
                            let (u, v) = if dir[1] != 0 {
                                (p[0], p[2])
                            } else if dir[0] != 0 {
                                (p[2], 1.0 - p[1])
                            } else {
                                (p[0], 1.0 - p[1])
                            };
                            vertices.push(Vertex::new(
                                x as f32 + p[0], y as f32 + p[1], z as f32 + p[2], u, v, c,
                            ));
                        }
                        indices.extend([0u16, 1, 2, 0, 2, 3].iter().map(|i| start + i));
                        // Stay under macroquad's per-draw-call limit.
                        if indices.len() >= 4800 {
                            meshes.push(Mesh {
                                vertices: std::mem::take(vertices),
                                indices: std::mem::take(indices),
                                texture: Some(textures[t].clone()),
                            });
                        }
                    }
                }
            }
        }
        for (t, (vertices, indices)) in buffers.into_iter().enumerate() {
            if !indices.is_empty() {
                meshes.push(Mesh { vertices, indices, texture: Some(textures[t].clone()) });
            }
        }
        meshes
    }

    fn collides(&self, p: Vec3) -> bool {
        let min = p - vec3(0.3, 0.0, 0.3);
        let max = p + vec3(0.3, 1.8, 0.3);
        for x in min.x.floor() as i32..=max.x.floor() as i32 {
            for y in min.y.floor() as i32..=max.y.floor() as i32 {
                for z in min.z.floor() as i32..=max.z.floor() as i32 {
                    if self.get(x, y, z) != AIR {
                        return true;
                    }
                }
            }
        }
        false
    }

    // Returns (block hit, empty cell just before it).
    fn raycast(&self, from: Vec3, dir: Vec3) -> Option<(IVec3, IVec3)> {
        let mut last = from.floor().as_ivec3();
        for i in 0..300 {
            let cell = (from + dir * (i as f32 * 0.02)).floor().as_ivec3();
            if World::inside(cell.x, cell.y, cell.z) && self.get(cell.x, cell.y, cell.z) != AIR {
                return Some((cell, last));
            }
            last = cell;
        }
        None
    }
}

fn spawn(world: &World) -> Vec3 {
    let (x, z) = (W / 2, D / 2);
    vec3(x as f32 + 0.5, world.surface(x, z) as f32 + 1.01, z as f32 + 0.5)
}

fn conf() -> Conf {
    Conf { window_title: "Cubestead".to_owned(), window_width: 1100, window_height: 700, ..Default::default() }
}

#[macroquad::main(conf)]
async fn main() {
    let mut world = World::generate(macroquad::miniquad::date::now() as u32);
    let mut textures = Vec::new();
    for name in BLOCK_FILES {
        textures.push(tex(&format!("blocks/{name}")).await);
    }
    let crosshair = tex("ui/crosshair").await;
    let heart_full = tex("ui/heart_full").await;
    let heart_half = tex("ui/heart_half").await;
    let heart_empty = tex("ui/heart_empty").await;
    let slot_tex = tex("hotbar/slot").await;
    let selected_tex = tex("hotbar/selected").await;
    let n = W / CHUNK;
    let mut chunks: Vec<Vec<Mesh>> = (0..n * n).map(|i| world.mesh_chunk(i % n, i / n, &textures)).collect();

    let mut pos = spawn(&world);
    let (mut yaw, mut pitch) = (0.0f32, 0.0f32);
    let mut vy = 0.0f32;
    let mut on_ground = false;
    let mut peak = pos.y;
    let mut health: i32 = 20;
    let mut regen = 0.0f32;
    let mut selected = 0usize;
    let mut grabbed = true;
    set_cursor_grab(true);
    show_mouse(false);

    loop {
        let dt = get_frame_time().min(0.05);

        if is_key_pressed(KeyCode::Escape) {
            grabbed = !grabbed;
            set_cursor_grab(grabbed);
            show_mouse(!grabbed);
        }
        let look = mouse_delta_position();
        if grabbed {
            yaw -= look.x * 2.0;
            pitch = (pitch + look.y * 2.0).clamp(-1.55, 1.55);
        }

        // Movement
        let forward = vec3(yaw.cos(), 0.0, yaw.sin());
        let right = vec3(-yaw.sin(), 0.0, yaw.cos());
        let mut wish = Vec3::ZERO;
        if is_key_down(KeyCode::W) { wish += forward; }
        if is_key_down(KeyCode::S) { wish -= forward; }
        if is_key_down(KeyCode::D) { wish += right; }
        if is_key_down(KeyCode::A) { wish -= right; }
        let step = wish.normalize_or_zero() * 5.0 * dt / 4.0;
        if is_key_down(KeyCode::Space) && on_ground {
            vy = 8.0;
        }
        for _ in 0..4 {
            for axis in [vec3(step.x, 0.0, 0.0), vec3(0.0, 0.0, step.z)] {
                if !world.collides(pos + axis) {
                    pos += axis;
                }
            }
            vy = (vy - 25.0 * dt / 4.0).max(-30.0);
            let down = vec3(0.0, vy * dt / 4.0, 0.0);
            if !world.collides(pos + down) {
                pos += down;
                on_ground = false;
                peak = peak.max(pos.y);
            } else {
                if vy < 0.0 {
                    // Fall damage: anything over 3 blocks hurts.
                    health -= (peak - pos.y - 3.0).max(0.0) as i32;
                    peak = pos.y;
                    on_ground = true;
                }
                vy = 0.0;
            }
        }

        regen += dt;
        if regen >= 4.0 {
            regen = 0.0;
            health = (health + 1).min(20);
        }
        if health <= 0 || is_key_pressed(KeyCode::R) {
            pos = spawn(&world);
            peak = pos.y;
            vy = 0.0;
            health = 20;
        }

        // Hotbar
        for (i, key) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4].iter().enumerate() {
            if is_key_pressed(*key) { selected = i; }
        }
        let wheel = mouse_wheel().1;
        if wheel > 0.0 { selected = (selected + 3) % 4; }
        if wheel < 0.0 { selected = (selected + 1) % 4; }

        // Break and place
        let eye = pos + vec3(0.0, 1.62, 0.0);
        let dir = vec3(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
        let target = world.raycast(eye, dir);
        if let Some((hit, before)) = target {
            let mut changed = None;
            if grabbed && is_mouse_button_pressed(MouseButton::Left) {
                world.set(hit.x, hit.y, hit.z, AIR);
                changed = Some(hit);
            } else if grabbed && is_mouse_button_pressed(MouseButton::Right)
                && World::inside(before.x, before.y, before.z)
            {
                world.set(before.x, before.y, before.z, HOTBAR[selected].0);
                if world.collides(pos) {
                    world.set(before.x, before.y, before.z, AIR); // don't bury yourself
                } else {
                    changed = Some(before);
                }
            }
            if let Some(c) = changed {
                // Rebuild this chunk, plus neighbours if the block is on a border.
                for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (x, z) = (c.x + dx, c.z + dz);
                    if x >= 0 && x < W && z >= 0 && z < D {
                        let (cx, cz) = (x / CHUNK, z / CHUNK);
                        chunks[(cx + cz * n) as usize] = world.mesh_chunk(cx, cz, &textures);
                    }
                }
            }
        }

        // 3D
        clear_background(Color::from_rgba(135, 190, 235, 255));
        set_camera(&Camera3D {
            position: eye,
            target: eye + dir,
            up: vec3(0.0, 1.0, 0.0),
            fovy: 70f32.to_radians(),
            ..Default::default()
        });
        for mesh in chunks.iter().flatten() {
            draw_mesh(mesh);
        }
        if let Some((hit, _)) = target {
            draw_cube_wires(hit.as_vec3() + Vec3::splat(0.5), Vec3::splat(1.01), BLACK);
        }

        // HUD
        set_default_camera();
        let (sw, sh) = (screen_width(), screen_height());
        icon(&crosshair, sw / 2.0 - 12.0, sh / 2.0 - 12.0, 24.0);

        let slot = 56.0;
        let left = sw / 2.0 - slot * 2.0;
        for (i, (block, _)) in HOTBAR.iter().enumerate() {
            let x = left + i as f32 * slot;
            let y = sh - slot - 12.0;
            icon(&slot_tex, x, y, slot);
            icon(&textures[face_texture(*block, 0)], x + 12.0, y + 12.0, 32.0);
            if i == selected {
                icon(&selected_tex, x, y, slot);
            }
            draw_text(&(i + 1).to_string(), x + 5.0, y + 16.0, 18.0, WHITE);
        }
        draw_text(HOTBAR[selected].1, left, sh - slot - 46.0, 22.0, WHITE);

        for i in 0..10 {
            let x = left + i as f32 * 18.0;
            let y = sh - slot - 34.0;
            let heart = match health - i * 2 {
                h if h >= 2 => &heart_full,
                1 => &heart_half,
                _ => &heart_empty,
            };
            icon(heart, x, y, 18.0);
        }

        if !grabbed {
            draw_text("Paused - press Esc to resume", sw / 2.0 - 160.0, sh / 2.0 - 40.0, 30.0, WHITE);
        }
        next_frame().await;
    }
}
