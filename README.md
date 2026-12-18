# WinmeiWorld

Jogo RPG single-player (vila inicial) construído exclusivamente sobre `winmei-engine` (`features = ["terrain", "ui"]`).

## Configuração de Assets Privados
Defina a variável de ambiente `WINMEI_WORLD_ASSETS_DIR` apontando para `AssetsPrivados\WinmeiWorld\runtime`, ou copie `config/local.toml.example` para `config/local.toml` (ignorado no Git).

## Comandos
```powershell
cargo test
cargo test --test gpu_winmei_world_village -- --ignored
cargo run
```
Controles: `WASD` movimentação, `Space` pulo, `E` coletar lança, `F` estocada no boneco de treino, `Esc` sair.
