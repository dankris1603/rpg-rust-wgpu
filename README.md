# RPG Mundo Aberto — Rust + wgpu

> **Teste prático do curso: Masterclass Game Dev com IA** (Uniday Studio)

Este repositório é um experimento prático aplicando a metodologia da **Masterclass Game Dev com IA** — originalmente especificada para **C++ / raylib (OpenGL) / Jolt / Dear ImGui** — realizando o port completo para **Rust + `wgpu` (Vulkan / DirectX 12)** com foco em ganho de desempenho na GPU, *instancing* nativo e desenvolvimento incremental por milestones.

---

## Objetivo do Teste Prático

- Validar a viabilidade de portar uma engine de RPG 3D de mundo aberto criada com auxílio de IA para **Rust + `wgpu`**.
- Comparar a fluidez e o *throughput* gráfico ao sair do OpenGL (`raylib`) para uma API moderna (`wgpu` sobre Vulkan/DX12), utilizando **GPU Instancing**, **Cascade Shadow Maps (3 cascades)** e **GPU Skinning** em **WGSL**.
- Manter a mesma organização de pastas, convenções e milestones do projeto original (`CLAUDE.md` → `CLAUDE_RUST.md`).

---

## Stack Atual

- **Linguagem:** Rust
- **Gráficos & Shaders:** `wgpu` (Vulkan / DX12) + **WGSL**
- **Janela & Input:** `winit`
- **Matemática:** `glam`
- **Buffers GPU:** `bytemuck`
- **Assíncrono / Logs:** `pollster`, `log`, `env_logger`
- **Ferramentas:** Python (`Tools/AssetCooker.py` — especificação do formato binário `EVCHSKN1`)

---

## Progresso das Milestones

- [x] **Milestone 01 — Estrutura do Projeto:** Arquitetura espelhada em `Game/Source/` (`PascalCase`), detecção de GPU/backend e pipeline `wgpu` inicializado.
- [x] **Milestone 02 — Jogo "Base" + Sombras:** Movimento `WASD` + corrida (`Shift`) + pulo (`Espaço`), câmera em 3ª pessoa, *GPU instancing* de 400 árvores, toggle de VSync (`V`) e **Cascade Shadow Maps (3 cascades com PCF 3×3 e texel snapping)**.
- [x] **Milestone 03 — Menu Inicial e de Pausa:** Renderizador 2D nativo em WGSL (`shaders/ui.wgsl`), Menu Principal com câmera orbital, Menu de Pausa (`ESC`) e Menu de Configurações modular (Fullscreen, Qualidade das Sombras, VSync, Sensibilidade e Volume).
- [x] **Milestone 04 — Personagem com Animações:** Formato binário `EVCHSKN1` e **GPU Skinning** em WGSL (`skinned.wgsl` / `skinned_shadow.wgsl`), com animações de `Idle`, `Walk`, `Run`, `Jump` e `Attack` + sombras articuladas.
- [x] **Milestone 05 — Vida, XP, Ataques, Itens e Inventário:** HUD de Vida/XP/Nível/Ouro, coleta no chão (`E`), ataque com clique esquerdo, arma visível na mão, troca de visual por armadura e inventário (`Tab`) com seleção, movimentação, uso de poções, equipamento e drop.
- [x] **Milestone 06 — Inimigos (IA, Animações e Combate):** 200 inimigos configuráveis (`Flying`, `Blob`, `Big`) com patrulha, perseguição, agressividade, diferença de nível (5+), reset na morte do player, barras de vida acima da cabeça (com culling atrás da câmera) e drops de XP/ouro/itens.
- [x] **Milestone 07 — Cenário:** 12 variantes de natureza e props (`NatureKind` inspirado no `Stylized Nature MegaKit`) com *GPU instancing* e colisão cilíndrica apenas nas árvores.
- [x] **Milestone 08 — Level Editor (F1):** Câmera livre (`RMB + WASD/QE`), terraformagem com brush (`LMB`/`Ctrl+LMB`/Scroll), geração procedural fBm + erosão hidráulica/térmica, preview e placement de props/mobs/itens, menu de contexto (botão direito), distribuição de 50 áreas de mobs e persistência binária (`EVLVL1` em `Assets/level.evlvl1`).
- [x] **Milestone 09 — Minimapa e Bússola:** Bússola estilo Skyrim no topo da HUD, minimapa radial (`60m`), mapa completo (`M`) com snapshot top-down estático, tooltips, indicadores cardeais e marcador de destino clicável.
- [x] **Milestones 10 e 11 — Otimizações (Culling + LOD):** Frustum culling (`RenderCulling.rs`), culling por distância, **3 níveis de LOD** em `NatureObject` (`High`, `Medium`, `Billboard`) e culling/overlap otimizado nos Shadow Cascades.
- [x] **Milestone 12 — Quests e NPCs:** 5 NPCs interativos (`E`), geração de quests aleatórias, HUD lateral da quest, marcadores na bússola (vermelho até o inimigo, dourado até o NPC) e aba `NPCs` no Level Editor (`F1`).
- [ ] **Milestones 13+ — Áudio Procedural (`cpal`) e Pós-processamento WGSL (Fresnel, SSAO, Bloom, DoF, Fog, Skybox dinâmico).**

---

## Estrutura de Pastas

```text
├── CLAUDE.md                 # Especificação original (C++ / raylib)
├── CLAUDE_RUST.md            # Especificação adaptada para Rust + wgpu
├── Lista de Otimizações.pdf  # Guia de otimizações do curso
├── Resumo da Masterclass.pdf # Guia metodológico do curso
├── Game/
│   ├── Cargo.toml
│   ├── Source/               # Código-fonte Rust (Main.rs, App.rs, Scene.rs, Renderer.rs, GameObjects/, etc.)
│   ├── shaders/              # Shaders WGSL (world, shadow, skinned, skinned_shadow, ui)
│   └── Assets/               # Assets do projeto
├── Tools/
│   └── AssetCooker.py        # Ferramenta de cooking incremental
└── Build/                    # Saídas de build (Debug, Development, Release)
```

---

## Como Executar

Pré-requisitos: [Rust / Cargo](https://rustup.rs/) instalado e GPU compatível com Vulkan ou DirectX 12.

```powershell
cd Game
cargo run --release
```

### Controles
| Tecla / Ação | Função |
| :--- | :--- |
| **Clique Esquerdo** | Travar cursor / Atacar |
| **W / A / S / D** | Mover personagem |
| **Shift Esquerdo** | Correr |
| **Espaço** | Pular |
| **Scroll do Mouse** | Zoom da câmera |
| **E** | Coletar item / Falar com NPC |
| **Tab** | Abrir / fechar inventário |
| **M** | Abrir / fechar mapa do mundo |
| **V** | Alternar VSync (`ON` / `OFF`) |
| **F1** | Abrir / fechar Level Editor (modos Debug / `dev-tools`) |
| **F2** | Editor do Player — nível, vida, XP, ouro, teleporte (Debug / `dev-tools`) |
| **F3** | Monitor de Performance — FPS, timings e contadores (Debug / `dev-tools`) |
| **ESC** | Menu de pausa / Soltar cursor |
