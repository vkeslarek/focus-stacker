# Focus Stacker — Adendo: estado da arte (2020–2026) por estágio

Data: 2026-12-03. Complementa `focus-stacking-research.md` (levantamento clássico). Não substitui AD-001: a decodificação RAW continua em LibRaw com `output_bps=16`, `no_auto_bright=1`, `use_camera_wb=1`.

Pergunta do dono do produto: "existem algoritmos mais state-of-the-art, melhores para esta tarefa, e ainda fáceis de implementar/integrar?", agora sem a restrição de usar só LibRaw/libvips.

Convenções: **[verificado]** = conferido nesta sessão na fonte citada; **[memória]** = conhecimento prévio, não reconferido; **[estimativa]** = não medido. Nenhum número de benchmark deste documento foi medido por nós.

---

## 0. Resposta curta

1. **Não há, hoje, um método neural que substitua com ganho claro o pipeline clássico recomendado para stacks reais (20–100 frames, 24–61 MP, 16 bits).** A evidência mais forte é de prática: Zerene (build de 2026-05) e Helicon (8.3.11 de 2026-02; 9 beta) continuam com pirâmide + depth map; o Helicon 9 beta anuncia otimizações de engine, substacks e histograma do depth map, nenhum método neural **[verificado]**. O Photoshop não mostra mudança no Auto-Blend nas notas de versão encontradas **[verificado parcialmente; relatos de usuários são anedóticos]**.
2. **Os ganhos reais e baratos são clássicos**: (a) trocar o par "pull-push + guided filter" do depth map por um regularizador global *edge-aware* com confiança (FGS/WLS), (b) adotar OpenCV para SIFT/RANSAC/ECC/DIS em vez de escrever e validar tudo à mão.
3. **Único candidato neural que encaixa na arquitetura**: StackMFF V3 (rede de 0,16 M de parâmetros que produz pesos por pixel sobre N frames; a saída é combinação dos pixels gravados). Fica como experimento de fase 2 por licença, maturidade e falta de avaliação em macro real.
4. **Recomendação de runtime**: a v1 não precisa de runtime de inferência. Se um modelo entrar depois, usar `ort` reaproveitando o padrão de `chromors-ai`.
5. **Achado de ambiente que afeta mais que qualquer algoritmo**: esta máquina reporta **7,8 GB de RAM total** (`/proc/meminfo`), não 16 GB. O relatório anterior estimou ~4–5 GB de pico em 61 MP. Ver decisão D6.

Resumo dos vereditos:

| Estágio | Candidato SOTA | Veredito |
|---|---|---|
| 1. Agrupamento | Embedding global (DINOv2/DINOv3/CLIP/SigLIP) | **REJECT** na v1 (OPTIONAL como experimento) |
| 1. Agrupamento | NetVLAD / AnyLoc / MixVPR | **REJECT** |
| 2. Matching | ALIKED ou DISK + LightGlue (ONNX) | **OPTIONAL** (fallback atrás do trait, fase 2) |
| 2. Matching | SuperPoint + LightGlue | **REJECT** (pesos com licença restritiva) |
| 2. Matching | LoFTR / eLoFTR / RoMa / MASt3R | **REJECT** |
| 3. Resíduo local | DIS optical flow (OpenCV) | **OPTIONAL** (base para máscaras de movimento da fase 2) |
| 3. Resíduo local | RAFT / SEA-RAFT / NeuFlow | **REJECT** na v1 |
| 4. Fusão | MFIF profundo par-a-par, GAN, difusão, VAE | **REJECT** |
| 4. Fusão | StackMFF V3 como provedor de pesos | **OPTIONAL** (experimento de fase 2; atenção à licença) |
| 4. Fusão | FGS/WLS com confiança no depth map | **ADOPT** (como candidato a default, decidido por A/B contra guided filter) |
| 4. Fusão | Fast bilateral solver, TV/TGV | **OPTIONAL** |
| 4. Fusão | Graph-cut / alpha-expansion | **REJECT** |
| 5. Runtime | `ort` | **ADOPT se e quando houver modelo**; nada na v1 |
| 5. Runtime | `candle`, `burn`, `tract` | **REJECT** como runtime principal |
| 6. Bibliotecas | `opencv` para o estágio de alinhamento | **ADOPT** (decisão D2) |
| 6. Bibliotecas | crate `tiff` no lugar de `vips_tiffsave` | **REJECT** |

---

## 1. Agrupamento: descritores globais aprendidos

**Recomendação atual**: metadados → ZNCC de miniatura 32×32 muito borrada entre vizinhos → SIFT + RANSAC *similarity* nos pares ambíguos.

### 1.1 O que os modelos oferecem

| Modelo | Disponibilidade ONNX | Licença | Nota |
|---|---|---|---|
| DINOv2 ViT-S/14 | `onnx-community/dinov2-small`: `model.onnx` 88,5 MB, `model_fp16.onnx` 44,4 MB, `model_int8.onnx` 24,4 MB **[verificado]** | Apache-2.0 no modelo base **[memória]**; o card ONNX não declara licença **[verificado]** | `chromors-ai` já roda um backbone DINOv2 (Depth Anything V2 small, entrada 518 px) |
| DINOv3 ViT-S/16 | Só conversões de terceiros (`kornia/dinov3`) **[verificado]** | "DINOv3 License" própria da Meta: exige distribuir cópia do acordo, exibir "Built with DINOv3", é revogável e a Meta pode alterá-la **[verificado]** | Atrito de licença sem ganho para esta tarefa |
| CLIP / SigLIP | Existem exports ONNX **[memória]** | MIT / Apache-2.0 **[memória]** | Treinados para semântica imagem-texto |
| NetVLAD / AnyLoc / MixVPR | Variável | Variável **[não verificado]** | *Visual place recognition*: projetados para invariância a ponto de vista |

### 1.2 Um ViT pequeno é insensível a foco o bastante?

- Evidência indireta, não conclusiva. Um estudo de problemas inversos relata que features do DINOv2 permanecem alinhadas com as originais sob blur gaussiano **[verificado só no resumo da busca, arXiv 2511.16870]**. Um trabalho listado no ICML 2026 relata que blur dentro da faixa de augmentation do treino (~1 px) desloca pouco as features e blur além dessa faixa desloca muito mais **[só o abstract; tratar como incerto]**. Não encontrei avaliação específica com *defocus* real de macro.
- Na prática a pergunta é pouco relevante: comparamos **vizinhos** em miniatura de ~224 px, onde a diferença de blur entre frames adjacentes é pequena. O ZNCC borrado já resolve esse caso.

### 1.3 Por que não ajuda no caso difícil

O caso difícil do agrupamento não é "cena diferente" (ZNCC ≤ 0,55 já separa). É **dois brackets consecutivos do mesmo sujeito com enquadramento ligeiramente diferente**. Um embedding semântico é, por construção, tolerante a mudança de enquadramento e ponto de vista: ele tende a dizer "mesma cena" exatamente onde precisamos cortar. O que discrimina esse caso é **geometria** (escala relativa ∈ [0,90; 1,11], translação ≤ 10% da diagonal, monotonicidade do breathing), que a verificação SIFT/RANSAC já mede. NetVLAD/AnyLoc/MixVPR levam esse defeito ao extremo, pois são otimizados para reconhecer o mesmo lugar de pontos de vista distintos.

### 1.4 Custo

- Modelo: 44–88 MB de download, mais o runtime (seção 5).
- Tempo por imagem: ordem de milissegundos em GPU e dezenas de milissegundos em CPU para ViT-S a 224 px **[estimativa, não medido]**. Não é o gargalo; o custo real é a dependência.

**Veredito: REJECT na v1.** Ganho esperado em brackets reais: nulo a marginal; pode piorar a separação de brackets vizinhos do mesmo sujeito. Se a calibração com as pastas reais do usuário (A14) mostrar que a faixa intermediária do ZNCC chama SIFT demais, DINOv2 ViT-S (Apache-2.0) é o único candidato razoável, como **terceiro sinal** e nunca como substituto da verificação geométrica.

---

## 2. Matching de features em frames desfocados

**Recomendação atual**: SIFT (escala reduzida) + ratio test + RANSAC *similarity*, refinamento direto ECC/Gauss-Newton, ECC como fallback com poucos inliers.

### 2.1 Candidatos

| Método | Licença | ONNX | Observação |
|---|---|---|---|
| SuperPoint + LightGlue | LightGlue Apache-2.0; **SuperPoint tem licença "diferente e restritiva" que cobre os pesos** **[verificado no README do cvg/LightGlue]** | `fabio-sim/LightGlue-ONNX` (Apache-2.0), modelos pré-exportados nos releases **[verificado]** | Bloqueado para app distribuível |
| DISK + LightGlue | Apache-2.0 **[verificado]** | Idem **[verificado]** | Candidato viável |
| ALIKED + LightGlue | ALIKED BSD-3-Clause (exige reproduzir a atribuição) **[verificado]** | `fabio-sim` exporta RaCo-ALIKED (entrada de changelog de 2026-07-20); `kornia/lightglue` publica o matcher LightGlue+ para RaCo-ALIKED com K fixo (512/1024/3072) **[verificado]** | Candidato viável |
| XFeat (+ LighterGlue) | Apache-2.0 no repositório **[verificado]** | Sem export oficial; o README ainda pede contribuição de script de export; há um PR aberto da comunidade **[verificado]** | Rápido, mas menos preciso que SP+LG no MegaDepth-1500 (0,564/0,710/0,819 vs 0,591/0,738/0,841 em AUC@5/10/20, segundo o próprio README) **[verificado]** |
| LoFTR / eLoFTR | Licença do eLoFTR não confirmada nesta sessão **[incerto]** | Sem export oficial citado no README do eLoFTR **[verificado]** | Treinado em MegaDepth, "works best for outdoor scenes" **[verificado]** |
| RoMa / RoMa v2 | **[não verificado]** | **[não verificado]** | Denso, backbone DINOv2 grande; pesado para 6 GB de VRAM **[memória]** |
| MASt3R | Não-comercial (CC BY-NC-SA) **[memória]** | — | Bloqueado |

Velocidade de referência citada pelos autores do LightGlue: 150 FPS com 1024 keypoints e 50 FPS com 4096 em RTX 3080; 20 FPS com 512 keypoints em CPU i7-10700K **[verificado no README; hardware diferente do nosso]**. O export `kornia/lightglue` nota custo O(K²) no matcher **[verificado]**.

### 2.2 Ganho esperado em brackets de foco

- A força dos matchers aprendidos é *wide baseline*, mudança forte de iluminação e ponto de vista. Entre frames adjacentes de um bracket a transformação é quase identidade (escala de ~1%, poucos pixels de translação). Esse é o regime em que **métodos diretos** (ECC, correlação de fase) são os mais precisos e os mais tolerantes a blur.
- Não encontrei benchmark de matching sob *defocus*. O mais próximo é de *motion blur* (SSMB, split TOUGH do Blur-HPatches): SuperPoint+LightGlue cai de 14,86 (blur-para-nítido) para 4,25 (blur-para-blur) no limiar de 5°, enquanto RoMa v2 fica em 21,45 / 16,71 **[verificado só no resumo da busca, arXiv 2608.27181; tabela não inclui SIFT]**. Leitura: matchers esparsos aprendidos **não são** cura para blur; os densos resistem melhor, mas são os mais pesados.
- Precisão sub-pixel: detectores aprendidos tendem a localizar keypoints com menos precisão que o DoG do SIFT **[memória]**; para stacking isso importa, e o refinamento direto continua necessário de qualquer forma.

**Veredito**:
- **REJECT** como caminho padrão. O risco nº 5 do relatório anterior ("frames extremos muito desfocados têm poucos keypoints") resolve-se melhor com o refinamento direto que já estava planejado do que com outro detector.
- **OPTIONAL (fase 2)**: DISK+LightGlue ou ALIKED+LightGlue via ONNX como implementação alternativa do trait `FeatureExtractor`/`Matcher`, para stacks à mão livre em que o SIFT falhar. Só vale a pena se o runtime `ort` já estiver no app por outro motivo.
- **REJECT** SuperPoint (licença), LoFTR/eLoFTR/RoMa/MASt3R (peso, licença ou domínio de treino).

Nota de arquitetura sem custo: em stacks de tripé, tentar primeiro o ECC a partir da identidade no nível mais grosso da pirâmide e só chamar features quando a correlação não convergir. É o que o `focus-stack` faz (só ECC entre vizinhos). O SIFT continua necessário para as métricas geométricas de outlier (seção 3.1 do relatório anterior).

---

## 3. Alinhamento denso e resíduo local (outliers)

**Recomendação atual**: deslocamento residual por tile (correlação de fase com `rustfft` ou LK piramidal) em grade 16×12 com sobreposição, mais ZNCC local.

| Candidato | Prós | Contras | Veredito |
|---|---|---|---|
| RAFT / SEA-RAFT | Fluxo denso de alta qualidade em vídeo nítido; código BSD-3-Clause **[verificado para SEA-RAFT]** | Treinados em FlyingChairs/Things, Sintel, KITTI, HD1K, TartanAir, Spring **[verificado]**; termos de uso dos pesos não declarados no repositório, depende de cada dataset **[incerto]**. Sem export ONNX oficial **[verificado]**. Nunca treinados com pares de foco diferente. 6 GB de VRAM limita a resolução. Em regiões sem textura (bokeh) a rede inventa fluxo plausível | **REJECT** na v1 |
| NeuFlow v2 | Leve: >20 FPS em 512×384 num Jetson Orin Nano **[verificado]** | Mesmos problemas de domínio; licença e ONNX não confirmados | **REJECT** |
| DIS optical flow (Kroeger et al. 2016), `cv::DISOpticalFlow` no módulo principal `video` do OpenCV **[memória]** | CPU, sem pesos, sem licença de modelo, campo denso; permite checagem *forward-backward* | Também viola constância de brilho perto de bordas de profundidade | **OPTIONAL** |
| Correlação de fase por tile (atual) | Trivial, robusta a ganho, mede um vetor por tile com pico de confiança | Granularidade de tile; não delimita o objeto que se moveu | **Manter (ADOPT)** |

Pontos que valem para qualquer método:

- A decisão da v1 é **por frame** (excluir ou não). Estatísticas de tiles bastam para isso; fluxo denso só agrega valor quando existirem máscaras de movimento por região (fora de escopo na v1, fase 2 na spec).
- Diferença de foco **não é movimento**, mas parece: o bokeh de um objeto próximo cresce e invade o fundo. Todo estimador (tile, DIS, RAFT) produz resíduo falso junto a bordas de profundidade. As salvaguardas do relatório anterior continuam obrigatórias: equalizar blur do par, usar só tiles com textura nos dois frames, limiares relativos ao grupo.
- **Não** usar fluxo para deformar frames (alinhamento não rígido). Corrige paralaxe aparente, mas distorce o sujeito e mascara frames que deveriam ser excluídos. Zerene e Helicon alinham com modelo global.

**Recomendação**: manter correlação de fase por tile. Se o OpenCV for adotado (D2), `DISOpticalFlow` passa a custar zero de implementação e vira a base natural das máscaras de movimento da fase 2.

---

## 4. Fusão

**Recomendação atual**: DMap guiado em dois passes (medida de foco → índice sub-frame → confiança → mediana ponderada → pull-push → guided filter → pesos em tenda → blending multirresolução), mais PMax com seleção por atividade como método secundário.

### 4.1 MFIF profundo par-a-par (IFCNN, U2Fusion, SwinFusion, MFF-GAN, ZMFF, DeFusion, difusão)

Motivos de rejeição, todos estruturais:

1. **N > 2**: são redes de duas entradas. Para N frames o uso é fusão sequencial par-a-par, que acumula erro; é exatamente a limitação que motivou a linha StackMFF ("rather than fusing pairs iteratively") **[verificado]**.
2. **Resolução e bit depth**: os benchmarks usuais (Lytro, MFFW, MFI-WHU; 63 pares no MFIFB **[verificado]**) são imagens pequenas de 8 bits **[memória para a resolução]**. Nenhum trabalho encontrado avalia 24–61 MP em 16 bits.
3. **A saída é regredida/gerada**, não copiada. O próprio README da série StackMFF admite sobre a V1 (regressão de intensidades) que os valores "may leave the recorded range" **[verificado]**. Isso quebra a garantia que escolhemos de propósito: saída como combinação convexa dos pixels de entrada (sem overshoot, sem amplificação de ruído, tons e faixa dinâmica preservados).
4. **Difusão / generativos** (FusionDiff, DDFM, GMFF, VAEEDOF): lentos e podem alucinar detalhe. O GMFF usa difusão latente para "restaurar" regiões sem informação **[verificado]**; o VAEEDOF processa até sete imagens com um VAE destilado **[verificado]**. Inaceitável para fotografia macro, onde o detalhe é o produto.
5. **ZMFF** otimiza por imagem (zero-shot, *deep image prior*), custo de minutos por par **[memória]**.
6. **Distância sintético-real**: o próprio artigo do VAEEDOF lista dados de treino limitados e *domain gap* de datasets sintéticos como limitações do campo **[verificado no abstract]**.

**Veredito: REJECT.**

### 4.2 Redes nativas de stack: StackMFF

| Versão | O que faz | Parâmetros | Tempo por stack (RTX A6000) | Saída |
|---|---|---|---|---|
| V1 | Conv 3D, regride intensidades | 6,08 M | 0,33 s | Gerada |
| V2 | Regride índice focal contínuo por pixel e amostra o stack | 0,05 M | 0,10 s | Amostrada; sensível à ordem (−0,166 SSIM em ordem aleatória) |
| V3 | Classificação por pixel sobre N frames, rede de atenção equivariante a permutação | 0,16 M | 0,10 s (0,16 s com duas escalas) | "probability-weighted combination of the recorded values, or hard selection" |

Tudo **[verificado]** no README de `Xinzhe99/StackMFF-Series`; os tempos são em benchmarks de baixa resolução (custo computacional dado para 256×256).

Por que a V3 interessa: ela é, na prática, **uma medida de foco aprendida + um regularizador aprendido que devolvem pesos por frame**. Encaixa no nosso Passe B sem mudar nada do resto (pesos → blending multirresolução), e preserva a combinação convexa. O OpenFocus (aplicativo dos mesmos autores, "16-bit end to end") roda as StackMFF em ONNX Runtime embutido, com tiles espaciais que mantêm todos os frames focais em cada inferência **[verificado]**.

Por que não é ADOPT:

- **Licença**: o checkpoint v2.1 da V3 está sob "StackMFF V3 License", *source-available*: uso pessoal e de pesquisa é permitido; **incorporar em software distribuído fora da organização, redistribuir ou usar comercialmente exige permissão escrita**. Releases até a v2.0 eram MIT **[verificado no README de `Xinzhe99/StackMFF-V3`]**. Para uso pessoal serve; para um app distribuído, só a v2.0 MIT ou com permissão.
- **Maturidade**: "manuscript in preparation"; V3/V4 antigas nunca foram publicadas em periódico **[verificado]**.
- **Ganho não demonstrado sobre o clássico em dados reais**: o próprio README declara que, no Mobile Depth (capturas reais de celular, stacks de 12–33 frames), a margem de PSNR sobre o **GFF** (guided-filter fusion, 2013) "is not statistically significant after correction" **[verificado]**. O GFF é da mesma família do nosso método primário.
- **Sem avaliação em macro, microscopia ou ruído**; treino em stacks sintetizados a partir de imagens all-in-focus + profundidade do Depth Anything V2 **[verificado]**.
- **Memória**: cada tile precisa dos N frames ao mesmo tempo. Com 100 frames de 61 MP isso exige acesso aleatório aos frames alinhados (cache em disco de ~37 GB) ou inferência em resolução reduzida com upsampling *edge-aware* do mapa. Nosso laço atual é streaming, um frame por vez.

**Veredito: OPTIONAL, experimento de fase 2**, atrás de um trait `WeightProvider`, rodando em resolução reduzida e comparado lado a lado com o DMap guiado em stacks reais do usuário. É o único item neural deste adendo com chance real de retorno.

Redes de *depth from focus* (DFV, AiFDepthNet) são da mesma ideia com treino em stacks sintéticos pequenos e tamanhos de stack fixos **[memória]**: **REJECT**.

### 4.3 Regularizadores *edge-aware* modernos para o depth map

O ponto fraco reconhecido do método primário (risco nº 4 anterior) é o halo em descontinuidades de profundidade e o preenchimento de fundos lisos. Hoje isso é atacado em três passos separados (mediana ponderada, pull-push, guided filter). Alternativas:

| Regularizador | Ideia | Esforço em Rust | Custo | Avaliação |
|---|---|---|---|---|
| Guided filter (atual) | Modelo linear local guiado pela luminância | Baixo (~150 linhas, box filters) | O(N), muito rápido | Suporte só local: não preenche buracos grandes (daí o pull-push) e o halo tem a largura do raio |
| **FGS / WLS** (Min et al. 2014, *Fast Global Image Smoothing Based on Weighted Least Squares*) **[memória]** | Mínimos quadrados ponderados globais, resolvidos por sistemas tridiagonais 1D alternando linhas e colunas | Baixo a médio (~200 linhas; solver de Thomas por linha, paralelo com rayon) | O(N), poucas iterações | Global: **preenche e suaviza no mesmo passo**. Confiança entra por convolução normalizada, FGS(C·d)/FGS(C), o mesmo truque usado em filtros de disparidade **[memória]**. Substitui os passos 8 e 9 |
| Fast bilateral solver (Barron & Poole 2016) | Otimização no *bilateral grid*, com mapa de confiança explícito | Alto do zero (grid + gradiente conjugado pré-condicionado); zero via `cv::ximgproc::fastBilateralSolverFilter` **[memória para a assinatura]** | Memória baixa em alta resolução; artefatos de bloco se o grid for grosso | Feito para exatamente este problema (alvo ruidoso + confiança + imagem de referência). Um estudo comparativo relata que lida melhor com depth maps ruidosos, porém é lento **[verificado só no resumo da busca]** |
| Domain transform (Gastal & Oliveira 2011), `dtFilter` no ximgproc **[memória]** | Filtro recursivo 1D com distância geodésica | Baixo | O(N) | Qualidade próxima do FGS; variante com solver (Bapat & Frahm, CVPR 2019) |
| TV / TGV ponderada por borda (primal-dual) | Energia convexa: termo de dados com confiança + variação total atenuada em bordas do guia | Médio (~150 linhas, 200–500 iterações) | Segundos em meia resolução **[estimativa]** | Mapas suaves por partes com bordas nítidas; bom candidato a GPU depois |
| Graph-cut / alpha-expansion | Rotulagem MRF discreta | Alto | Proibitivo com ~100 rótulos, mesmo em 1/4 de resolução | **REJECT**. O rótulo aqui é ordenado e contínuo; as formulações convexas acima servem melhor |

**Veredito: ADOPT FGS/WLS com confiança como candidato a default**, mantendo o guided filter como alternativa atrás de um trait `DepthRegularizer`. Os dois são pequenos; a escolha final deve sair de A/B em stacks reais. Expectativa **[não medida]**: FGS melhor em fundos lisos extensos e com menos vazamento em bordas fracas; guided filter mais previsível localmente. Fast bilateral solver e TV: **OPTIONAL**, se o A/B ainda mostrar halos.

### 4.4 Melhorias clássicas recentes e prática atual

- **O halo de borda de profundidade tem causa física**: junto a um objeto próximo, o fundo nunca aparece nítido em nenhum frame, porque o blur do primeiro plano o cobre. Nenhum regularizador recupera informação que não existe. O que as ferramentas fazem é escolher o lado menos feio e oferecer retoque.
- **Prática corrente no Zerene**: DMap como base e PMax como fonte de retoque nas regiões problemáticas; o programa não combina os dois automaticamente **[verificado em fóruns e tutoriais; fontes sem data clara]**. *Slabbing* (empilhar sub-stacks e depois empilhar os resultados) é usado acima de ~30 frames para facilitar o retoque **[verificado, relato de usuário]**.
- **Helicon 9 beta**: diálogo de renderização em substacks com sobreposição, histograma do depth map, seleção de substack no preview, saída reaproveitável como fonte de retoque **[verificado]**. Métodos A/B/C permanecem.
- **Híbrido automático DMap + PMax** (proposta nossa, não é literatura): usar o resultado PMax apenas onde a confiança do DMap é baixa ou perto de descontinuidades de d(x), via os mesmos pesos multirresolução. Reproduz o retoque manual do Zerene. Fase 2.
- **Slabbing** também resolve memória (D6): sub-stacks de 8–16 frames cabem em menos RAM e os resultados intermediários são fundidos depois. Custo: uma geração a mais de reamostragem não existe (os slabs já saem alinhados), mas o ruído do PMax acumula; para o DMap é neutro.
- **Verificação de consistência** continua sendo: decisão em janela, filtro de maioria/mediana no mapa de índices e remoção de regiões pequenas. Já coberto pelos passos 7 e pela lista de PMax do relatório anterior. Não encontrei avanço clássico de 2020–2026 que mude o desenho.
- Sobre "deep learning já superou o clássico em MFIF": a comparação de Zhang (TPAMI 2021 / MFIFB) é frequentemente citada como mostrando que os métodos profundos não têm vantagem significativa sobre os convencionais; **não consegui reconfirmar a frase na fonte nesta sessão [memória]**. Surveys posteriores relatam desempenho "all-round" bom dos profundos em pares pequenos de benchmark **[verificado só no resumo da busca]**, o que não se transfere para o nosso regime.
- Affinity: não consegui verificar o estado atual do Focus Merge **[não verificado]**.

---

## 5. Runtime de inferência em Rust

### 5.1 O que `chromors-ai` já tem

Arquivo: `/tmp/claude-1000/s/460880431042/scratchpad/chromors/chromors-ai/Cargo.toml`.

- `ort = { version = "2.0.0-rc.12", features = ["cuda", "coreml"] }` e `ndarray = "0.17.2"`.
- Um módulo por modelo atrás de *cargo features* (`sam2`, `sam3`, `cascadepsp`, `modnet`, `vitmatte`, `realesrgan`, `swinir`, `depth_anything`, `lama`).
- Padrão de sessão (`src/depth_anything.rs`): `Session::builder()` → `with_optimization_level(Level3)` → `with_execution_providers([CUDA, CoreML])` → `commit_from_file(path)`; CPU é o fallback implícito.
- Contrato de I/O (`src/prelude.rs`, trait `AiBackend`): converter para layout fixo → `pull` de bytes → inferência → reconstruir imagem/máscara.
- Modelos baixados do Hugging Face por `download_models.py`, chamado pelo `build.rs`.

Reaproveitável: o padrão de sessão e o contrato de I/O. **Não** reaproveitar: download por script Python em tempo de build (inadequado para app distribuído). Preferir download em runtime para um diretório de cache, com hash conferido (crate `hf-hub` 1.0.0 ou HTTP simples).

### 5.2 Estado das opções (crates.io em 2026-12-03, **[verificado]**)

| Crate | Versão | Avaliação |
|---|---|---|
| `ort` | 2.0.0-rc.15 (2026-10-19); ainda sem 2.0.0 estável; 29 M de downloads | Padrão de fato. rc.13 em diante: **somente CUDA 13**; rc.14: ONNX Runtime 1.31, binários para RTX 50xx, `Environment` precisa existir antes das sessões; rc.15: correções de *undefined behavior* com várias quebras de API. Desde rc.13, com `download-binaries`, o build falha no link se nenhum binário tiver todos os EPs pedidos (antes caía para CPU em silêncio) |
| `ort-tract` 0.5.0 / `ort-candle` 0.6.0 | Backends alternativos atrás da mesma API do `ort` | Caminho puro Rust em CPU sem trocar de API; cobertura de operadores a validar por modelo |
| `tract-onnx` | 0.23.11 (2026-11-27) | Puro Rust, só CPU. Viável para redes minúsculas |
| `candle-core` | 0.11.1 (2026-10-31) | Exige reescrever o modelo ou usar importação ONNX limitada **[memória]** |
| `burn` / `burn-onnx` | 0.22.1 / 0.22.0 estáveis | Gera código Rust a partir do ONNX; backends CUDA, Vulkan, WebGPU, CPU; declara opsets 1–24 e validação em 26 modelos **[verificado na página do crate]**. Promissor, mas conversão por modelo é risco extra |

### 5.3 Situação desta máquina **[verificado localmente]**

- RTX 4050 Laptop, 6141 MiB, driver 620.70.10; Vulkan enxerga a NVIDIA e a Intel integrada.
- CUDA toolkit 13.5 instalado (compatível com `ort` ≥ rc.13).
- **cuDNN não está instalado no sistema**: as únicas cópias de `libcudnn*.so.9` estão em `/opt/resolve/libs` (DaVinci Resolve, junto com cuBLAS 12). O CUDA EP não carregaria sem instalar o cuDNN para CUDA 13.
- `libonnxruntime1.21` do Debian está instalado, só com provider CPU/DNNL: antigo demais para o `ort` atual.
- `chromors-ai` fixa rc.12 e o atual é rc.15, com quebras de API no meio: compartilhar código exige fixar a mesma versão exata nos dois projetos.

**Veredito**: a v1 não precisa de runtime. **Se** um modelo for adotado (StackMFF V3 ou LightGlue), **ADOPT `ort`** com versão exata fixada, CUDA EP + CPU EP, padrão de sessão do `chromors-ai`, download em runtime. `candle`, `burn` e `tract`: **REJECT** como runtime principal; `ort-tract` é a saída se a distribuição dos binários CUDA pesar.

---

## 6. Bibliotecas que substituem código escrito à mão

### 6.1 `opencv` (crate 0.102.0, 2026-11-08, bindings MIT) — **ADOPT para o estágio de alinhamento**

O que substitui:

| Necessidade | Antes | Com OpenCV |
|---|---|---|
| SIFT | `kornia-imgproc` 0.2.0 após spike (qualidade não validada, risco nº 2) | `SIFT` do módulo principal, implementação de referência |
| Estimação robusta | RANSAC próprio + solvers | `estimateAffinePartial2D` (similarity 4 DOF), `estimateAffine2D`, `findHomography` |
| Refinamento direto | ECC/Gauss-Newton próprio (risco nº 5) | `findTransformECC` |
| Resíduo por tile | FFT própria com `rustfft` | `phaseCorrelate`; `DISOpticalFlow` para campo denso |
| Regularizadores | Tudo próprio | `ximgproc` (contrib): guided filter, FGS, fast bilateral solver, domain transform. A crate expõe a feature de módulo `ximgproc` **[verificado na lista de features]**; exige OpenCV compilado com contrib |

Ressalvas:

- **`findTransformECC` não tem modelo similarity de 4 DOF**: os modos são translação, euclidiano (sem escala), afim e homografia **[memória]**. Para breathing é preciso usar o afim e projetar no similarity, ou manter um Gauss-Newton próprio pequeno só para esse refinamento. Conferir na API antes de planejar.
- Não está instalado nesta máquina (`pkg-config --modversion opencv4` falha). Build exige OpenCV 4 + libclang; compilação dos bindings é longa.
- Distribuição: mais uma biblioteca C++ de sistema, pesada em Windows/macOS. Aceitável no mesmo espírito de libvips e LibRaw, que já são dependências de sistema.
- Licença do OpenCV: Apache-2.0 desde a 4.5 **[memória]**.

Manter os traits (`FeatureExtractor`, `Matcher`, `TransformEstimator`) para que `kornia-imgproc` continue possível como implementação leve.

**Não** mover a fusão para o OpenCV: os acumuladores em streaming, o controle de memória por frame e o float32 em faixas são específicos do nosso desenho e pequenos em Rust + rayon. Os regularizadores (guided filter, FGS) são poucas centenas de linhas e ficam melhores em Rust por causa da paralelização e do tipo de dado; usar os do `ximgproc` só como referência de A/B.

### 6.2 Escrita de TIFF 16-bit — manter `vips_tiffsave` (**REJECT** trocar)

A crate `tiff` 0.11.3 (2026-02-10, MIT) é puro Rust e muito usada (172 M de downloads) **[verificado]**; escreve RGB de 16 bits com compressão **[memória; suporte a predictor, BigTIFF e tags ICC/EXIF no encoder não reconferido]**. O libvips continua no projeto para miniaturas e decodificação de não-RAW, e `vips_tiffsave` já cobre deflate + predictor, ICC, EXIF e BigTIFF. Trocar não traz ganho de qualidade.

### 6.3 Outros

- `kornia-imgproc` 0.2.0: continua como alternativa leve ao OpenCV. A crate guarda-chuva `kornia` está parada em 0.1.9 estável desde 2025-07 **[verificado]**.
- `image` 0.25.10: desnecessária.
- `wgpu` (o chromors usa 29.0.3): acelerar pirâmides e medida de foco em GPU é possível, mas o tempo é dominado pela decodificação RAW e pelo warp. **OPTIONAL**, só depois de medir.

---

## 7. Pipeline revisado (apenas estágios alterados)

Numeração do relatório anterior, seção 9.

| # | Estágio | Antes | Agora | Motivo |
|---|---|---|---|---|
| 4 | Agrupamento | SIFT de `kornia-imgproc`; RANSAC próprio | Mesmos sinais e limiares; SIFT e `estimateAffinePartial2D` do OpenCV atrás dos traits. **Sem embedding aprendido** | Remove o spike de validação do SIFT |
| 6 | Alinhamento pareado | SIFT + RANSAC + ECC escritos em Rust | OpenCV: SIFT + estimação robusta + `findTransformECC` (afim projetado em similarity, ou Gauss-Newton próprio só no refinamento). Em tripé, tentar ECC a partir da identidade antes de extrair features | Remove os riscos 2 e 5; menos código próprio |
| 7 | Outliers | Correlação de fase por tile com `rustfft` | Igual; `phaseCorrelate` do OpenCV. `DISOpticalFlow` reservado para as máscaras de movimento da fase 2 | Sem mudança de método |
| 11 | Mapa de profundidade | Mediana ponderada → pull-push → guided filter | Mediana ponderada → **FGS/WLS com confiança** (preenche e suaviza em um passo). Guided filter mantido atrás de `DepthRegularizer` para A/B | Suporte global, menos passos, mesmo esforço |
| 12 | Passe B | Pesos em tenda a partir de d(x) | Igual, com os pesos atrás de um trait `WeightProvider` | Permite o experimento StackMFF V3 e o híbrido DMap+PMax sem refatorar |
| — | Fase 2 (novo, opcional) | — | StackMFF V3 via `ort` em resolução reduzida como `WeightProvider` alternativo; ALIKED/DISK + LightGlue como `Matcher` alternativo | Só se o A/B em stacks reais justificar |

Estágios 1–3, 5, 8–10 e 13 não mudam. Método secundário PMax não muda.

---

## 8. Decisões para o dono do produto

| # | Decisão | Opções | Recomendação |
|---|---|---|---|
| D1 | Modelo neural na v1? | Sim / Não | **Não.** Nenhum candidato mostra ganho em stacks reais de alta resolução; todos adicionam runtime, download de modelo e risco de licença. Ferramentas comerciais de referência seguem clássicas |
| D2 | Adotar OpenCV como dependência | A: OpenCV para alinhamento / B: manter `kornia-imgproc` + código próprio | **A**, atrás dos traits. Troca centenas de linhas de código numérico não validado por implementações de referência. Custo: instalar OpenCV 4 + libclang; distribuição mais pesada |
| D3 | Regularizador do depth map | Guided filter / FGS-WLS / ambos com A/B | **Ambos atrás de um trait**, default decidido com stacks reais; minha aposta é FGS/WLS |
| D4 | Experimento StackMFF V3 na fase 2 | Fazer / não fazer | **Fazer só depois da v1**, e só para uso pessoal enquanto a licença do checkpoint v2.1 proibir incorporação em software distribuído (ou usar a release v2.0 MIT, ou pedir permissão ao autor) |
| D5 | Runtime, se algum modelo entrar | `ort` / `burn` / `tract` | **`ort`**, versão exata fixada e igual à do `chromors-ai`, CUDA + CPU, download de modelo em runtime. Pré-requisito nesta máquina: instalar cuDNN para CUDA 13 |
| D6 | Memória | Confirmar a RAM do alvo | Esta máquina reporta 7,8 GB. Se for o alvo real, o **modo em faixas** (ou slabbing de 8–16 frames) deixa de ser "depois" e vira requisito da v1 para 61 MP; revisa a decisão 13 do relatório anterior |
| D7 | Híbrido automático DMap + PMax | Fase 2 / nunca | **Fase 2.** É o que os usuários de Zerene fazem à mão e ataca o ponto fraco restante (halos e pelos cruzados) sem rede neural |
| D8 | Escrita de TIFF | `vips_tiffsave` / crate `tiff` | **`vips_tiffsave`** |

---

## 9. Riscos e incertezas deste adendo

1. Nenhuma afirmação de qualidade foi medida por nós. FGS contra guided filter, StackMFF V3 contra DMap guiado e DIS contra tiles precisam de A/B com as pastas reais do usuário (A14 da spec).
2. Não existe benchmark público de matching ou de fusão em macro real de alta resolução; as conclusões sobre métodos aprendidos vêm de benchmarks de baixa resolução e de motion blur.
3. Itens marcados **[memória]** que afetam o plano e devem ser conferidos antes de implementar: modos de `findTransformECC`; assinaturas do `ximgproc`; licença Apache-2.0 do OpenCV e do DINOv2; capacidades do encoder da crate `tiff`.
4. Licenças de pesos mudam: a StackMFF V3 passou de MIT (até v2.0) para licença restritiva (v2.1); a DINOv3 é revogável. Fixar versão e guardar cópia da licença de qualquer peso adotado.
5. `ort` segue em release candidate após vários anos e quebra API entre RCs; fixar versão exata.
6. A RAM de 7,8 GB pode ser limite do ambiente desta sessão e não do laptop; confirmar.

---

## 10. Fontes

Fusão e MFIF
- StackMFF-Series (versões, parâmetros, tempos, nota sobre faixa gravada): <https://github.com/Xinzhe99/StackMFF-Series>
- StackMFF V3 (licença, dados de treino, limitações, margem sobre GFF): <https://github.com/Xinzhe99/StackMFF-V3>
- StackMFF V1 (artigo): <https://sciety.org/articles/activity/10.21203/rs.3.rs-5315538/v1>
- OpenFocus (ONNX Runtime embutido, tiles, licenças): <https://pypi.org/project/openfocus/>
- Generative Multi-Focus Image Fusion (GMFF): <https://arxiv.org/abs/2512.21495>
- VAEEDOF / MattingMFIF: <https://arxiv.org/abs/2510.19581>
- MFIF benchmark (Zhang): <https://github.com/xingchenzhang/MFIF>, <https://arxiv.org/abs/2005.01116>
- The Fast Bilateral Solver: <https://arxiv.org/abs/1511.03296>
- The Domain Transform Solver: <https://openaccess.thecvf.com/content_CVPR_2019/papers/Bapat_The_Domain_Transform_Solver_CVPR_2019_paper.pdf>

Ferramentas comerciais
- Helicon Focus 9 beta: <https://www.heliconsoft.com/?p=10261>
- Helicon Focus changelog (8.3.x): <https://www.softpedia.com/progChangelog/Helicon-Focus-Changelog-20452.html>
- Zerene Stacker, histórico de modificações: <https://www.zerenesystems.com/cms/stacker/docs/modificationhistory>
- Zerene, retoque DMap/PMax: <https://zerenesystems.com/cms/stacker/docs/videotutorials/retouching002/transcript>, <https://www.dpreview.com/forums/post/68391446>
- Photoshop, notas de versão e pedido de melhoria: <https://helpx.adobe.com/photoshop/desktop/whats-new/photoshop-on-desktop-release-notes.html>, <https://community.adobe.com/feature-requests-713/focus-stacking-needs-to-be-much-more-accurate-for-professional-requirements-1561674>

Matching e fluxo
- LightGlue (licenças, FPS): <https://github.com/cvg/LightGlue>
- LightGlue-ONNX: <https://github.com/fabio-sim/LightGlue-ONNX>
- kornia/lightglue (export ONNX RaCo-ALIKED): <https://huggingface.co/kornia/lightglue>
- XFeat: <https://github.com/verlab/accelerated_features>, PR de export ONNX: <https://github.com/verlab/accelerated_features/pull/5>
- Efficient LoFTR: <https://github.com/zju3dv/EfficientLoFTR>
- SSMB (matching sob motion blur): <https://arxiv.org/pdf/2608.27181>
- SEA-RAFT: <https://github.com/princeton-vl/SEA-RAFT>
- NeuFlow v2: <https://arxiv.org/abs/2408.10161>

Descritores globais
- DINOv2 ONNX: <https://huggingface.co/onnx-community/dinov2-small>, <https://huggingface.co/onnx-community/dinov2-small/tree/main/onnx>
- DINOv3 License: <https://ai.meta.com/resources/models-and-libraries/dinov3-license>
- kornia/dinov3: <https://huggingface.co/kornia/dinov3>
- Robustez de features a blur: <https://arxiv.org/pdf/2511.16870>, <https://icml.cc/virtual/2026/79536>

Runtime e crates
- ort releases: <https://github.com/pykeio/ort/releases>
- burn-onnx: <https://docs.rs/crate/burn-onnx/latest>
- crates.io (API consultada em 2026-12-03): `ort`, `opencv`, `tiff`, `image`, `kornia`, `kornia-imgproc`, `candle-core`, `tract-onnx`, `burn`, `burn-onnx`, `ort-tract`, `ort-candle`, `hf-hub`
- opencv-rust, features: <https://lib.rs/crates/opencv/features>

Local
- `/tmp/claude-1000/s/460880431042/scratchpad/chromors/chromors-ai/Cargo.toml`, `src/depth_anything.rs`, `src/prelude.rs`, `build.rs`, `download_models.py`
