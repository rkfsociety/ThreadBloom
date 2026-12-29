## Spool technical study · pending final approval

[Five stages on ivory and wine](comparison.png) · [60 fps presentation](winding.mp4) · [Isolated WebGL timing probe](probe.html)

The approved 205×312 maple body is loaded once from ../000.png. Its reduced version matches ../000-63.png. A projected helix with 20 turns and a 9.48 px axial pitch uses grain from ../../yarn.png. Fill is measured in turns (0, 5, 10, 15, 20). The exposed front half advances left to right. The back is hidden and its travel time is omitted. No body rotation or flying thread is simulated. thread.png and phase.png are static review layers. The offline renderer uses floating point phase.

Run bash video.sh here with Node, sharp, @napi-rs/canvas, Noto Sans and FFmpeg. 481 source samples at 60 Hz plus endpoint holds. Compare lossless frames before video compression. Each sample checks the original RGBA values outside the permitted winding envelope, including 34,343 protected pixels, and monotonic channel changes relative to the empty body. At most 170 source pixels changed per step. Both sizes at all five milestones are compared to exported PNGs.

### Device performance remains unverified

Serve this directory over HTTP on a trusted network and open probe.html in an Android browser. The probe compares 8 static instances against 8 animated instances using 41×63 sprites and quantized phase. One instanced draw, no texture uploads during the loop, up to 20,664 fragment positions before overdraw. This measures browser frame intervals only. It approximates the effect using three texture reads instead of one and does not measure native wgpu GPU time. Only script syntax was checked here.

For thermal validation, collect matched idle and animated runs at fixed brightness and refresh rate, from equal starting temperatures, with repeat runs in reverse order. Record thermal status and temperatures on a connected handset over a sustained interval. Compare Android frame pacing and power again in a separate native test before rollout. No Android performance or thermal result is claimed.
