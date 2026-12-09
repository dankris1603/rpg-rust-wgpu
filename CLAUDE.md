# Jogo de RPG Mundo Aberto

Um jogo de RPG de ação em **terceira pessoa**, **3D**, de **mundo aberto**, para **Windows**.

O jogador explora o mundo, enfrenta inimigos de diferentes níveis (cada um com vida, defesa e ataques próprios), encontra e coleta itens (equipamentos e armas) para evoluir seu personagem, e progride através de uma barra de experiência e uma barra de vida. Ele pode encontrar poções para recuperar vida, gerenciar um inventário, equipar armas, subir de nível, conversar com NPCs através de uma interface e receber quests — como buscar um item em determinado lugar ou eliminar uma quantidade de inimigos — que concedem recompensas ao serem concluídas.

---

# 1. Tecnologia e Estrutura

## 1.1. Ferramentas e Plataformas
- **Plataforma:** Windows (título exclusivo de Windows).
- **Linguagem principal:** C++.
  - **Compilador:** Visual Studio 2022 (MSVC), via solução `.sln`.
- **Bibliotecas externas (ThirdParty):**
  - **Gráficos:** [raylib](https://github.com/raysan5/raylib)
  - **Física:** [Jolt](https://github.com/jrouwe/joltphysics)
  - **Matemática:** [glm](https://github.com/g-truc/glm)
  - **Interface de debug:** [Dear ImGui](https://github.com/ocornut/imgui)
- **Linguagem das ferramentas (tools):** Python.

## 1.2. Build Modes
| Modo | Uso | Símbolos de debug | Ferramentas de dev (level editor etc.) | Performance |
|------|-----|:---:|:---:|-------------|
| **Debug** | Desenvolvimento | Sim | Sim | Mais lenta (símbolos) |
| **Development** | Desenvolvimento | Sim | Sim | Melhor que Debug |
| **Release** | Build final (shipping) | Não | Não | Foco em velocidade |

- **Debug** e **Development** são voltados ao desenvolvimento: contêm símbolos de debug e ferramentas extras (level design, etc.).
- **Release** é a build final que será distribuída: sem símbolos, focada em velocidade, sem ferramentas de level design. A diferença essencial para o Development é justamente a ausência dessas ferramentas.

## 1.3. Estrutura do Projeto
```
Game/
  Source/            # Código-fonte C++ do jogo
  ThirdParty/        # Bibliotecas externas (raylib, Jolt, glm, ImGui)
  Assets/            # Assets de origem (FBX, PNG, sons, levels)
  Game.vcxproj
Tools/
  AssetCooker.py     # Ferramenta de cooking de assets
Build/
  Debug/
  Development/
  Release/
  Intermediate/
    Debug/
    Development/
    Release/
Game.sln
.gitignore
```

## 1.4. Convenções de Código

**Nomenclatura:**
- **PascalCase** para nomes de classes, structs, funções e métodos.
- **camelCase** para nomes de variáveis.
- Namespaces curtos, de uma única palavra (ou abreviação), **all lower case**.
- Macros em **ALL_UPPER_CASE**.
- Nomes de arquivos sempre em **PascalCase**.
- Use include guards (`#ifndef` / `#define`) nos headers.

**Estilo de programação:**
- Mantenha o código simples e direto ao ponto.
- Não crie funções sem necessidade. Se algo pode ser feito inline e só será usado em um único lugar, deixe-o inline.
- Não use variáveis privadas com getters/setters sem um motivo claro. Prefira estruturas simples, com variáveis públicas.
- Antes de implementar um recurso, verifique se ele já existe. Foque em reusar o que já há.
- Comente apenas o que não é imediatamente claro pela leitura do código.
- Pode usar a STL (`std::string`, `std::vector`, `std::unordered_map`, etc.).
- Se algo puder ser feito com as bibliotecas padrão da linguagem, prefira essa abordagem.
- **Não use smart pointers.**

---

# 2. Estrutura do Código

Código dentro de `Game/Source/`.

## 2.1. Núcleo da Aplicação
- **Main.cpp** — Ponto de entrada do programa.
- **App.h/cpp** — Classe principal do jogo. Responsável pela janela, sistema de inputs, gerenciamento da cena ativa e execução do gameloop. Também coordena os modos de smoke test (validação headless com screenshots).
- **Scene.h/cpp** — Classe base das cenas. Cada cena contém a câmera em uso, a lista de GameObjects, a interface do jogo e o sistema de física (Jolt). Gerencia esses dados e executa a lógica de cada objeto.
- **MainMenuScene.h/cpp** — Cena do menu principal do jogo.
- **GameSettings.h** — Struct com as configurações do jogo (fullscreen, resolução, qualidade de sombras, distância da grama, sensibilidade do mouse, volumes de áudio).

## 2.2. GameObjects
- **GameObject.h/cpp** — Classe base. Cada instância representa um objeto no mundo 3D com forma, lógica e física próprias. Especializada nas classes filho dentro de `Game/Source/GameObjects/`. Expõe `Initialize`, `Update`, `Draw` e `GetWorldBounds` (AABB usado para frustum/shadow culling).

Especializações em `Game/Source/GameObjects/`:
- **PlayerObject** — Personagem principal.
- **EnemyObject** — Inimigos (configurável por tipo de monstro).
- **NPCObject** — NPCs de quests.
- **PropObject** — Props de cenário.
- **NatureObject** — Elementos de natureza (Stylized Nature MegaKit).
- **TerrainObject** — Terreno.
- **ItemObject** — Itens coletáveis no mundo.

## 2.3. Interface e Menus
- **UserInterface.h/cpp** — Fonte única de verdade para o estilo da HUD/menus (namespace `uistyle`: cores de painel, borda, acento, texto e cor reservada para dano/perigo). Todo desenho de UI deve passar por esses valores.
- **SettingsMenu.h/cpp** — Menu de configurações modular, reutilizado no menu principal e no menu de pausa.
- **MenuAction.h** — Enum das ações de menu (`StartGame`, `MainMenu`, `ExitGame`, etc.).
- **ImGuiRaylib.h/cpp** — Integração do Dear ImGui com raylib (namespace `imgui`).

## 2.4. Sistemas de Jogo
- **Item.h** — Enum `ItemType` e struct `InventorySlot`; utilidades de nome de item.
- **Minimap.h/cpp** — Minimapa. Mantém um snapshot top-down do mundo (terreno + props) renderizado uma vez ao carregar a cena; os marcadores dinâmicos (player, inimigos, itens) são recalculados apenas quando o mapa está aberto.
- **LevelEditor.h/cpp** — Editor de level (Debug/Development). Ferramentas: Terrain, Props, Enemies, Items, NPCs, Environment.
- **AudioSystem.h/cpp** — Sistema de áudio com cues procedurais (`AudioCue`).

## 2.5. Renderização e Física
- **RenderCulling.h/cpp** — Frustum culling e estruturas de aceleração (namespace `render`: `Frustum`, extração de planos, teste AABB-frustum).
- **PhysicsLayers.h/cpp** — Camadas de colisão do Jolt (namespace `physics`).

## 2.6. Assets em Runtime
- **CharacterAsset.h/cpp** — Modelo skinado do personagem + animações (formato cozido).
- **StaticModelAsset.h/cpp** — Modelos estáticos (props, itens) com bounds locais.
- **TextureAsset.h/cpp** — Carregamento das texturas no formato cozido.

## 2.7. Utilitários
- **SystemInfo.h/cpp** — Detecção da VRAM dedicada da GPU (usado para definir a qualidade inicial de sombras).

---

# 3. Tools (Ferramentas)

As ferramentas de apoio ao desenvolvimento são escritas em **Python**. A principal é o **Asset Cooker** (`Tools/AssetCooker.py`).

## 3.1. Asset Cooker
O Asset Cooker percorre os assets de origem em `Game/Assets/` (modelos 3D, texturas e sons) e os converte para formatos binários próprios que o motor lê de forma rápida. **O Asset Cooker roda como um build event.**

Responsabilidades:
- Converter modelos **FBX** para um formato binário próprio (personagem, outfits, itens, props).
- Converter **texturas** para um formato próprio otimizado (ver seção 3.2).
- Copiar/preparar os assets de **UI** (Kenney) e fontes necessárias.
- **Cooking incremental:** processa apenas o que mudou ou é novo, comparando timestamps das entradas (e do próprio cooker) com a saída.

Cada build (Debug, Development e Release) recebe, junto ao executável, uma pasta `assets` contendo os arquivos binários cozidos que apenas o motor consegue ler.

**Dependências (Python):** o cooking usa `assimpcy` (import de FBX), `Pillow` (imagens) e `numpy`. Crie um `.venv` e instale via `requirements.txt`.

## 3.2. Formato de Textura
As texturas usam um formato binário próprio (magic `EVTXQOI1`), comprimido com [QOI](https://github.com/phoboslab/qoi/blob/master/qoi.h). No jogo, elas são praticamente lidas do disco e enviadas direto para a GPU. Resolução máxima: 512 px.

## 3.3. Ferramentas In-Engine (Debug/Development)
Além das tools em Python, os modos Debug e Development contêm ferramentas desenvolvidas **dentro do próprio motor em C++** (ex.: o Level Editor). Essas ferramentas alteram a estrutura de arquivos do jogo — por exemplo, o Level Editor edita a cena e a salva em arquivo binário. Esses arquivos ficam em `Game/Assets/` (source do jogo) e são copiados para junto do executável no momento do build.

---

# 4. Assets 3D do Jogo

> **MUITO IMPORTANTE:** Os assets em FBX **não** devem ser importados diretamente como FBX no jogo. Em vez disso, use o `Tools/AssetCooker.py` para extraí-los e escrever um arquivo binário final, junto ao `.exe`, num formato que o jogo importe de forma rápida e fácil. Use **assimp** para importar os FBX. Crie um `.venv` de Python e um `requirements.txt` para as dependências.

## 4.1. Assets do Personagem
- `Game/Assets/Universal Animation Library/` e `Game/Assets/Universal Animation Library 2/` — FBXs com diversas animações (`UAL1_Standard.fbx` e `UAL2_Standard.fbx`).
- `Game/Assets/Universal Base Characters/` — Personagem base já riggado (`Superhero_Male_FullBody.fbx`), usado como personagem principal. É a skin "só de cueca", sem roupas.
- `Game/Assets/Modular Character Outfits/` — 4 modelos de outfits (usaremos `Male_Ranger.fbx` e `Male_Peasant.fbx`), já riggados. As partes individuais servem para montar os equipamentos.

## 4.2. Outros Packs de Assets
- `Game/Assets/Ultimate RPG Items Pack/` — Itens em FBX: armas (machado, espada, etc.) e poções.
- `Game/Assets/Ultimate Monsters/` — Inimigos em três categorias: **Flying**, **Blob** e **Big**. Cada categoria tem vários FBXs (um por inimigo), cada um com as animações: `Death`, `Duck`, `HitReact`, `Idle`, `Jump`, `Jump_Idle`, `Jump_Land`, `No`, `Punch`, `Run`, `Walk`, `Wave`, `Weapon`, `Yes`.
- `Game/Assets/Stylized Nature MegaKit/` — Packs de natureza (props de cenário).
- `Game/Assets/kenney_fantasy-ui-borders/` — Assets visuais da UI (bordas e painéis Kenney).

---

# 5. Milestones

## Milestone 01 — Estrutura do Projeto
Criar um "Hello World" do projeto que compile: todas as bibliotecas externas clonadas para `Game/ThirdParty/` e linkadas ao jogo. O projeto compila, abre, mas ainda não faz nada. As tools (`AssetCooker.py`) executam no build event, mas também ainda não fazem nada.

## Milestone 02 — Jogo "Base"
Uma base jogável: um cubo andando com W/A/S/D, pulando com Espaço, câmera em terceira pessoa controlável com o mouse, camera collision, sistema de terreno e sombras do sol.

## Milestone 03 — Menu Inicial e de Pausa

**Menu principal (cena própria):** por enquanto, um terreno simples com um cubo no centro e uma câmera girando ao redor dele. Deve conter:
- Título do jogo (placeholder por ora).
- Opções: **Jogar**, **Configurações** e **Sair**.
- Créditos no canto inferior esquerdo: "Uniday Studio" e a build do jogo.

**Menu de pausa (cena de gameplay):** ao apertar **ESC**, o jogo pausa e exibe um overlay escuro com as opções, nesta ordem:
1. Continuar
2. Configurações
3. Voltar para o menu principal
4. Sair do jogo (fecha o jogo)

**Menu de configurações (modular):** o mesmo menu deve ser reutilizado no menu principal e no de pausa. Opções:
- **Gráficos:** fullscreen (sim/não), qualidade das sombras e, possivelmente, resolução (por padrão, "customizado" = tamanho da janela).
- **Gameplay:** mouse look / sensibilidade do mouse.
- **Áudio:** volume (já antecipando o sistema de áudio).

**UI visual:** use os assets de `Game/Assets/kenney_fantasy-ui-borders`. Esta é a primeira utilização do Asset Cooker: faça-o pegar as imagens PNG necessárias do Kenney (resolução Double) e copiá-las para a pasta `assets` da build final, em um formato que carregue rapidamente na memória para uso na interface.

## Milestone 04 — Personagem Principal com Animações
Evoluir o Asset Cooker para ler FBX e gerar um formato próprio (na pasta `assets`, junto ao executável), permitindo importar modelos e animações e executá-los no jogo. Implemente a seção **Assets do Personagem** (4.1). O personagem principal deve ter a aparência do personagem base (standard character) e animações de: parado, andando, correndo, pulando, etc.

## Milestone 05 — Vida, XP, Ataques, Itens e Inventário
Assets de referência: `Ultimate RPG Items Pack` (armas como machado e espada, e poções).

- **Ataque:** ao clicar e segurar o botão esquerdo do mouse, o personagem ataca com animação.
- **Sistemas do personagem:** vida e experiência.
- **HUD:** interface do jogo bonita e polida, com tudo o que o RPG precisa.
- **Coleta de itens:** itens espalhados pelo chão para teste; ao se aproximar, a interface exibe o prompt para apertar **E** e coletar, enviando o item para o inventário.
- **Inventário:** abrir/fechar na interface, com slots. Permite arrastar itens entre slots, dropar, equipar, ou usar (no caso da poção).
- **Armaduras:** itens de armadura no chão para coletar e equipar, alterando o visual do personagem conforme os dois FBXs de skins disponíveis.

Lembre-se de usar o sistema de Asset Cooking.

## Milestone 06 — Inimigos (lógica + animações)
Implementar inimigos como um **único GameObject configurável** (não um GameObject por inimigo, pois são dezenas). Assets em `Ultimate Monsters`, nas categorias **Flying**, **Blob** e **Big** — todos com a mesma mecânica; mudam apenas modelo 3D, texturas e animações. Cada inimigo tem nível, vida e ataque próprios.

**Lógica de comportamento:**
- Ao spawnar, o inimigo armazena sua posição inicial.
- **Patrulha (estado padrão):** fica parado alguns segundos, anda até uma direção específica dentro de um raio próximo do spawn (raio de patrulha configurável), volta a ficar parado por ~1 segundo e repete.
- **Perseguição:** se o player chega perto, o inimigo muda para o estado de perseguir e **corre** em direção a ele. Ao alcançá-lo, alterna entre ficar parado (por um tempo aleatório) e atacar.
- **Agressividade:** cada instância tem uma chance percentual de ser agressiva. Inimigos agressivos ficam menos tempo parados e atacam com mais frequência.
- **Reset:** se o player morre, os inimigos voltam à patrulha.
- **Diferença de nível:** se o player estiver 5+ níveis acima do inimigo, este não ataca por padrão (permanece em patrulha) — mas passa a atacar se for atacado primeiro.

**Interface do inimigo:** exibir nome, nível e barra de vida acima da cabeça quando **(a)** o player estiver próximo, ou **(b)** a vida não estiver em 100% (tomou dano).

**Combate e morte:** implementar ataque e morte para player e inimigos. Ao morrer, o inimigo dropa dinheiro e experiência.

**Teste:** popular a cena de gameplay com centenas de inimigos aleatórios.

## Milestone 07 — Cenário
Importar todos os packs de natureza de `Stylized Nature MegaKit`. Para teste, spawná-los aleatoriamente pelo mapa. **Árvores precisam de colisão; o restante, não.**

## Milestone 08 — Level Editor
Disponível nos modos **Debug** e **Development**. A qualquer momento durante o gameplay, o desenvolvedor pode apertar um botão para abrir/ocultar o Level Editor (**F1**), construído com Dear ImGui.

Ao abrir o editor, o jogo é pausado (inimigos e personagem perdem os controles) e a câmera entra em **modo livre**: segurando o botão direito do mouse, é possível fazer mouse look e voar com W/A/S/D, como num motor de jogos, para posicionar a câmera livremente.

**Ferramentas:**
1. **Terraformagem:** brush para alterar a geometria do terreno. Clicar para subir o terreno, segurar **Ctrl** para abaixar/deletar; a rodinha do mouse aumenta/diminui o tamanho do brush.
2. **Props:** lista com thumbnails (uma imagem renderizada por prop). Selecionar uma prop, ver um preview sobre a superfície ao mover o mouse e clicar para adicionar. Segurar **Ctrl** e clicar numa prop existente a remove.
3. **Inimigos:** igual à ferramenta de props, mas com a lista de inimigos (exibindo o nível de cada um nas thumbnails).
4. **Itens coletáveis:** igual às anteriores, com a lista de itens.

**Persistência:** ao sair do modo de edição, as alterações são salvas nos assets do jogo e persistem entre recompilações e entre modos de build. Como o jogo está em execução durante a edição, os inimigos terão mudado de posição — por isso o editor mostra ícones representando os **spawns** dos inimigos, e há um botão para resetar todos os spawns/posições. Salva-se apenas o spawn de cada inimigo e qual inimigo é.

**Geração procedural de terreno:** na ferramenta de terreno, um header separado do ImGui para gerar o relevo do terreno proceduralmente, com parâmetros configuráveis e um botão grande de gerar. Inclua **erosão**.

**Menu de contexto (botão direito) nas listas de props, mobs e itens:**
- **Remover todos:** remove todas as instâncias daquele item no mapa.
- **Spawn procedural:** dois sliders — distância da câmera (raio da área de spawn, onde a câmera do editor está olhando) e quantidade — e um botão para spawnar aleatoriamente aquela quantidade da instância no raio especificado.

**Distribuição de mobs pelo mapa (ferramenta de mobs, F1):** perto do botão de resetar spawns, adicione:
- Um botão **Remover todos os mobs**.
- Um botão **Distribuir mobs pelo mapa** (com confirmação). Ele pega os 50 tipos de mobs, escolhe 50 áreas bem distribuídas pelo mapa (uma por tipo) e coloca 10 spawns de cada mob em sua área. O resultado: o mapa inteiro uniformemente populado, com spawns agrupados por região, cada região com um tipo de mob. O **spawn do player** deve sempre ficar perto de mobs de nível baixo, e o nível dos mobs aumenta conforme a distância em relação ao spawn inicial do player.

## Milestone 09 — Minimapa e Bússola

**Minimapa (tecla M):** abre com o mesmo layout da interface. Adicione o atalho **M** na lista de controles no canto superior direito (junto ao **Tab** do inventário). Exibe uma imagem quadrada do mapa inteiro.
- A imagem do mapa é renderizada **uma única vez** no início do jogo: uma visão top-down de todas as superfícies do terreno e das props. **Não** renderize inimigos, player ou qualquer entidade dinâmica.
- Sobre o mapa, desenha-se: um **X azul** na posição do player e **pontos** para inimigos e itens.
- **Cor dos pontos de inimigo (por nível relativo ao player):** laranja se estiver no mesmo nível; degradê de laranja para **vermelho** conforme sobe (vermelho total a partir de 5 níveis acima); degradê para **verde** conforme desce (até 5 níveis abaixo).
- **Itens:** pontos azuis.
- As posições dinâmicas (inimigos, itens) são recalculadas e desenhadas em uma imagem nova a cada abertura do mapa, para otimizar.

**Tooltips no minimapa (com o mouse sobre os pontos):**
- Ponto de inimigo: nome e nível do inimigo.
- Ponto de item: pop-up "item" com um ponto de interrogação (sem revelar qual item é).
- Ponto do player: "player".

**Bússola (topo da HUD de gameplay):** ao estilo de Skyrim, mostrando as direções pela sigla de cada ângulo (N, O, NO, etc.).

**Indicadores de direção no mapa:** ao abrir o mapa (M), exiba indicadores escritos de Norte, Sul, Leste e Oeste.

**Marcador de destino:** clicar com o botão esquerdo em uma posição do mapa cria um marcador; clicar novamente sobre ele o remove. Quando há marcador, ele aparece na bússola do gameplay, indicando ao jogador a direção a seguir.

## Milestone 10 — Otimizações Parte 1
O render está lento por excesso de objetos (milhões de triângulos). Implemente as otimizações abaixo usando uma estrutura de dados inteligente para os cálculos (ex.: BVH tree):

- **Frustum Culling:** não renderizar objetos fora do frustum da câmera (ou do frustum de cada cascade do shadow map).
- **Otimizações no Cascade Shadow:**
  - Garantir exatamente **3 cascades**: bem perto da câmera (cascade 0), distância média (cascade 1) e mapa inteiro (cascade 2).
  - Se um objeto foi inteiramente desenhado em um cascade mais próximo, não redesenhá-lo nos mais distantes (use uma aproximação, como o bounding box).
  - Não renderizar objetos **pequenos** no cascade 2: se o bounding box for menor que 2 metros. Calcule isso apenas uma vez por objeto.
- **Props pequenas distantes:** props com tamanho inferior a 2 m e **sem** física não são renderizadas quando a distância da câmera for maior que 300 metros.

## Milestone 11 — Otimizações Parte 2
- **Billboard:** como as props não têm níveis de LOD, gere para cada uma 4 imagens de billboard (vistas das 4 direções: esquerda, direita, frente e trás). Se o objeto estiver a mais de 500 metros da câmera, substitua-o pelo billboard com a textura pré-renderizada. Gere essas texturas **uma única vez** ao iniciar o jogo (para cada prop), durante o loading screen.

## Milestone 12 — Quests e NPCs
Criar um novo GameObject do tipo **NPC**. O NPC fica parado no mapa (não anda), mas o jogador pode interagir ao se aproximar.

**Interação:** pausa o jogo e abre um menu com o nome do NPC e as opções de pegar uma quest, ver o status da quest ativa, ou entregá-la se estiver concluída (para aquele NPC específico).

**Geração de quests (aleatória):** escolhe um tipo de inimigo com nível próximo ao do player (de um nível abaixo, mesmo nível ou um acima), gera uma quantidade de 3 a 10 e pede ao player que elimine essa quantidade daquele inimigo.

**HUD da quest:** ao pegar a quest, exibir continuamente o nome e o contador na lateral esquerda da interface. O contador aumenta conforme o player elimina os inimigos. Ao completar, o player retorna ao NPC e entrega a quest, ganhando **experiência e moedas**.

**Bússola:**
- Ao pegar a quest, escolha um spawn daquele inimigo no mapa e marque-o automaticamente na bússola (em **vermelho**, com a distância).
- Ao concluir o objetivo, marque na bússola a posição do **NPC** onde a quest deve ser entregue.

**Assets dos NPCs:** use as versões **femininas** dos personagens do player (o player usa as versões masculinas, nas pastas de personagem). Crie cerca de **5 NPCs** diferentes, com nomes distintos. Pode repetir modelos e também usar versões masculinas para dar mais variedade, mesmo que o player tenha skin igual à de um NPC.

**Ferramenta de NPCs no Level Editor (F1):** igual à ferramenta de itens em mecânica, mas com a lista de NPCs.

## Milestone 13 — Sons
Implemente um sistema simples e eficiente de **geração de sons procedurais (em tempo real)** para os seguintes casos:
- Passos do personagem.
- Ataque do personagem.
- Início da perseguição de cada inimigo (para o player saber que começou a ser perseguido).
- Ataque de inimigo.
- Personagem levando dano.
- Inimigo levando dano.
- Morte de inimigo.
- Morte do personagem.
- Personagem subindo de nível.
- Abrir/fechar o inventário.
- Abrir/fechar o minimapa.
- Clique em qualquer elemento da interface (menus, marcadores, etc.).
- Mouse sobre qualquer elemento clicável da interface (botões, marcadores do minimapa, etc.).

## Milestone 14 — Polimentos de UI
No menu de debug do Level Editor (**F1**) e no menu **F2**, melhore a interface: organize os painéis (estão tumultuados e desorganizados), deixe as cores e o estilo do ImGui mais modernos e minimalistas, com tema escuro, e adicione ícones onde se aplicar. Ícones: [FontAwesome](https://github.com/xo1337/FontAwesome). **Não remova nenhuma feature** — apenas organize e melhore a UI/UX.

---

# 6. Milestone Final — Polimentos (prompts individuais)

Conjunto de tarefas de polimento e correção pontuais. Itens marcados com **OK** já foram concluídos.

## 6.1. Correções Visuais e de Gameplay
- Mudar as cores do menu para deixá-las mais flat.
- A roupa do personagem, quando equipada, clipa com a malha do player.
- A rotação das armas equipadas está errada.

## 6.2. Sombras e Cascades
- **OK** — Corrigir cascade 0: a área precisa ser 3× maior (está pequena demais).
- **OK** — Corrigir a interpolação entre cascades de sombra (objetos com a sombra sumindo). O sistema que evita redesenhar um objeto já inteiramente desenhado em um cascade mais próximo falha nas bordas: às vezes o objeto sai totalmente do cascade, mas o sistema acha que ele ainda está desenhado e não o desenha no próximo, fazendo a sombra sumir e reaparecer conforme a distância. Crie uma margem/overlap (pode ser uma heurística, não precisa ser exato). O objetivo é que o objeto sempre seja desenhado na sombra, se tiver sombra.
- **OK** — Definir a qualidade inicial das sombras com base na VRAM do usuário (ex.: 2 GB → mínimo).
- **OK** — Implementar Cascade Shadow Map.

## 6.3. Performance
- **OK** — Aumentar a distância de render dos inimigos (2,5×).
- **OK** — Usar instancing para renderizar objetos iguais (principalmente props), em vez de desenhar um a um.
- **OK** — Cooking de assets incremental: processar apenas o que mudou e/ou é novo (antes reprocessava tudo do zero, mesmo sem mudanças).
- **OK** — Formato próprio e otimizado para texturas: o cooker apenas copiava as texturas em PNG. Criar um formato simples que o jogo possa praticamente ler do disco e enviar direto para a GPU. Usar [`qoi.h`](https://github.com/phoboslab/qoi/blob/master/qoi.h) para otimizar o espaço em disco.

## 6.4. Gráficos e Pós-processamento
- **OK** — Implementar um efeito Fresnel sutil no shader para melhorar o visual. Sem exageros e sem aplicar Fresnel nas áreas de sombra.
- **OK** — Pós-processamentos para melhorar o gráfico: correção de cores, depth of field, bloom, FOG e um skybox com céu dinâmico. Tudo configurável em uma nova ferramenta do Level Editor (F1).
- **OK** — Ambient occlusion estável em screen-space (estilo HBAO/SSAO).
- **OK** — Bug do bloom: aleatoriamente, por um frame, aparecia uma caixa preta em uma posição aleatória da tela (confirmado ser do bloom, pois desativá-lo evita o problema). Corrigir.

## 6.5. UI e Feedback
- **OK** — Partículas e mensagem de "level up" na tela quando o player sobe de nível.
- **OK** — Minimapa radial na HUD, mostrando as proximidades num raio de 60 m, no canto inferior esquerdo.
- **OK** — Bug: a barra de vida dos inimigos aparecia quando eles estavam atrás da câmera (não deveria).
- **OK** — Tela de loading enquanto os assets carregam ao abrir o jogo (antes ficava uma janela vazia, como se estivesse travada).

## 6.6. Sistemas de Jogo
- **OK** — Chance aleatória (~5%) dos inimigos droparem itens (aleatórios).
- **OK** — Ferramenta de desenvolvedor (F2) para pausar o jogo e editar valores do player (subir de nível, maximizar vida, etc.).
