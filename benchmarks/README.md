# Reproducible playback benchmarks

No performance results are claimed until these tests run on actual hardware. Install Python 3 and `pip install psutil`. Use the same player version, window size, codec, display and settings across each pair. Close other player instances. Use an actual 2.35:1 video at 1920×816 and 3840×1632 (1080p/4K canvas); run three repetitions per configuration. Set the display to 1920×1080 or 3840×2160 respectively. Record CPU model, GPU, driver, OS, hardware decoding mode, FPS and dropped frames. Monitor GPU utilization separately using your platform's GPU tool. CPU above 100% means more than one logical core is used.

Example (Linux, mpv; replace paths and use an isolated config containing the plugin for the second command):

```sh
python benchmarks/measure.py --label 1080p-baseline --output benchmarks/results/1080p-base.json -- mpv --no-config --vo=gpu-next --fs --loop-file=inf /path/to/1080p.mp4
python benchmarks/measure.py --label 1080p-glow --output benchmarks/results/1080p-glow.json -- mpv --config-dir=/path/to/glow-config --vo=gpu-next --border-background=color --fs --loop-file=inf /path/to/1080p.mp4
```

Repeat with 4K video and 4K display. Set `benchmark=yes` in the mpv script options to record capture request-to-reply median and p90; that is not total frame render latency. For VLC compare both runs with `--avcodec-hw=none` to isolate filter cost, then separately compare the default hardware-decoding baseline to show the full impact of enabling glow. Use VLC `--no-one-instance --loop` and a real video output, not dummy output. The supplied script records process CPU and RSS, not GPU usage, dropped frames, or verified playback; inspect the logs and visible output.

| Player / resolution | Baseline CPU / RAM | Glow CPU / RAM | Dropped frames | Result |
|---|---|---|---|---|
| mpv 1080p | Pending | Pending | Pending | Not measured |
| mpv 4K | Pending | Pending | Pending | Not measured |
| VLC 1080p | Pending | Pending | Pending | Not measured |
| VLC 4K | Pending | Pending | Pending | Not measured |
