@group(0) @binding(0) var input: texture_storage_2d<rgba32float, read>;

@group(0) @binding(1) var output: texture_storage_2d<rgba32float, write>;

@group(0) @binding(2) var<uniform> config: LiquidVaporUniforms;

struct LiquidVaporUniforms {
    liquid_color: vec4<f32>,
    temperature: f32,
    chemical_potential: f32,
    time: f32,
}

fn hash(value: u32) -> u32 {
    var state = value;
    state = state ^ 2747636419u;
    state = state * 2654435769u;
    state = state ^ (state >> 16u);
    state = state * 2654435769u;
    state = state ^ (state >> 16u);
    state = state * 2654435769u;
    return state;
}

fn randomFloat(value: u32) -> f32 {
    return f32(hash(value)) / 4294967295.0;
}

@compute @workgroup_size(8, 8, 1)
fn init(@builtin(global_invocation_id) invocation_id: vec3<u32>) {
    let location = vec2<i32>(i32(invocation_id.x), i32(invocation_id.y));

    let randomNumber = randomFloat((invocation_id.y << 16u) | invocation_id.x);
    let alive = randomNumber > 0.5;
    // Use alpha channel to keep track of cell's state
    let color = vec4(config.liquid_color.rgb, f32(alive));
    textureStore(output, location, color);
}

fn has_moleucule(location: vec2<i32>, offset_x: i32, offset_y: i32) -> i32 {
    let value: vec4<f32> = textureLoad(input, location + vec2<i32>(offset_x, offset_y));
    return i32(value.a);
}

// 四方向の隣接セルのうち、分子のあるセルの数を数える
fn count_molecule(location: vec2<i32>) -> i32 {
    return has_moleucule(location, -1,  0) +
           has_moleucule(location,  1,  0) +
           has_moleucule(location,  0, -1) +
           has_moleucule(location,  0,  1);
}

// reference: 3Blue1Brown's "Simulating and understanding phase change | Guest video by Vilas Winstein"
// URL: https://www.youtube.com/watch?v=itRV2jEtV8Q
// 並列化されたKawasaki dynamicsの一種を用いて液体-蒸気モデルをシミュレートする
@compute @workgroup_size(8, 8, 1)
fn update(@builtin(global_invocation_id) invocation_id: vec3<u32>) {
    let location = vec2<i32>(i32(invocation_id.x), i32(invocation_id.y));
    // 毎フレームすべてのピクセルの更新を行うとシミュレーションが速すぎるため、一部のみ更新する
    let time_hash = hash(u32(config.time * 1000.0));
    let seed = (invocation_id.y << 16u) | invocation_id.x;
    let randomNumber = randomFloat(seed ^ time_hash);
    if (randomNumber > 0.2) {
        let color = textureLoad(input, location);
        textureStore(output, location, color);
        return;
    }
    // 現在のセルに分子があるかどうか
    // s_(i, j)と同じ
    let current = has_moleucule(location, 0, 0);
    let flipped = 1 - current;
    // 隣接セルの分子の数を数える
    let n_molecule = count_molecule(location);
    // Delta Eを計算
    // E = - sum_over_<neighbors> s_(i, j) * s_(neighbor)
    let delta_e = -(flipped - current) * n_molecule;
    // Delta E_Cを計算
    // E_C(X) = E(X) - C * N(X)
    let delta_e_c = f32(delta_e) - config.chemical_potential * f32(flipped - current);
    let q = exp(-delta_e_c / config.temperature);
    let p = q / (1.0 + q);
    // ランダムな数を生成
    // ハッシュ値のため時刻も利用する
    let randomNumber2 = randomFloat(seed ^ time_hash + 100);
    let new_state = select(current, flipped, randomNumber2 < p);
    let color = vec4(config.liquid_color.rgb, f32(new_state));
    textureStore(output, location, color);
}

