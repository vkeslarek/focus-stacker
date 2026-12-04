# Focus Stacker — Pesquisa de domínio e recomendações técnicas

Data: 2026-12-03. Escopo: algoritmos e bibliotecas para agrupamento automático, alinhamento, detecção de outliers, fusão (focus stacking) e I/O (RAW via LibRaw, demais formatos via libvips) em um app desktop Rust (gpui). Este documento não contém código do app.

Convenções: afirmações verificadas nesta pesquisa trazem a fonte. O que veio de conhecimento prévio e não pôde ser reconferido está marcado **[não verificado]**. Todos os limiares numéricos propostos são **pontos de partida para calibração** com um conjunto de stacks reais, não valores validados.

---

## 0. Resumo executivo

1. **Agrupamento**: pipeline em cascata, sequencial na ordem de captura: metadados (tempo, câmera, lente, dimensões) → descritor global barato em miniatura muito borrada → verificação geométrica por SIFT + RANSAC com modelo *similarity* apenas nos pares ambíguos. SIFT sozinho resolve, mas é desnecessariamente caro como primeiro filtro e falha nos extremos muito desfocados de stacks macro; por isso a comparação deve ser entre **vizinhos**, nunca "todos contra um".
2. **Alinhamento**: modelo padrão **similarity** (shift X/Y + escala + rotação, 4 DOF), que é exatamente o que Zerene e Helicon usam. Estimar entre vizinhos e encadear até o frame de referência; referência = frame de **menor campo de visão** (maior magnificação). Features dão a estimativa inicial; refinamento direto (ECC/Gauss-Newton) em imagem reduzida dá a precisão sub-pixel.
3. **Outliers**: não confiar em contagem de inliers. Usar três famílias de métrica: geométrica (plausibilidade do transform), fotométrica pós-warp em imagens passa-baixa equalizadas em blur, e **consistência local por tile** (deslocamento residual por tile). A terceira é a que pega "objeto se mexeu".
4. **Fusão**: método primário = **mapa de profundidade regularizado com filtro guiado + pesos em tenda no índice de frame + blending multirresolução** (saída é combinação convexa dos pixels de entrada, logo não cria overshoot, não amplifica ruído e preserva tons/faixa dinâmica). Método secundário opcional = **pirâmide Laplaciana com seleção por atividade local** (estilo PMax), para pelos, cerdas e estruturas sobrepostas.
5. **RAW**: os defaults reais do `dcraw_process` são 8 bits, gamma BT.709, sRGB, **auto-bright ligado**, white balance **daylight** (não o da câmera), highlights clipados. Para TIFF 16-bit é obrigatório ao menos `output_bps = 16`. O auto-bright default é por-frame e clipa ~1% dos pixels; isso conflita com "preservar faixa dinâmica" e é a decisão de produto mais importante deste relatório (seção 7).
6. **Bibliotecas**: libvips para I/O, miniaturas, warp e gravação TIFF; LibRaw via FFI próprio (não usar `vips_dcrawload`, que impõe parâmetros diferentes dos defaults e não existe no libvips 8.16 instalado); Rust + rayon para pirâmides, medida de foco, acumuladores e RANSAC. SIFT: `kornia-imgproc` 0.2.0 como candidato principal, atrás de um trait, com *spike* de validação.

---

## 1. Agrupamento automático insensível a foco

### 1.1 O problema real

Um bracket de foco não é "a mesma imagem com blur diferente". Em macro, o primeiro e o último frame podem não ter nenhuma região nítida em comum, a magnificação muda vários por cento (focus breathing) e o bokeh altera até o conteúdo de baixa frequência. Consequências:

- Qualquer medida de similaridade deve ser aplicada entre **frames adjacentes na ordem de captura** (ou com pequena janela de retrocesso). Frames adjacentes diferem pouco em blur.
- Clustering aglomerativo global com *complete/average linkage* quebra stacks profundos. O critério correto é *single linkage* ao longo da sequência, que equivale a "cortar a sequência onde o elo adjacente falha".

### 1.2 SIFT basta?

Avaliação: **suficiente como verificador, inadequado como único sinal**.

- A favor: os keypoints DoG de oitavas altas (σ grande) sobrevivem a desfoque moderado; o descritor é invariante a escala/rotação, cobrindo o breathing. A patente US 6,711,293 expirou em março de 2020 e o SIFT está no módulo principal do OpenCV desde a 4.4 **[não verificado nesta sessão; fato amplamente conhecido]**.
- Contra: custo (dezenas a centenas de ms por imagem em ~1 MP, por par), e em frames muito desfocados sobram poucos keypoints. Em cenas com textura repetitiva o casamento passa com poucos inliers espúrios.
- Conclusão: usar SIFT em resolução reduzida (lado maior 1024–1600 px), sem upsample da primeira oitava, só nos pares que os sinais baratos não decidem, e reaproveitar os matches aprovados como inicialização do alinhamento.

### 1.3 Sinais baratos

| Sinal | Fonte | Uso |
|---|---|---|
| Timestamp de captura | LibRaw `imgdata.other.timestamp` (`time_t`, resolução de 1 s) e `shot_order`; para JPEG/TIFF, EXIF via libvips (campos `exif-ifd2-DateTimeOriginal` **[nome do campo não verificado]**) ou crate `kamadak-exif` 0.6.2 | Corte por gap temporal |
| Câmera, lente, distância focal, dimensões, orientação | LibRaw `idata`, `lens`, `other.focal_len`, `sizes` | Corte duro se mudarem |
| Abertura, ISO | LibRaw `other.aperture`, `other.iso_speed` | Corte suave (bracket de foco mantém abertura/ISO) |
| Posição/distância de foco | Só em makernotes de alguns fabricantes: Olympus (`FocusStepCount`, `FocusDistance`, `StackedImage`), Panasonic (`FocusStepNear/Count`), Pentax e Sony (`FocusPosition`), Sony `Sony0x9400_SequenceImageNumber`, Fuji `SequenceNumber/ImageCount` (campos presentes em `libraw_types.h` do master) | Bônus quando existir: ordenar por foco, confirmar sequência. Não confiável como requisito |
| Descritor global | Miniatura (preview JPEG embutido do RAW) reduzida a 32×32 Lab depois de blur forte | Similaridade barata |

Sub-segundos (EXIF `SubSecTimeOriginal`) não aparecem nas estruturas documentadas do LibRaw **[incerto]**; não depender disso.

Descritor global recomendado: miniatura → luminância + cromas em 32×32 após `gaussblur` com σ ≈ 4% do lado → vetor normalizado (média zero, variância um por canal). Distância = 1 − ZNCC na luminância, mais distância L1 de histograma de croma 8×8. Perceptual hashes (crate `image_hasher` 3.1.1, mantida; `img_hash` 3.2.0 está parada desde 2021) são uma alternativa equivalente, mas o hash binário descarta a margem de confiança que queremos para decidir quando chamar o SIFT; prefiro ZNCC contínuo, que é trivial de implementar.

### 1.4 Pipeline de agrupamento recomendado

1. **Ordenar** por (timestamp, `shot_order`, nome de arquivo em ordem natural).
2. **Cortes duros** entre adjacentes: câmera/lente/dimensões/orientação diferentes; distância focal diferente (> 1%).
3. **Gap temporal adaptativo**: cortar se Δt > max(T_min, k × mediana dos Δt do grupo corrente). Sugestão: T_min = 20 s, k = 6. Stacks em trilho manual com flash têm gaps longos e regulares, por isso o termo relativo.
4. **Similaridade barata** entre adjacentes, com decisão em três faixas: ZNCC ≥ 0,92 → mesmo grupo; ZNCC ≤ 0,55 → grupos diferentes; no meio → passo 5.
5. **Verificação SIFT** (lado maior 1024 px, ratio test 0,75, RANSAC *similarity* com limiar de 2–3 px): mesmo grupo se inliers ≥ 12, razão de inliers ≥ 0,25, escala ∈ [0,90; 1,11], |rotação| ≤ 3°, translação ≤ 10% da diagonal, e os inliers cobrem ≥ 3 células de uma grade 4×4 (evita um único objeto pequeno casando).
6. **Janela de retrocesso** de 2–3 frames: se o frame *i* falha contra *i−1* mas passa contra *i−2* ou *i−3*, permanece no grupo e *i−1* é marcado como suspeito (candidato a outlier, tratado na seção 3).
7. Grupos com 1 frame ficam como "não agrupado"; mínimo para stacking = 2 (sugiro alertar abaixo de 3).

O agrupamento deve ser editável (dividir/mesclar/mover), porque limiares nunca serão perfeitos; isso é requisito funcional, não de UI.

Sem EXIF (PNG, TIFF exportado): cai para ordem natural de nome de arquivo e os passos 4–6.

---

## 2. Alinhamento

### 2.1 Modelos de transformação

Descrições das opções do Photoshop reproduzidas de memória da documentação da Adobe; a página helpx retornou HTTP 403 nesta sessão **[conferir redação exata]**.

| Modelo | DOF | Equivalente Photoshop | O que significa | Serve para focus stacking? |
|---|---|---|---|---|
| Translation | 2 | *Reposition* | Só desloca; não escala, gira nem distorce | Só microscópio/trilho perfeito sem breathing. Raramente basta |
| Scale + translation | 3 | — | Desloca e amplia isotropicamente | Tripé com foco pela lente; elimina o grau de rotação desnecessário |
| **Similarity** | 4 | *Collage* (gira/escala/desloca, sem shear nem perspectiva) | Shift X/Y, escala uniforme, rotação | **Padrão recomendado.** É o conjunto que o Zerene corrige por default (shift X, shift Y, scale, rotation) e que o Helicon expõe |
| Affine | 6 | — | Similarity + shear + escala anisotrópica | Pouca justificativa física; útil como diagnóstico (ver 3.1) |
| Homography | 8 | *Perspective* | Projeção plano-a-plano; correta para câmera que gira em torno do centro óptico ou cena plana | Mão livre com pequena rotação. Perigosa: ajusta-se a paralaxe e produz warp que não corresponde à cena |
| Cylindrical / Spherical | focal + rotação | *Cylindrical*, *Spherical* | Reprojeção para panoramas amplos | Não se aplica. Oferecer só se o produto quiser paridade com o Photoshop |
| Auto | — | *Auto* (Photoshop escolhe entre Perspective e Cylindrical) | Seleção automática | Nosso "Auto" deve ser outra coisa: ver 2.2 |
| Radial (k1) | +1 | *Geometric Distortion* | Termo de distorção radial | Avançado: breathing com distorção gera escala levemente dependente do raio. Deixar para depois |

Fontes: Zerene FAQ ("The default settings are to correct for every common issue", escala por perspectiva/foco, shift por mão livre ou trilho desalinhado) <https://zerenesystems.com/cms/stacker/docs/faqlist>; Helicon (limites de shift vertical/horizontal, rotação, escala e brilho entre imagens consecutivas) <https://www.heliconsoft.com/focus/help/english/HeliconFocus.html>; hugin `align_image_stack -m` otimiza campo de visão para stacks de foco <https://wiki.panotools.org/Align_image_stack> **[não reconferido]**.

### 2.2 "Auto" proposto

Seleção de modelo por complexidade crescente com penalização: ajustar scale+translation, similarity e homography sobre os mesmos matches; escolher o mais simples cujo RMSE de inliers não seja pior que o do modelo seguinte por mais que ~15% e cuja contagem de inliers seja ≥ 95% da do modelo seguinte. A homography só é aceita se também passar nos testes de plausibilidade da seção 3.1. Na prática, tripé → scale+translation ou similarity; mão livre leve → similarity; homography fica rara.

### 2.3 Estimação: features + refinamento direto

1. **Resolução de trabalho**: decodificar com `half_size` do LibRaw (rápido, sem demosaic completo) e reduzir a lado maior ~2000 px; luminância float. **Não usar o preview JPEG embutido** para estimar transforms: ele pode ter correção de distorção/corte da câmera e geometria diferente da saída do LibRaw.
2. **Pré-filtro**: blur leve (σ ≈ 1,5 px) e normalização local de contraste, para que os dois frames do par fiquem com nitidez comparável.
3. **Inicialização**: SIFT + ratio test + RANSAC (solver mínimo de 2 pontos para similarity; MSAC como score), depois mínimos quadrados sobre inliers (Umeyama).
4. **Refinamento direto**: ECC (Evangelidis & Psarakis 2008) ou Gauss-Newton sobre magnitude de gradiente, em pirâmide de 3 níveis, parametrizado no mesmo modelo. É o que o `focus-stack` de Petteri Aimonen usa via `findTransformECC`, alinhando cada imagem ao vizinho e combinando coeficientes <https://github.com/PetteriAimonen/focus-stack/blob/master/docs/Algorithms.md>. O refinamento direto é mais robusto a blur que keypoints e deve ser também o **fallback** quando houver menos de ~12 inliers. Precisa ser implementado em Rust (algumas centenas de linhas).
5. **Escala para resolução cheia**: multiplicar translações pelo fator de redução; escala/rotação não mudam.

### 2.4 Encadeamento e frame de referência

- **Encadear vizinhos** (T_{k→ref} = produto dos T pareados), como fazem Zerene, Helicon ("between two consecutive images") e focus-stack ("In a deep stack the extreme images are often very blurry and cannot be successfully aligned to the center of the stack").
- **Deriva**: o erro acumula ~√N. Mitigar com elos extras de salto (k→k+2, k→k+4) e um ajuste global por mínimos quadrados dos parâmetros (log-escala, ângulo e translação são quase lineares). Baixo custo, ganho real em stacks de 100 frames.
- **Referência**: frame de **menor FOV** (maior magnificação acumulada), conhecido após encadear as escalas. Todos os demais são ampliados (escala ≥ 1) e cobrem a referência por inteiro, o que elimina as "edge streaks" que o Zerene descreve quando um frame não cobre a área do master, e explica por que o Zerene começa "at whichever end of the stack has the narrower field of view". Custo: os outros frames sofrem leve interpolação para cima. Alternativa (frame do meio, default do focus-stack) minimiza o warp médio mas exige crop.
- **Um único resample por frame**: compor todos os transforms e aplicar uma vez, direto do frame decodificado.

### 2.5 Bordas

Padrão: **crop para a interseção** das áreas válidas de todos os frames não excluídos (com referência de menor FOV e só escala/translação pequenas, o crop é mínimo). Alternativas: manter o canvas da referência e preencher com extensão de borda (gera streaks) ou manter a união com alpha (o TIFF fica com regiões de menor profundidade de campo). Com mão livre, rotação gera cunhas nas bordas; o crop para a interseção é a única opção sem artefatos.

### 2.6 Normalização de brilho

- Causas: flicker de iluminação/obturador, mudança de abertura efetiva com a extensão (macro), e o próprio auto-bright do LibRaw (seção 7).
- Método: ganho global por frame (opcionalmente por canal) estimado em **luz linear** sobre imagens passa-baixa já alinhadas, na área de interseção, ignorando pixels clipados e sombras profundas: g = mediana(ref/frame) ou regressão robusta pela origem. O focus-stack faz ajuste por mínimos quadrados em alguns milhares de amostras. Encadear entre vizinhos e suavizar a série de ganhos.
- Sanidade: |g − 1| > 0,35 → frame suspeito (flash falhou, exposição diferente).
- **Vinheta**: reescalar um frame reescala também seu padrão de vinheta, criando um desnível radial sutil entre frames. Correção opcional: campo de ganho de baixíssima frequência (razão de versões borradas com σ ≈ 5–8% do lado, limitada a ±10%). Risco: confundir mudança legítima de bokeh com vinheta. Recomendo desligado por default; o blending multirresolução já absorve desníveis suaves.

---

## 3. Detecção de outliers

Premissa do usuário, correta: com um modelo flexível sempre se ajusta um conjunto de matches, e ainda assim os pixels não coincidem. Portanto a decisão deve vir de evidência **pós-warp e local**. Proponho três camadas; um frame é classificado em OK / suspeito / excluído, com as métricas exibidas ao usuário.

### 3.1 Camada geométrica (barata, por par adjacente)

| Métrica | Heurística inicial |
|---|---|
| Inliers e razão de inliers | suspeito se < 20 inliers ou razão < 0,30; excluir se < 8 e o ECC não convergir |
| RMSE de reprojeção dos inliers (px na escala de trabalho ~2000 px) | suspeito > 1,0; excluir > 2,0 |
| Cobertura espacial dos inliers | suspeito se ocuparem < 4 de 16 células ou se o fecho convexo cobrir < 25% da imagem |
| Escala relativa entre vizinhos | suspeito se fora de [0,97; 1,03]; excluir fora de [0,90; 1,11]. Verificar também **monotonicidade** da escala ao longo do stack: breathing é monótono, um frame que quebra a tendência é suspeito |
| Rotação | suspeito > 0,5° (tripé) / > 2° (mão livre); excluir > 5° |
| Translação | suspeito > 3% da diagonal; excluir > 10% |
| **Desvio da similarity**: ajustar affine e homography e medir o quanto se afastam da similarity | razão de valores singulares da parte linear > 1,01 ou termos projetivos \|h31\|,\|h32\| × largura > 0,01 → indício de paralaxe/movimento. Se a homography reduz o RMSE em > 30% frente à similarity, a cena **não** é explicada por breathing: suspeito |
| Condicionamento | número de condição da homography normalizada (Hartley) > 1e6 → estimativa degenerada |
| Consistência de ciclo | T(k→k+1) ∘ T(k+1→k+2) versus T(k→k+2) estimado direto: discrepância > 1,5 px nos cantos → um dos três frames é ruim; o voto identifica qual |

### 3.2 Camada fotométrica global, insensível a foco

Comparar o frame alinhado com seu vizinho em uma representação onde ambos são "igualmente nítidos":

- Trabalhar em escala reduzida (1/8 a 1/16) e aplicar o mesmo blur gaussiano σ_c a ambos. σ_c deve ser maior que a **diferença** de blur entre vizinhos, não que o blur absoluto; como vizinhos têm blur parecido, σ_c ≈ 2–3 px na escala reduzida costuma bastar. Se necessário, estimar a diferença de blur pela razão de energia de gradiente e aumentar σ_c adaptativamente.
- Métricas (depois da normalização de ganho):
  - **ZNCC** da luminância passa-baixa: OK ≥ 0,97; suspeito 0,90–0,97; excluir < 0,90.
  - **Correlação de orientação de gradiente** (média de cos 2Δθ ponderada pela menor das duas magnitudes): invariante a ganho e pouco sensível a blur, porque blur atenua magnitude mas preserva orientação de bordas. OK ≥ 0,85; excluir < 0,6.
  - Resíduo absoluto mediano normalizado: suspeito se > 3× a mediana dos resíduos dos demais pares do mesmo grupo (limiar relativo ao grupo é mais robusto que absoluto).

Essa camada pega frame de outra cena, mudança de iluminação e erro grosseiro de alinhamento, mas **não** movimento local pequeno.

### 3.3 Camada local por tile (a que resolve "fragmentos destacados")

1. Dividir a imagem alinhada (escala 1/4) em grade, por exemplo 16×12 tiles com 50% de sobreposição.
2. Em cada tile com textura suficiente em ambos os frames (energia de gradiente acima do piso de ruído), medir o **deslocamento residual** por correlação de fase (FFT, crate `rustfft`) ou por Lucas-Kanade piramidal (`kornia-imgproc` expõe `calc_optical_flow_pyr_lk`), além do ZNCC local.
3. Estatísticas por frame:
   - mediana do |resíduo| em px de resolução cheia: OK ≤ 1; suspeito 1–3; excluir > 3;
   - fração de tiles válidos com resíduo > 2 px: suspeito > 5%; excluir > 20%;
   - **estrutura espacial do campo residual**: resíduo que cresce com o raio → erro de escala (modelo insuficiente, não outlier: reestimar); resíduo coerente e suave → paralaxe (mão livre); resíduo concentrado em um componente conexo de tiles → **objeto se moveu**.
4. Saídas possíveis, em ordem de sofisticação: (a) excluir o frame; (b) gerar uma **máscara de movimento** por frame e zerar o peso do frame apenas nesses tiles durante a fusão. A opção (b) preserva o resto do frame e é o diferencial frente a ferramentas que só excluem o frame inteiro; sugiro fase 2.

Vento (folhas, antenas de inseto) aparece como tiles isolados inconsistentes em vários frames; o relatório ao usuário deve distinguir "frame ruim" de "região instável".

### 3.4 Decisão

Pontuação por regras, não um score único opaco: excluído se qualquer métrica cruzar limiar de exclusão; suspeito se duas ou mais cruzarem limiar de suspeita. Frames excluídos saem da cadeia de alinhamento (os vizinhos são religados direto, usando os elos de salto de 2.4). Tudo deve ser reversível pelo usuário.

---

## 4. Fusão: levantamento

### 4.1 Medidas de foco

| Medida | Definição | Observações |
|---|---|---|
| Energia do Laplaciano | soma de (∇²I)² na janela | Simples; muito sensível a ruído |
| Variance of Laplacian | variância de ∇²I na janela (Pech-Pacheco et al. 2000) | Boa como medida global de nitidez; localmente equivale à energia |
| Modified Laplacian / SML | \|∂²x\| + \|∂²y\| somado na janela (Nayar & Nakagawa 1994) | Não cancela derivadas de sinais opostos; referência em shape-from-focus |
| Tenengrad | soma de Gx² + Gy² (Sobel) | Mais robusta a ruído, resposta mais larga, menos seletiva em z |
| Contraste local multi-escala | desvio padrão local ou \|LoG_σ\| em várias σ | Permite detectar foco em texturas finas e grossas; base do `--contrast-edge-scale` do Enfuse |
| Coeficientes de pirâmide/wavelet | \|L_l\| por nível | A medida é implícita em PMax e nos métodos wavelet |

Pertuz, Puig & Garcia (2013), "Analysis of focus measure operators for shape-from-focus", Pattern Recognition 46(5), comparam dezenas de operadores e concluem que os baseados em Laplaciano têm o melhor desempenho geral em condições normais, com degradação sob ruído **[conclusão citada de memória]**.

Recomendação: **LoG multi-escala em luminância gamma-encodada**, F = max sobre σ ∈ {1,0; 2,0} de G_w * (LoG_σ Y)², com janela de agregação σ_w ≈ 2,5 px (o Zerene recomenda Estimation Radius 5 para imagens nítidas a 100% e proporcionalmente maior para imagens macias) e subtração de um piso de ruído estimado por frame (MAD do Laplaciano em regiões planas).

### 4.2 Famílias de métodos

**Pirâmide Laplaciana com seleção por máximo (Zerene PMax, Helicon Method C).** Decompõe cada frame; em cada nível e posição fica o coeficiente de maior magnitude; reconstrói. Forças: encontra detalhe de baixo contraste, lida com estruturas sobrepostas (pelos), sem costuras por construção. Fraquezas documentadas pelo próprio Zerene: "PMax tends to increase noise and contrast, and it can alter colors somewhat" e é "liable to produce fuzzy 'inversion halos' around strongly contrasting objects"; os valores podem sair da faixa preto–branco ("Retain extended dynamic range"). O Helicon descreve o Method C como bom em "complex cases", com aumento de contraste e brilho especular. Burt & Kolczynski (1993) introduziram seleção por **saliência em janela** e medida de *match* para decidir entre selecionar e ponderar; Wang & Chang (2011, "A Multi-focus Image Fusion Method Based on Laplacian Pyramid") usam regras por região (energia local nos níveis de detalhe, média/gradiente no nível de base) **[detalhes de memória]**.

**Verificações de consistência em PMax.** (i) seleção por atividade em janela 3×3/5×5 em vez de coeficiente isolado; (ii) filtro de maioria no mapa de índices por nível; (iii) consistência entre sub-bandas e vizinhos espaciais, como no focus-stack ("select the majority pixel among spatial neighbours and among horizontal/vertical/diagonal subbands"); (iv) decisão única na luminância aplicada aos três canais (evita desvio de cor); (v) limitar a reconstrução ao intervalo [min, max] dos valores de entrada naquele pixel; (vi) "grit suppression" do Zerene **[algoritmo não publicado]**.

**Wavelets.** Forster et al. (2004), wavelets complexas com regra de máximo absoluto e checagens de consistência; é a base do focus-stack, que opera em luminância e depois faz *color reassignment* (escolhe no stack a cor que melhor casa com o cinza fundido). O próprio autor relata halos residuais. Qualidade comparável a PMax; implementação mais complexa (DT-CWT) sem ganho claro para nós.

**Mapa de profundidade (Zerene DMap, Helicon Method B).** Para cada pixel escolhe-se o frame mais nítido, o mapa de índices é suavizado e a saída copia pixels dos frames de origem. Forças: preserva cor, tons e ruído originais. Fraquezas: perde detalhe fino sobreposto, halos em descontinuidades de profundidade, exige frames em ordem (Zerene: "it's definitely best if the frames are processed in order"; Helicon: Method B "requires consecutive image order"). Parâmetros Zerene: Estimation Radius, Smoothing Radius (metade do estimation), limiar de contraste por percentil. Helicon: Radius e Smoothing.

**Média ponderada (Helicon Method A).** Peso por contraste e média ponderada de todos os frames. Um passe, sem mapa explícito, suave; leve perda de nitidez por misturar frames vizinhos.

**Guided-filter fusion (Li, Kang & Hu 2013, GFF).** Decomposição em duas escalas (base por filtro de média, detalhe = resto); saliência = |Laplaciano| suavizado; máscaras binárias por argmax; cada máscara é refinada por **guided filter usando o próprio frame como guia**, com parâmetros distintos para base (r=45, ε=0,3) e detalhe (r=7, ε=1e-6) **[valores do paper, de memória]**; fusão ponderada. A ideia central aproveitável é a regularização *edge-aware* dos pesos, barata (O(N) por pixel, He, Sun & Tang 2013; versão rápida subamostrada em arXiv:1505.00996).

**Mertens et al. 2007 (Exposure Fusion).** Pesos por contraste/saturação/exposição; mistura por pirâmide Laplaciana das imagens com pirâmide Gaussiana dos pesos. O Enfuse aplica isso a focus stacking com peso só de contraste e `--hard-mask`. A contribuição aproveitável é o **blending multirresolução de pesos arbitrários**, que elimina costuras.

**MRF / graph-cut.** Agarwala et al. 2004 ("Interactive Digital Photomontage"): rotulagem por graph-cut (alpha-expansion) com termo de dados de contraste e termo de costura, seguida de fusão no domínio do gradiente; é a linhagem do Auto-Blend Layers do Photoshop **[atribuição de memória]**. Qualidade alta em bordas, custo proibitivo em 61 MP × 100 rótulos na resolução cheia; viável em 1/4 de resolução como refinamento futuro.

**Suavização do mapa.** Gaussiana (borra bordas de profundidade → halo largo), mediana/mediana ponderada (remove speckle), bilateral conjunto (focus-stack usa bilateral rápido no depth map), guided filter (linear, sem inversão de gradiente), MRF (melhor, caro).

---

## 5. Fusão: método recomendado

### 5.1 Por que mapa de profundidade regularizado como primário

Os requisitos declarados são transições suaves, sem halos, sem costuras, sem speckle de ruído, e preservação de faixa dinâmica em TIFF 16-bit. Um método cuja saída é **combinação convexa dos pixels de entrada** garante por construção: nenhum valor fora da faixa das entradas, nenhuma amplificação de ruído ou contraste, cor intacta. PMax viola os três (documentado pelo fabricante). O ponto fraco do depth map (speckle e halos em bordas de profundidade) é atacado com piso de ruído, confiança, regularização *edge-aware* e blending multirresolução. O que continua pior que PMax: estruturas finas sobrepostas em profundidades diferentes (pelos cruzados). Daí o método secundário.

### 5.2 Método primário: "DMap guiado" em dois passes

Entrada: N frames na ordem de foco, transforms compostos T_k, ganhos g_k, crop final. Trabalho em float32, valores gamma-encodados como o LibRaw entrega (seção 7.3).

**Passe A — análise (por frame, streaming):**

1. Decodificar o frame k (RAW completo ou via libvips), aplicar ganho e warp único para a geometria final, obter luminância Y_k (0,2126 R + 0,7152 G + 0,0722 B sobre valores gamma-encodados).
2. Medida de foco F_k (seção 4.1) e subtração do piso de ruído; reduzir F_k à **metade da resolução** por soma 2×2 (o mapa não precisa de resolução cheia: o raio de estimação já é ≥ 5 px).
3. Atualizar acumuladores em meia resolução: melhor valor M1, índice do melhor K (u8/u16), valores nos índices K−1 e K+1 (para interpolação parabólica sub-frame), soma S de F (para confiança).
4. Guardar também uma luminância "all-in-focus bruta" G (o Y do frame vencedor, por pixel), que será o guia do filtro.

**Entre os passes — construção do mapa de profundidade contínuo d(x) ∈ [0, N−1]:**

5. Índice sub-frame por ajuste parabólico em (K−1, K, K+1).
6. Confiança C = clamp((M1 − τ)/M1) × clamp(M1 / (S/N) / c0); τ = piso de ruído × ~3 (equivale ao "contrast threshold" do Zerene; expor como percentil), c0 ≈ 3.
7. Remoção de speckle: mediana ponderada por C em janela 5×5 no mapa de índices.
8. Preenchimento de regiões sem confiança (fundos lisos): convolução normalizada, d ← G_σ*(C·d) / G_σ*(C), em pirâmide (pull-push) para cobrir buracos grandes.
9. Regularização *edge-aware*: guided filter de d com guia G (raio r ≈ 8–16 px em meia resolução, ε ≈ 1e-3 em escala [0,1]²), ponderado por C. Mantém a descontinuidade de d colada na borda real do objeto, que é o que estreita o halo.
10. Opcional: clamp de |∇d| fora de bordas do guia; upsample de d para resolução cheia por *joint bilateral upsampling* ou guided filter em resolução cheia.

**Passe B — renderização (por frame, streaming):**

11. Peso do frame k: w_k(x) = max(0, 1 − |d(x) − k|) (tenda no índice). Os pesos somam 1 em todo pixel sem normalização, e no máximo dois frames adjacentes contribuem por pixel, logo a perda de nitidez por mistura é mínima.
12. Multiplicar pela máscara de movimento do frame, se existir (seção 3.3), renormalizando com um acumulador de soma de pesos.
13. Blending multirresolução estilo Burt-Adelson/Mertens: pirâmide Laplaciana do frame (RGB) × pirâmide Gaussiana de w_k, acumulada na pirâmide de saída. 4–6 níveis bastam, pois d já é suave; isso esconde a costura nas descontinuidades de profundidade sem borrar detalhe.
14. Colapsar a pirâmide, clamp a [0,1], converter para u16, gravar TIFF.

**Parâmetros expostos (com defaults sugeridos):** raio de estimação (5 px), raio de suavização (≈ metade/guided r), limiar de contraste (percentil), níveis de blending (5). Correspondem 1:1 aos controles do Zerene DMap e do Helicon B, o que facilita a comunicação com usuários vindos dessas ferramentas.

**Modo rápido / preview (um passe, tipo Helicon A):** acumular Σ w_k·I_k e Σ w_k com w_k = (F_k suavizado)^p, p ≈ 4–8. Não precisa de mapa nem de segundo passe; levemente menos nítido. Útil para pré-visualização em resolução reduzida e como fallback com pouca memória.

### 5.3 Método secundário: pirâmide com seleção por atividade (estilo PMax)

Um passe, streaming, memória independente de N:

1. Pirâmide Laplaciana por frame (kernel binomial 5-tap, níveis até o lado menor ficar ~16–32 px).
2. Atividade por nível: A = soma 3×3 (ou 5×5) de |L_Y|, com L_Y o Laplaciano da luminância.
3. Acumuladores: pirâmide fundida RGB e pirâmide de atividade máxima. Se A_k > A_max: substitui os três canais do coeficiente (decisão única pela luminância). Zona de empate (|A_k − A_max| < 10%): mistura linear, à la Burt-Kolczynski, para reduzir chaveamento por ruído.
4. Nível de base (passa-baixa): média ponderada pela atividade do nível mais grosso, não máximo.
5. Colapsar; limitar cada pixel ao intervalo [min_k, max_k] das entradas (acumuladores extras de min/max, podem ser só em luminância com ganho proporcional) para conter overshoot e halos de inversão.

Uso indicado: pelos, cerdas, teias, estruturas translúcidas. O retoque combinando os dois resultados (prática padrão no Zerene) fica como evolução possível.

### 5.4 Memória e tempo (estimativas, não medições)

Tamanho de um frame: 24 MP → 144 MB (u16 RGB) / 288 MB (f32 RGB); 61 MP → 366 MB / 732 MB. Uma pirâmide completa custa 4/3 disso (61 MP f32 RGB ≈ 976 MB). O LibRaw aloca internamente `image[4]` em u16 (≈ 8 bytes/px, 488 MB em 61 MP) mais o buffer RAW e o buffer de saída: ~1 GB de pico por decodificação de 61 MP.

| Etapa (61 MP) | Memória residente aproximada |
|---|---|
| Passe A | Y f32 (244 MB) + temporários (~500 MB) + acumuladores em meia resolução (~250 MB) + decode (~1 GB) |
| Passe B | pirâmide de saída (976 MB) + pirâmide do frame (976 MB) + pesos (325 MB) + frame u16 (366 MB) + decode (~1 GB) ≈ 3,5–4 GB |
| PMax | pirâmide fundida (976 MB) + atividade (325 MB) + pirâmide do frame (976 MB) + decode ≈ 3,5 GB |

Referências externas de ordem de grandeza: Zerene recomenda ≥ 100 MB por megapixel; focus-stack ~100 MB/MP no default e ~50 MB/MP no mínimo.

Reduções possíveis: limitar níveis da pirâmide de blending (5 níveis permitem processar em **faixas horizontais** com margem de 2^5 × 2 ≈ 64–128 px); processar canal a canal; nunca decodificar mais de 1–2 RAWs de 61 MP em paralelo (paralelizar dentro do frame com rayon em vez de entre frames).

Tempo: dominado por decodificação RAW (AHD, single-thread no LibRaw salvo build com OpenMP) e pelo warp; ordem de segundos por frame de 61 MP por passe **[estimativa]**. O método primário decodifica cada frame três vezes (alinhamento em `half_size`, passe A, passe B). Para evitar a terceira decodificação, o passe A pode gravar o frame alinhado em cache de disco (formato nativo `.v` do libvips, sem compressão, ~366 MB por frame de 61 MP; 100 frames ≈ 37 GB). Recomendo cache opcional, condicionado a espaço livre.

### 5.5 Streaming e o modelo demand-driven do libvips

O libvips avalia pipelines por demanda, região a região. Isso casa bem com operações por frame (blur, conv, warp, save), mas mal com a redução ao longo do stack: um "argmax sobre 100 imagens" como um único grafo exigiria as 100 fontes acessíveis aleatoriamente, e a fonte RAW (buffer do LibRaw) é um bloco monolítico em memória, não um arquivo com leitura por tiles. Recomendação de arquitetura:

- **Laço externo por frame em Rust**, com acumuladores explícitos (running max, running sums, pirâmide de saída). O stack nunca está inteiro na memória.
- **Dentro do frame**, usar libvips para o que ele faz bem (warp, blur, redimensionar) materializando o resultado com `vips_image_write_to_memory`/`vips_region_fetch`, ou implementar em Rust + rayon sobre planos f32 (pirâmide, medida de foco, guided filter com box filter por imagem integral ou passes separáveis).
- **Saída**: envolver o buffer final com `vips_image_new_from_memory` e gravar com `vips_tiffsave`; o save já é em streaming.
- O projeto de referência tem o padrão de operação customizada embutida via `vips_image_generate` (`chromors-backend-vips/src/custom.rs`), que permitiria escrever as etapas por frame como ops vips. É válido, mas não obrigatório; não vejo ganho em forçar a redução do stack para dentro do grafo.

---

## 6. Espaço de cor, linear vs gamma, float32

- **Medida de foco**: em valores **gamma-encodados**. Em luz linear o ruído de fóton cresce com o sinal e as sombras ficam com contraste numérico minúsculo, de modo que altas luzes dominam a decisão. Na codificação gamma a resposta é mais uniforme entre tons. Zerene e Helicon operam sobre os dados já renderizados.
- **Mistura**: fisicamente correta em linear, mas (a) nosso método primário mistura quase só dois frames adjacentes e praticamente iguais naquele pixel, então a diferença é desprezível; (b) pirâmides em linear produzem halos mais visíveis em torno de altas luzes. Recomendo **todo o pipeline de fusão em gamma**, que tem a vantagem adicional de que pixels vindos de um único frame atravessam o pipeline com valor inalterado (a menos de warp e ganho).
- **Ganho de exposição**: estimar e aplicar em **linear** (inverter a curva BT.709, multiplicar, reaplicar) ou, de forma equivalente, via LUT.
- **Interpolação do warp**: bicúbica em valores gamma-encodados reduz ringing em bordas de alto contraste em relação a linear. Clamp só no final.
- **Precisão**: float32 interno normalizado em [0,1]; converter para u16 apenas na gravação. Não é preciso dithering em 16 bits.

---

## 7. LibRaw: o que "default" realmente produz

### 7.1 Fatos verificados

Do código-fonte do LibRaw (master, `src/utils/init_close_utils.cpp`, `src/postprocessing/mem_image.cpp`, `dcraw_process.cpp`) e da documentação <https://www.libraw.org/docs/API-datastruct-eng.html>:

| Parâmetro | Default | Efeito |
|---|---|---|
| `output_bps` | **8** | Saída de 8 bits. Para 16 bits é preciso setar 16 |
| `gamm[0], gamm[1]` | **0.45, 4.5** | Curva BT.709 (potência 1/2,222, inclinação do trecho linear 4,5). **Não** é a curva sRGB (2,4 / 12,92) |
| `output_color` | **1 (sRGB)** | Primárias sRGB |
| `no_auto_bright` | **0** | Auto-bright **ligado** |
| `auto_bright_thr` | 0.01 | O ponto branco é escolhido pelo histograma de modo que ~1% dos pixels clipem |
| `bright` | 1.0 | |
| `highlight` | 0 | Clip de altas luzes |
| `use_camera_wb`, `use_auto_wb` | 0, 0 | White balance **daylight** derivado da matriz de cor, não o WB gravado pela câmera |
| `use_camera_matrix` | 1 | Perfil embutido só para DNG (ou quando `use_camera_wb` está ligado) |
| `user_qual` | −1 | `quality = 2 + !fuji_width` → **AHD (3)** para Bayer comum; X-Trans usa interpolação própria |
| `user_flip` | −1 | Rotação conforme o RAW |
| `half_size`, `four_color_rgb`, `med_passes`, `fbdd_noiserd` | 0 | |

Dois pontos que contrariam intuições vindas do dcraw:

1. **16 bits não implica linear.** No dcraw original, `-4` equivale a `-6 -W -g 1 1` (16 bits, sem auto-bright, gamma linear) **[de memória]**. No LibRaw, `output_bps = 16` muda apenas a profundidade: em `dcraw_make_mem_image`/`copy_mem_image` a curva `gamma_curve(gamm[0], gamm[1], 2, (t_white << 3) / bright)` é aplicada tanto para 8 quanto para 16 bits. Ou seja, "defaults + 16 bits" = **16 bits, gamma BT.709, sRGB, com auto-bright**.
2. **Auto-bright é por imagem.** `t_white` é calculado do histograma de cada frame. Como é um ganho linear aplicado antes da curva, frames de um mesmo bracket podem sair com ganhos diferentes (o histograma muda com o foco e o bokeh) e ~1% dos pixels mais claros é clipado.

A documentação do `dcraw_process` avisa que ele é "intended solely for demonstration and testing purposes"; é mesmo assim o caminho padrão usado por praticamente todos os consumidores.

Versões: o sistema de desenvolvimento tem `libraw-dev 0.21.4` e `libvips-dev 8.16.1` (Debian 13); o master do LibRaw declara 0.23.0. Os defaults acima não mudaram entre essas versões **[conferido só no master]**.

### 7.2 Tensão com os requisitos

"LibRaw com settings default" + "TIFF 16-bit preservando faixa dinâmica" não são simultaneamente satisfeitos ao pé da letra:

- 8 bits (default literal) não serve; `output_bps = 16` é desvio obrigatório.
- Auto-bright default clipa altas luzes (perda de faixa dinâmica) e introduz ganho variável entre frames (flicker artificial).

Opções:

| Opção | Parâmetros | Consequência |
|---|---|---|
| A. Literal | defaults + `output_bps=16` | Igual ao `dcraw_emu -6`/`dcraw -6`. Clipa ~1%, ganho por frame variável; nossa normalização de ganho (2.6) compensa a variação, mas o clip é irrecuperável |
| **B. Recomendada** | defaults + `output_bps=16` + `no_auto_bright=1` | Sem clip adicional e brilho consistente entre frames. Imagem tipicamente **mais escura** que a opção A (sem o esticamento do histograma) |
| C. Auto-bright consistente | decodificar com B, calcular um único ganho para o grupo (ex.: percentil 99 sobre todos os frames) e aplicar a todos | Aparência próxima do default, consistente no grupo; o clip passa a ser decisão nossa (pode-se usar limiar menor, como 0,001 sugerido na doc) |

Também vale confirmar com o dono do produto se "default" inclui o **white balance daylight**: a maioria dos usuários espera o WB da câmera (`use_camera_wb=1`). Como é hard requirement declarado, mantenho o default e registro a decisão na tabela final.

### 7.3 Saída TIFF

- Gravar u16 RGB com `vips_tiffsave`. Compressão: nenhuma, LZW ou deflate/zstd com predictor horizontal (default do libvips para essas compressões); `bigtiff` quando passar de 4 GB (61 MP × 6 bytes = 366 MB, não precisa). A doc do `tiffsave` usa `bitdepth` apenas para reduzir imagens de 8 bits a 1/2/4 bits; **16 bits é obtido pelo formato da imagem (`VIPS_FORMAT_USHORT`)**, não por esse argumento.
- **Perfil ICC**: os pixels estão em primárias sRGB com curva BT.709. O LibRaw, ao gravar TIFF por conta própria, embute um perfil descrito como "sRGB gamma 2.222 toe slope 4.5" (`postprocessing_utils_dcrdefs.cpp`). Para fidelidade, embutir perfil equivalente (metadado `icc-profile-data` do libvips) em vez de rotular como sRGB padrão, cuja curva difere levemente nas sombras. Alternativa: reencodar para a curva sRGB verdadeira e embutir sRGB padrão (mais compatível, altera os valores). Decisão na tabela.
- Copiar EXIF do frame de referência para a saída é desejável **[mecanismo via libvips a verificar]**.

### 7.4 Entradas não-RAW

JPEG/TIFF/PNG via `vips_image_new_from_file`. Converter para float32 [0,1] respeitando profundidade (u8/u16). Assumir que estão em codificação gamma (sRGB ou o perfil embutido); para a normalização de ganho, linearizar com a curva sRGB na ausência de perfil. Preservar e repassar o perfil ICC de entrada para a saída. Não misturar RAW e não-RAW no mesmo grupo (corte duro no agrupamento).

---

## 8. Bibliotecas

### 8.1 Projeto de referência (chromors)

Em `/tmp/claude-1000/s/460880431042/scratchpad/chromors`:

- `cpp/wrapper.h` (`vips/vips.h`, `glib-object.h`) e `cpp/wrapper_libraw.h` (`libraw/libraw.h`); bindgen 0.71 + pkg-config em `chromors-backend-vips/build.rs` e `chromors-backend-raw/build.rs` (exigem libvips ≥ 8.6 e libraw ≥ 0.19). **Atenção**: `pkg-config` não está instalado nesta máquina; é pré-requisito de build.
- `chromors-backend-vips/src/gobject.rs`: chamada genérica de operações por nome via `vips_operation_new` + propriedades GObject + `vips_cache_operation_buildp`. Qualquer operação do libvips fica acessível sem binding variádico. Já embrulhadas, entre outras: `gaussblur`, `conv`, `convsep`, `sobel`, `scharr`, `prewitt`, `canny`, `compass`, `rank`, `reduce`, `resize`, `shrink`, `subsample`, `zoom`, `embed`, `extract_area`, `crop`, `maxpair`, `minpair`, `ifthenelse`, `case`, `linear`, `math`, `fwfft`, `invfft`, `hist_find`, `tilecache`, `linecache`, `mosaic`, `merge`, `match`, `globalbalance`, `thumbnail_image`, `colourspace`, `cast`, `copy`.
- **Não embrulhadas** e necessárias aqui: `affine`, `similarity`, `mapim`, `tiffsave`, `thumbnail`/`thumbnail_buffer`, `phasecor`, `spcor`, `stats`.
- `custom.rs`: operação Rust embutida no pipeline por `vips_image_generate`. `region.rs`: leitura por região.
- `chromors-backend-raw`: `libraw_init`, `libraw_open_file`/`open_buffer`, `libraw_unpack`, `libraw_unpack_thumb`, `libraw_dcraw_process`, `libraw_dcraw_make_mem_image`, `libraw_dcraw_make_mem_thumb`, `libraw_dcraw_clear_mem`, `libraw_close`, setters `libraw_set_output_bps`, `libraw_set_gamma`, `libraw_set_no_auto_bright` etc., e acesso direto a `params` (inclui `half_size`). O acesso direto a structs depende de os headers do build serem os da biblioteca linkada.

### 8.2 libvips: o que usar

| Necessidade | Operação | Nota |
|---|---|---|
| Miniaturas do browser | `vips_thumbnail` / `vips_thumbnail_buffer` | Shrink-on-load para JPEG. Para RAW: `libraw_unpack_thumb` → JPEG embutido → `thumbnail_buffer` (não decodificar o RAW para miniatura) |
| Warp translation/similarity/affine | `vips_affine` (matriz 2×2 + `odx/ody`, `oarea`, `interpolate`, `extend`) ou `vips_similarity` | Interpolador bicúbico |
| Warp homography/cylindrical/radial | `vips_mapim` com imagem de índices (gerada por `vips_xyz` + aritmética, ou em Rust) | Custo maior; `vips_quadratic` é alternativa para modelos polinomiais |
| Filtros | `vips_gaussblur`, `vips_conv`/`convsep`, `vips_sobel`/`scharr`, `vips_logmat` + `conv`, `vips_rank` | |
| Pirâmide | `vips_reduce`/`shrink`/`resize` e `vips_zoom`/`resize` | Ou Rust puro |
| Seleção/aritmética | `vips_maxpair`, `vips_ifthenelse`, `vips_case`, `vips_bandrank`, `vips_sum`, `vips_linear` | Úteis só em lotes pequenos |
| Estatística/correlação | `vips_stats`, `vips_avg`, `vips_deviate`, `vips_hist_find`, `vips_phasecor`, `vips_spcor`, `vips_fastcor` | |
| Gravação | `vips_tiffsave` | Seção 7.3 |
| Cache | `vips_tilecache`, `vips_copy_memory` | |

`vips_mosaic`/`vips_merge`/`vips_match`/`vips_globalbalance` são voltadas a mosaicos panorâmicos: `vips_match` ajusta um transform de primeira ordem a partir de **dois** tie-points com busca local opcional, sem estimação robusta; não servem como alinhador de stacks. `vips_dcrawload` existe na documentação atual (8.19), mas o código-fonte fixa Rec.2020 linear (`output_color=8`, `gamm=1,1`), `use_camera_wb=1`, `user_flip=0` e auto-bright opcional; viola "defaults do LibRaw" e não existe na 8.16 instalada. **Usar o FFI próprio do LibRaw.**

Fontes: <https://www.libvips.org/API/current/function-list.html>, <https://www.libvips.org/API/current/method.Image.tiffsave.html>, <https://github.com/libvips/libvips/blob/master/libvips/foreign/dcrawload.c>.

### 8.3 O que precisa ser implementado em Rust

RANSAC + solvers (similarity 2 pontos, affine 3, homography DLT 4 com normalização de Hartley) sobre `nalgebra`; refinamento ECC/Gauss-Newton; ajuste global da cadeia; métricas de outlier (tiles, correlação de fase com `rustfft`/`realfft`); medida de foco e acumuladores; mapa de profundidade (mediana ponderada, pull-push, guided filter); pirâmides e blending; normalização de ganho; orquestração por frame e controle de memória.

### 8.4 Detecção e casamento de features: opções (crates.io em 2026-12-03)

| Opção | Versão / última atualização | Avaliação |
|---|---|---|
| `kornia-imgproc` | 0.2.0, 2026-09-26, Apache-2.0, projeto kornia-rs ativo | Tem **SIFT** (`sift_detect_and_compute`, `SiftConfig`, `SiftWorkspace` reutilizável, descritores 128-D, `sift_match_descriptors`), ORB, FAST, LK piramidal, `warp_perspective`. Entrada `&[f32]` + largura/altura, fácil de alimentar a partir de buffers vips. Não vi API de homography/RANSAC no índice do crate. **Candidato principal**; qualidade e desempenho do SIFT precisam de spike |
| `opencv` | 0.102.0, 2026-11-08, MIT, muito ativo | Completo (SIFT, AKAZE, `findHomography`, `estimateAffinePartial2D`, `findTransformECC`). Custo: OpenCV 4 + libclang no build, distribuição pesada em três plataformas. Não está instalado nesta máquina. **Plano B** se o spike do kornia falhar; aceitável porque o app já depende de libs C de sistema |
| `pure-sift` | 0.2.0, 2026-11-23 (criado 2026-11-12), MIT/Apache | SIFT + matcher + RANSAC similarity e homography, `forbid(unsafe_code)`. Recém-nascido, autor único, quase sem uso. Promissor mas imaturo; observar |
| `lowe-sift` | 0.2.1, 2026-05-29, MIT | Implementação de referência legível, declaradamente não otimizada. Boa base de estudo ou para vendorizar |
| `sift-features` | 0.1.0, 2024-09 | Compatível com OpenCV; parado |
| `akaze` / `cv` (rust-cv) | 0.7.0 / 0.6.0, 2020-06 | Sem releases há seis anos. Evitar |
| `imageproc` | 0.27.0, 2026-06 | Cantos FAST, BRIEF, projeções; sem detector invariante a escala. Insuficiente sozinho |
| SIFT próprio | — | ~1000 linhas; viável (patente expirada), dá controle total (ex.: descartar oitavas finas). Plano C |
| `arrsac` 0.11.0 (2025-08) + `sample-consensus` 1.0.2 (2021) | | Funcionam, mas RANSAC para modelos 2D é pequeno o bastante para escrever em casa e evitar o ecossistema rust-cv parado |
| `nalgebra` 0.35.0, `levenberg-marquardt` 0.15.0, `rustfft` 6.4.1, `rayon` 1.12.0, `kamadak-exif` 0.6.2, `image_hasher` 3.1.1 | | Maduros e mantidos |

Recomendação: definir traits internos (`FeatureExtractor`, `Matcher`, `TransformEstimator`) e começar com `kornia-imgproc`; RANSAC próprio. ORB/AKAZE não são prioridade: descritores binários são mais rápidos, porém menos robustos a blur e mudança de escala fina, que é exatamente o nosso caso.

### 8.5 gpui

Só o pertinente a previews: `gpui` 0.2.2 e `gpui-component` 0.12.0 no crates.io. As imagens de UI são texturas RGBA/BGRA de 8 bits **[formato exato da API a verificar]**; gerar miniaturas e previews em thread de fundo (libvips não deve rodar na thread de UI), reduzindo para o tamanho de exibição e convertendo de u16/f32 para u8 só nessa fronteira. Previews de resultado e do mapa de profundidade podem vir do "modo rápido" (5.2) em resolução reduzida.

---

## 9. Pipeline recomendado de ponta a ponta

| # | Estágio | Entrada → saída (tipos) | Quem faz |
|---|---|---|---|
| 1 | Varredura do diretório | caminhos → metadados (timestamp, câmera, lente, focal, dimensões) | LibRaw (`open_file` sem `unpack`) para RAW; libvips/`kamadak-exif` para o resto |
| 2 | Miniaturas | preview JPEG embutido ou arquivo → RGBA8 ~256 px (cache em disco) | `libraw_unpack_thumb` + `vips_thumbnail_buffer`; `vips_thumbnail` |
| 3 | Descritor global | miniatura → vetor f32 32×32×3 | Rust (ou `vips_gaussblur` + `resize`) |
| 4 | Agrupamento | sequência ordenada → grupos; SIFT nos pares ambíguos | Rust; `kornia-imgproc` (SIFT); RANSAC próprio |
| 5 | Decodificação de alinhamento | RAW → luminância f32 ~2000 px (`half_size`) | LibRaw + libvips (`resize`) |
| 6 | Alinhamento pareado | pares vizinhos (+ saltos) → transforms 3×3 f64, matches, RMSE | SIFT + RANSAC + ECC em Rust |
| 7 | Detecção de outliers | transforms + pares alinhados reduzidos → status por frame, máscaras de movimento opcionais | Rust (+ `rustfft`); warps de teste via `vips_affine` |
| 8 | Ajuste global | cadeia → T_k→ref, escolha da referência (menor FOV), retângulo de crop | Rust (`nalgebra`) |
| 9 | Ganhos de exposição | pares passa-baixa lineares → g_k | Rust |
| 10 | Passe A (análise) | RAW → u16 RGB (LibRaw, 16 bits) → f32 → ganho → warp único → Y → F_k → acumuladores em meia resolução | LibRaw; `vips_affine`/`mapim`; Rust + rayon |
| 11 | Mapa de profundidade | acumuladores → d(x) f32 contínuo + confiança | Rust |
| 12 | Passe B (renderização) | frames alinhados (redecodificados ou do cache `.v`) + d → pirâmide de saída f32 RGB | LibRaw/libvips; Rust + rayon |
| 13 | Saída | f32 RGB → clamp → u16 → TIFF 16-bit com ICC e EXIF, um por grupo | `vips_image_new_from_memory` + `vips_tiffsave` |

Método secundário (PMax): substitui 10–12 por um único passe com pirâmide fundida e atividade.

Paralelismo: estágios 1–4 paralelos por arquivo; 5–7 paralelos por par; 10 e 12 sequenciais por frame com paralelismo interno; grupos processados um por vez (memória).

---

## 10. Decisões em aberto para o dono do produto

| # | Decisão | Opções | Recomendação |
|---|---|---|---|
| 1 | Auto-bright do LibRaw | A: default literal (clipa ~1%, ganho por frame) / B: `no_auto_bright=1` / C: ganho único por grupo | **B**, com C como opção de "brilho automático" |
| 2 | White balance | default daylight / WB da câmera | Manter default por ser requisito; oferecer WB da câmera como opção, pois é o que o usuário espera ver |
| 3 | Curva e perfil do TIFF | BT.709 como o LibRaw entrega + ICC equivalente / reencodar para sRGB padrão | Manter BT.709 + ICC equivalente (fidelidade aos defaults) |
| 4 | Método de fusão default | DMap guiado / pirâmide PMax | **DMap guiado** default; PMax como segunda opção selecionável por grupo |
| 5 | Modelo de alinhamento default | Auto / similarity / outros | **Auto** restrito a {scale+translation, similarity, homography com salvaguardas}; similarity como fallback fixo |
| 6 | Cylindrical/Spherical | implementar por paridade com Photoshop / omitir | Omitir na v1 (sem uso em focus stacking) |
| 7 | Frame de referência | menor FOV / meio / primeiro | **Menor FOV** |
| 8 | Bordas | crop para interseção / canvas da referência / união | **Crop para interseção** |
| 9 | Outliers | excluir frame inteiro / mascarar por tile | Excluir na v1, com relatório de métricas; máscara por tile na fase 2 |
| 10 | Ação sobre suspeitos em lote | excluir automaticamente / pausar e perguntar / processar e avisar | Processar excluindo os "excluídos", manter "suspeitos" e sinalizar o grupo para revisão |
| 11 | Biblioteca de features | kornia-imgproc / opencv / SIFT próprio | kornia-imgproc após spike; opencv como plano B |
| 12 | Cache de frames alinhados em disco | sempre / nunca / se houver espaço | Opcional, automático quando houver espaço livre suficiente |
| 13 | Requisito mínimo de RAM | 8 GB (exige modo em faixas) / 16 GB | 16 GB para 61 MP na v1; modo em faixas depois |
| 14 | Normalização de vinheta | ligada / desligada | Desligada por default |
| 15 | Compressão do TIFF | nenhuma / LZW / deflate / zstd | Deflate + predictor (zstd tem menor compatibilidade com leitores antigos) |
| 16 | Grupos com RAW e não-RAW | permitir / proibir | Proibir |

---

## 11. Riscos

1. **Conflito de requisitos no RAW** (seção 7.2): seguir os defaults ao pé da letra clipa altas luzes e gera flicker entre frames. Precisa de decisão explícita antes da especificação.
2. **SIFT do `kornia-imgproc` não validado**: só confirmei a existência da API no docs.rs. Qualidade, desempenho e estabilidade da API (crate em 0.2.0) são desconhecidos. Mitigação: trait + spike com stacks reais + plano B (opencv) e C (implementação própria).
3. **Limiares não calibrados**: todos os números das seções 1 e 3 são heurísticas iniciais. Sem um conjunto de teste rotulado (tripé, mão livre, vento, sujeito vivo, macro profundo) haverá falsos positivos/negativos. Mitigação: limiares configuráveis, métricas visíveis, agrupamento e exclusão editáveis.
4. **Halos em descontinuidades de profundidade** continuam sendo o ponto fraco do método primário; guided filter e blending reduzem, não eliminam. Sem ferramenta de retoque, o método secundário é a única válvula de escape.
5. **Frames extremos muito desfocados**: poucos keypoints; dependência do refinamento direto (ECC), que precisa ser escrito e testado por nós.
6. **Deriva da cadeia** em stacks longos se o ajuste global com elos de salto não for implementado.
7. **Memória em 61 MP**: ~4 GB de pico no nosso pipeline mais ~1 GB do LibRaw; paralelismo ingênuo entre frames estoura a RAM.
8. **Tempo**: três decodificações por frame no método primário; 100 frames de 61 MP podem levar vários minutos por grupo. Mitigação: cache em disco, `half_size` no alinhamento, LibRaw com OpenMP se disponível.
9. **Metadados de foco** dependem de fabricante; o agrupamento não pode depender deles. Timestamps com resolução de 1 s não separam rajadas rápidas de cenas diferentes; por isso a verificação visual é obrigatória.
10. **ABI do FFI**: acesso direto a structs do LibRaw via bindgen quebra se headers e biblioteca divergirem (0.21 no sistema, 0.23 no upstream). Preferir os setters da C API quando existirem e fixar a versão mínima.
11. **Fontes não reconferidas**: descrições das opções do Photoshop (helpx retornou 403), manual do Enfuse (404), parâmetros numéricos do GFF, conclusão de Pertuz et al. e detalhes de Wang & Chang foram citados de memória.
12. **Movimento do sujeito** (insetos vivos, vento): nenhum algoritmo de fusão resolve; a detecção por tile apenas evita compor fragmentos errados.

---

## 12. Fontes

Consultadas nesta sessão:

- Zerene Stacker FAQ e "How to use it": <https://zerenesystems.com/cms/stacker/docs/faqlist>, <https://zerenesystems.com/cms/stacker/docs/howtouseit>
- Helicon Focus help: <https://www.heliconsoft.com/focus/help/english/HeliconFocus.html>
- focus-stack (Petteri Aimonen), README e `docs/Algorithms.md`: <https://github.com/PetteriAimonen/focus-stack>
- LibRaw, estruturas e API: <https://www.libraw.org/docs/API-datastruct-eng.html>, <https://www.libraw.org/docs/API-CXX.html>
- LibRaw, código (defaults, curva gamma, auto-bright, makernotes): <https://github.com/LibRaw/LibRaw/blob/master/src/utils/init_close_utils.cpp>, <https://github.com/LibRaw/LibRaw/blob/master/src/postprocessing/mem_image.cpp>, <https://github.com/LibRaw/LibRaw/blob/master/src/postprocessing/dcraw_process.cpp>, <https://github.com/LibRaw/LibRaw/blob/master/libraw/libraw_types.h>
- libvips: <https://www.libvips.org/API/current/function-list.html>, <https://www.libvips.org/API/current/method.Image.tiffsave.html>, <https://www.libvips.org/API/current/ctor.Image.dcrawload.html>, <https://github.com/libvips/libvips/blob/master/libvips/foreign/dcrawload.c>
- Crates (API do crates.io e docs.rs): <https://docs.rs/kornia-imgproc/latest/kornia_imgproc/all.html>, <https://crates.io/crates/pure-sift>, <https://crates.io/crates/lowe-sift>, <https://crates.io/crates/opencv>, <https://crates.io/crates/arrsac>, <https://crates.io/crates/akaze>, <https://crates.io/crates/imageproc>

Referências bibliográficas (citadas de memória; conferir antes de uso formal):

- Burt & Adelson, "The Laplacian Pyramid as a Compact Image Code", IEEE Trans. Commun., 1983; "A Multiresolution Spline with Application to Image Mosaics", ACM TOG, 1983.
- Burt & Kolczynski, "Enhanced image capture through fusion", ICCV 1993.
- Nayar & Nakagawa, "Shape from Focus", IEEE TPAMI, 1994.
- Forster, Van De Ville, Berent, Sage & Unser, "Complex Wavelets for Extended Depth-of-Field", Microscopy Research and Technique, 2004: <http://bigwww.epfl.ch/publications/forster0404.html>
- Agarwala et al., "Interactive Digital Photomontage", SIGGRAPH 2004: <https://grail.cs.washington.edu/projects/photomontage/>
- Lowe, "Distinctive Image Features from Scale-Invariant Keypoints", IJCV, 2004.
- Mertens, Kautz & Van Reeth, "Exposure Fusion", Pacific Graphics 2007.
- Evangelidis & Psarakis, "Parametric Image Alignment Using Enhanced Correlation Coefficient Maximization", IEEE TPAMI, 2008.
- Wang & Chang, "A Multi-focus Image Fusion Method Based on Laplacian Pyramid", Journal of Computers 6(12), 2011.
- He, Sun & Tang, "Guided Image Filtering", IEEE TPAMI, 2013; He & Sun, "Fast Guided Filter", arXiv:1505.00996.
- Li, Kang & Hu, "Image Fusion with Guided Filtering", IEEE TIP 22(7), 2013.
- Pertuz, Puig & Garcia, "Analysis of focus measure operators for shape-from-focus", Pattern Recognition 46(5), 2013.
