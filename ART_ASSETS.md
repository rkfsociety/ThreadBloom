# ThreadBloom · 0.15.4 · Review only

[Standard](ART_STYLE.md) · [Prompts](ART_PROMPTS.md)

![Review in reading order](art/review/0.15.4/preview.png)

Original OpenAI ImageGen artwork from text alone. No supplied imagery or external references. The original transparent sheet was split offline by sprite, alpha cleaned, trimmed, proportionally downsampled and centred with ImageMagick. No runtime imports. Keep separate from assets/ui and level data.

All sprites are independent sRGB PNG, 8-bit RGBA with straight alpha, transparent margins and centre pivot. Dimensions include padding. No baked text. [preview.png](art/review/0.15.4/preview.png) is an opaque 840×650 RGBA PNG for comparison only. Read across each row.

|File|Pixels|Subject|
|---|---|---|
|[spool-empty.png](art/review/0.15.4/spool-empty.png)|176×176|Upright empty coral spool, hole in top flange, exposed cream spindle.|
|[spool-full.png](art/review/0.15.4/spool-full.png)|176×176|Derived full preview only. Never load as a separate body.|
|[hole.png](art/review/0.15.4/hole.png)|176×176|Deep indigo rounded square tunnel mouth with a soft mint lip. Leave the centre clear.|
|[button.png](art/review/0.15.4/button.png)|240×176|Blank mint horizontal pill with a raised face, 2:1.|
|[available.png](art/review/0.15.4/available.png)|176×176|Shallow mint rounded square socket, broad open centre.|
|[locked.png](art/review/0.15.4/locked.png)|176×176|Shaded lavender recess, blank floor.|
|[vacant.png](art/review/0.15.4/vacant.png)|176×176|Deep sky blue rounded square well, plain empty floor, shaded upper inside edge.|
|[panel.png](art/review/0.15.4/panel.png)|240×176|Blank warm ivory rounded rectangle, 1.45:1, unbroken face.|
|[coral.png](art/review/0.15.4/coral.png)|96×96|One plump coral #FF7079 X stitch, two equal cotton strands crossing, rising diagonal above falling diagonal.|
|[orange.png](art/review/0.15.4/orange.png)|96×96|One plump orange #FF922C X stitch, two equal cotton strands crossing, rising diagonal above falling diagonal.|
|[gold.png](art/review/0.15.4/gold.png)|96×96|One plump gold #FFCE32 X stitch, two equal cotton strands crossing, rising diagonal above falling diagonal.|
|[leaf.png](art/review/0.15.4/leaf.png)|96×96|One plump leaf #94CF51 X stitch, two equal cotton strands crossing, rising diagonal above falling diagonal.|
|[teal.png](art/review/0.15.4/teal.png)|96×96|One plump teal #20BEB4 X stitch, two equal cotton strands crossing, rising diagonal above falling diagonal.|
|[blue.png](art/review/0.15.4/blue.png)|96×96|One plump blue #389FF1 X stitch, two equal cotton strands crossing, rising diagonal above falling diagonal.|
|[violet.png](art/review/0.15.4/violet.png)|96×96|One plump violet #AC69DA X stitch, two equal cotton strands crossing, rising diagonal above falling diagonal.|
|[berry.png](art/review/0.15.4/berry.png)|96×96|One plump berry #ED427E X stitch, two equal cotton strands crossing, rising diagonal above falling diagonal.|

|[wrap.png](art/review/0.15.4/wrap.png)|176×176|Separate winding overlay. Four turns at y=48…135.|

## Review renders · 720×1600

[Home](art/review/0.15.4/home.png) · [Settings](art/review/0.15.4/settings.png) · [Butterfly 128²](art/review/0.15.4/game.png) · [Bloom 48²](art/review/0.15.4/density-bloom.png) · [Leaf 64²](art/review/0.15.4/density-leaf.png)

Offline design studies, never runtime inputs. Use Node with @napi-rs/canvas and Noto Sans. Run `node art/review/0.15.4/review.cjs` from the repository root. Read only the independent sprites and authored levels. Controls, lettering, badges and wrap geometry are drawn separately. The square tunnel and unavailable socket come from a second original text-only ImageGen pair. CLEAN=1 is for initial sprite preparation only. Discard alpha below 12/255, borrow nearby opaque RGB at soft edges, clear isolated samples and zero fully transparent RGBA.

Compare at 100%. Pitch is 13, 10 and 5 px respectively. Rack and active slot pitch is 80 px. Both use a 68 px spool canvas. The badge is 30 px with a 20 px digit. The review sheet shows fill stages, states and a separate badge example. No Android captures, motion tests or performance measurements are implied.
