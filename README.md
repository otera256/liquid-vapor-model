# BevyとWGSLを用いたシミュレーション
このリポジトリは、BevyゲームエンジンとWGSLシェーダーを用いて作成したいくつかのシミュレーションを含んでいます。コンピュートシェーダーの練習を兼ねています。

Bevy公式の[compute_shader_game_of_life](https://github.com/bevyengine/bevy/blob/release-0.18.1/examples/shader/compute_shader_game_of_life.rs)の例を大いに参考にしています。

## シミュレーション一覧
### 液体-蒸気モデル (Liquid-Vapor Model)
このシミュレーションは、液体と蒸気の相転移を模倣したものです。3Blue1Brownの["Simulating and understanding phase change | Guest video by Vilas Winstein"](https://www.youtube.com/watch?v=itRV2jEtV8Q)で紹介されたモデルに基づいています。マウスカーソルを用いた温度と化学ポテンシャルの調整が可能です。

```bash
cargo run --bin liquid_vapor_model
```