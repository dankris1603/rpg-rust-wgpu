# Jogo de RPG Mundo Aberto — Port Rust + wgpu

Especificação adaptada de `CLAUDE.md` para **Rust + wgpu**, mantendo todas as mecânicas, sistemas, otimizações e milestones do projeto original.

---

# 1. Tecnologia e Estrutura

## 1.1. Ferramentas e Plataformas
- **Plataforma:** Windows (principal; portável para Linux/macOS/WebGPU graças ao `wgpu`).
- **Linguagem principal:** Rust (Edition 2021/2024, `cargo`).
- **Crates principais:**
  - **Janela e Input:** `winit`
  - **Gráficos (GPU):** `wgpu` (backend DX12/Vulkan no Windows) + shaders em **WGSL**
  - **Física:** `rapier3d` (equivalente puro-Rust ao JoltPhysics)
  - **Matemática:** `glam` (equivalente ao GLM, com SIMD)
  - **Interface de debug / Level Editor:** `egui` + `egui-wgpu` + `egui-winit` (equivalente ao Dear ImGui)
  - **Áudio procedural:** `cpal`
  - **Texturas comprimidas:** `qoi` (para o formato `EVTXQOI1`)
  - **Paralelismo:** `rayon` (para atualização de entidades e culling em CPU)
  - **Serialização / Persistência:** `bytemuck` (buffers GPU), `serde` / `bincode` (saves e levels)

## 1.2. Build Modes (Cargo Profiles & Features)
| Modo | Comando | Símbolos de debug | Ferramentas de dev (F1/F2) | Performance |
|------|---------|:---:|:---:|-------------|
| **Debug** | `cargo run` | Sim | Sim (`--features dev-tools`, padrão em debug ou explícito) | Mais lenta |
| **Development** | `cargo run --profile dev-opt --features dev-tools` | Sim | Sim | Rápida (otimizada) |
| **Release** | `cargo run --release` | Não | Não (sem `dev-tools`) | Máxima velocidade |

## 1.3. Estrutura do Projeto
```text
Game/
  Cargo.toml           # Crate principal do jogo (binário aponta para Source/Main.rs)
  Source/              # Código-fonte Rust do jogo (nomes de arquivos em PascalCase)
    Main.rs            # Ponto de entrada e event loop (winit)
    App.rs             # Estado principal, inputs, gerenciamento de cena
    Scene.rs           # Cena ativa, entidades, câmera e coleta de instâncias
    MainMenuScene.rs   # Cena do menu principal
    GameSettings.rs    # Configurações do jogo
    GameObjects/       # GameObject, PlayerObject, EnemyObject, NPCObject, PropObject, NatureObject, TerrainObject, ItemObject
    UserInterface.rs   # Estilo da HUD/menus (uistyle)
    SettingsMenu.rs    # Menu de configurações modular
    MenuAction.rs      # Ações de menu
    Item.rs            # ItemType e InventorySlot
    Minimap.rs         # Minimapa
    LevelEditor.rs     # Editor de level (F1)
    AudioSystem.rs     # Sistema de áudio procedural
    Renderer.rs        # Pipelines wgpu e instancing
    Camera.rs          # Câmera em 3ª pessoa
    RenderCulling.rs   # Frustum culling e AABB
    PhysicsLayers.rs   # Camadas de colisão
    CharacterAsset.rs  # Modelo skinado e animações
    StaticModelAsset.rs# Modelos estáticos
    TextureAsset.rs    # Texturas EVTXQOI1
    SystemInfo.rs      # Detecção de GPU/backend via wgpu::AdapterInfo
  shaders/             # Shaders WGSL
  Assets/              # Assets de origem (FBX, PNG, sons, levels)
Tools/
  AssetCooker.py       # Ferramenta de cooking de assets
Build/
  Debug/
  Development/
  Release/
```

## 1.4. Convenções em Rust
- **Composição sobre herança:** Em vez de `GameObject` com herança e ponteiros crus, usar structs de dados planas / `enum EntityKind` ou ECS leve para máxima localidade de cache.
- **Segurança explícita:** Evitar `unsafe` fora de FFI estritamente necessário; usar `bytemuck::{Pod, Zeroable}` para uniform buffers e vertex buffers.
- **Shaders WGSL:** Todo shader em `shaders/` com validação em tempo de criação de pipeline.

---

# 2. Mapeamento das Milestones

- **Milestone 01 — Fundação:** Janela `winit`, inicialização `wgpu` (DX12/Vulkan), detecção de GPU, integração `egui`, `rapier3d`, `glam`, `cpal` e `qoi` compilando e abrindo.
- **Milestone 02 — Base Jogável:** Cubo com movimento WASD + pulo (`rapier3d`), câmera em 3ª pessoa com colisão e mouse look, terreno e luz direcional do sol (com sombras).
- **Milestone 03 — Menus e Assets:** Menu principal, menu de pausa (ESC), `SettingsMenu` modular e carregamento de texturas UI (`EVTXQOI1`).
- **Milestone 04 — Personagem Animado:** Skinning na GPU (matrizes de ossos em storage/uniform buffer) e animações importadas do Asset Cooker.
- **Milestone 05 — Combate, Itens e Inventário:** Ataque, vida/XP, HUD, coleta com `E`, inventário em `egui`/renderer 2D e troca de armaduras.
- **Milestone 06 — Inimigos com IA:** Patrulha, perseguição, agressividade, diferença de nível (5+), barras de vida e drops.
- **Milestone 07 e 08 — Cenário e Level Editor (F1):** Instancing de árvores/props, terraformagem com brush, erosão procedural e persistência binária.
- **Milestone 09 — Minimapa e Bússola:** Render-to-texture top-down uma vez no load, minimapa radial na HUD e bússola estilo Skyrim.
- **Milestone 10 e 11 — Otimizações (GPU + CPU):** Frustum culling (BVH em `rayon` ou compute shader), 3 Shadow Cascades, GPU Instancing, Billboards de 4 vistas, grama procedural via Compute Shader com dithering, mipmaps e loading screen.
- **Milestone 12, 13 e 14 — Quests/NPCs, Áudio Procedural (`cpal`) e Polimento (`egui` + pós-processamento WGSL: Fresnel, SSAO, Bloom, DoF, Fog, Skybox dinâmico).**
