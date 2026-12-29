# Handmade Atelier · review kit

Independent sRGB layers in art/review/atelier. Transparent edges with straight alpha for PNGs. Opaque cloth and review exports use JPEG. Keep all copy separate. Preview outputs must never be sampled as input.

|Resource|Purpose|
|---|---|
|body.png · 205×312|Natural wood shaft and dyeable wooden ends|
|yarn.png · 229×240|Independent winding|
|flower.png · 464×461|Embroidered floral ornament|
|cross.png · 136×136|Raised crossing floss|
|wood.png · 676×676|Wooden hoop|
|linen.jpg · 624×624|Empty board cloth|
|wine.jpg · 720×1600|Textile backdrop|
|action.png · 648×178|Embroidered velvet button|
|panel.png · 728×158|Wood and fabric support|
|available, dormant, empty, tunnel · PNG 144×144 each|Equal square sockets|

## Reproduction and provenance

[Home](art/review/atelier/home.jpg) and [gameplay](art/review/atelier/game.jpg) are 720×1600 offline studies. [Material proof](art/review/atelier/proof.jpg) is 880×650. Keep these out of runtime atlases.

OpenAI ImageGen produced six isolated text-only originals in two groups. Each object was extracted on its own transparent canvas with ImageMagick, alpha cleaned, trimmed, resized and padded. No interface images were used. The deterministic [compositor](art/review/atelier/render.cjs) builds the timber hoop, cloth, recesses, seam, control glyphs, type and badges separately. Run `node art/review/atelier/render.cjs` with @napi-rs/canvas, sharp and Noto Sans/Serif. It reads the six original PNGs and assets/levels/bloom.json. The two opaque cloth swatches are regenerated each run.

Review fixture for level one uses the first 23 bottom stitches on a 32-thread spool, exposing linen at the top after gravity. The 48×48 board is 624 px square. Filter each crossing to 12 px on 13 px pitch. Cells are 80 px apart and every gameplay body uses the same 63 px height. The enlarged menu emblem and material proof use the same proportions. Counters are a final type layer. These images do not certify Android animation, performance or solver behaviour.

Inspect at native scale and reduced size. Require clear outermost PNG rows and columns, zero RGB at zero alpha and no fringe on light or wine cloth. Use alpha-aware resizing. Never resize a finished screen into a game asset.
