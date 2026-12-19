# AGENTS.md — WinmeiWorld

Guia específico para agentes atuando dentro de `WinmeiWorld/`. Consulte também `../AGENTS.md` para as regras completas do ecossistema.

## 1. Limites e Arquitetura

- Depende exclusivamente de `winmei-engine` (`path = "../WinmeiEngine/crates/winmei-engine"`, `features = ["terrain", "ui"]`), `serde` e `serde_json`.
- Nunca declare versões paralelas de `wgpu`, `rapier3d`, `glam` ou `winit` — reutilize os re-exports de `winmei_engine`.
- Nunca vaze regras de RPG (vila, lança, boneco, NPC, inventário, progressão, HUD de RPG) para `WinmeiEngine`.
- Modularize novas funcionalidades em módulos dedicados sob `src/` (`state`, `controller`, `gameplay`, `render_adapter`, `ui`) sem inflar `lib.rs`.
- Evite clonar buffers pesados por frame: atualize chunks de terreno apenas quando `terrain.surface_revision()` mudar.

## 2. Assets Privados e Configuração

- Assets privados ficam exclusivamente em `../AssetsPrivados/WinmeiWorld/{source,runtime}/` (fora do Git).
- Resolução em runtime via `AssetLocator` (`WINMEI_WORLD_ASSETS_DIR`, `--assets-dir`, `config/local.toml` ignorado no Git, ou `./assets` ao lado do executável).
- Nunca versione `config/local.toml`, `.env`, segredos ou caminhos absolutos de máquina.

## 3. Validação Obrigatória

```powershell
cargo test --locked
cargo test --release --locked
cargo test --test gpu_winmei_world_village --locked -- --ignored
cargo tree -d
powershell.exe -NoProfile -ExecutionPolicy Bypass -File ../WinmeiEngine/scripts/check_hygiene.ps1 -RepoPath .
```

- Padrão de testes FIRST: `deve_<comportamento>_quando_<condicao>`.
- Validação manual em janela real deve ser reportada como `PENDING` até execução humana.
