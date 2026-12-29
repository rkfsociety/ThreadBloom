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

OpenAI ImageGen produced the initial isolated objects from text. The revised neutral maple body was generated separately and masked to its silhouette. Partially transparent edges sample nearby opaque material. Each object was extracted on its own transparent canvas with ImageMagick, alpha cleaned, trimmed, resized and padded. No interface images were used. The deterministic [compositor](art/review/atelier/render.cjs) builds the timber hoop, cloth, recesses, seam, control glyphs, type and badges separately. Run `node art/review/atelier/render.cjs` with @napi-rs/canvas, sharp and Noto Sans/Serif. It reads the six original PNGs and assets/levels/bloom.json. The two opaque cloth swatches are regenerated each run.

## v0.18 · live textile material maps

The renderer now uses separate original grayscale material maps documented in
[`assets/materials/README.md`](assets/materials/README.md). A deterministic
Python source creates the repeat-safe velvet nap and low-contrast linen weave
tiles, plus the small longitudinal maple shaft grain. The maps are not derived
from the user's reference screenshots or any screen composite.

The Android wordmark uses Noto Serif Bold and controls use Noto Sans Bold.
Both font families are SIL Open Font License 1.1; their license is shipped in
the Android assets alongside the existing Noto license.

Review fixture for level one uses the first 23 bottom stitches on a 32-thread spool, exposing linen at the top after gravity. The 48×48 board is 624 px square. Rasterize two rounded overlapping strands with 4×4 subpixel samples on a 13 px pitch. The enlarged floss swatch remains independent. Cells are 80 px apart and every gameplay body uses the same 63 px height. The enlarged menu emblem and material proof use the same proportions. Counters are a final type layer. These images do not certify Android animation, performance or solver behaviour.

Inspect at native scale and reduced size. Require clear outermost PNG rows and columns, zero RGB at zero alpha and no fringe on light or wine cloth. Use alpha-aware resizing. Never resize a finished screen into a game asset.

## Second review · pending approval

[Spools](art/review/atelier/spools.jpg) and [components on light and dark grounds](art/review/atelier/parts.jpg) are 720×1600. [Winding](art/review/atelier/winding.mp4) shows a magnified view and a 63 px instance with the same fill. A curved mask rises over fixed strand spacing while the bundle gradually thickens. The material study does not simulate rotation or gameplay timing.

Run node art/review/atelier/check.cjs after rendering. For animation, create an empty frames directory, set FRAMES to its absolute path for the render command and encode with `ffmpeg -framerate 30 -i frames/%d.jpg -c:v libx264 -crf 17 -pix_fmt yuv420p -movflags +faststart winding.mp4`. No screenshots are used as source layers.

## Neutral maple spool · owner review pending

[Review directory](art/review/atelier/spool-study) · [Transparent](art/review/atelier/spool-study/transparent.png) · [Ivory](art/review/atelier/spool-study/ivory.png) · [Wine](art/review/atelier/spool-study/wine.png) · [720×1600 layout](art/review/atelier/spool-study/phone.png)

Run node art/review/atelier/spool-study/build.cjs with sharp and @napi-rs/canvas. The original Atelier body and yarn stay untouched. Each 205×312 straight-alpha PNG uses one neutral wooden layer with softened highlights and corrected edge colour. The visible yarn varies through 000, 025, 050, 075 and 100 percent using a stationary texture. The -63 suffix marks 41×63 exports. The phone sheet uses a checkerboard to represent transparency and shows the reduced exports at 1:1 on both backgrounds. No client imports.

## Continuous winding review

[Five stages, native-size exports, video and checks](art/review/atelier/spool-study/helix/README.md). The neutral maple base is visually accepted. This standalone technical study supersedes the earlier fill demonstration for review only. No shipping assets changed.
