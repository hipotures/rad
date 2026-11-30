# RTX 4090 48-Hour Autonomous Campaign Launcher

Self-contained, **reboot-resumable** 48-hour campaign for `gpu-neon` (RTX 4090, 16 CPU cores, 62 GiB RAM, 0 Swap).

## Option A: Full Automatic Resume After Host Reboot (`systemd --user`, Recommended)

`gpu-neon` already has `Linger=yes` enabled for `user`, so a user systemd unit starts automatically on boot without requiring an SSH login (and includes `MemoryHigh=48G` / `MemoryMax=54G` guards for the 62 GiB / 0 Swap server):

```bash
cd ~/DEV/rad/matrix-multiplication-flip-graph
git pull --ff-only origin main
mkdir -p ~/.config/systemd/user
cp launchers/fmm-campaign-48h.service.txt ~/.config/systemd/user/fmm-campaign-48h.service
systemctl --user daemon-reload
systemctl --user enable --now fmm-campaign-48h.service
```

Check status or stop/disable when finished:

```bash
systemctl --user status fmm-campaign-48h.service
systemctl --user disable --now fmm-campaign-48h.service
```

## Option B: Manual Start & Manual Resume After Reboot (`nohup`)

`nohup` survives SSH disconnects, and after a physical reboot re-running the exact same command resumes from the last `.done` checkpoint:

```bash
cd ~/DEV/rad/matrix-multiplication-flip-graph
git pull --ff-only origin main
mkdir -p work/raw/campaign-48h-4090
nohup bash launchers/campaign-48h-4090.sh </dev/null >> work/raw/campaign-48h-4090/nohup.log 2>&1 &
```

(Or run inside `tmux` / `screen`: `bash launchers/campaign-48h-4090.sh`.)

> **Note:** Check `nvidia-smi` before launching so no older campaign (`campaign-v20-4090` / `campaign-v21-4090`) competes for the GPU.

## How Resume & Memory Safety Work

- **Locking (`flock`)**: `work/raw/campaign-48h-4090/campaign.lock` prevents accidental double launches; released automatically on reboot.
- **Checkpoints**: every finished job writes `work/raw/campaign-48h-4090/done/<job_id>.done` and is skipped on resume.
- **Crash recovery**: if a job was interrupted mid-run by a reboot, the script harvests and verifies any partial lifted/ZT schemes found before re-running that job.
- **Automatic best-scheme chaining**: every newly verified record (`fmm verify-struct`, `mismatches=0`) is promoted to `work/raw/campaign-48h-4090/best/<fmt>.scheme.txt`, logged to `WINNERS.tsv`, and automatically used as the starting point for all later cycles (including automatic `wg8 -> kg8` projection).
- **RAM budget (62 GiB / 0 Swap)**: the sparse row-op tape `f3lift` uses only a few MiB per thread; `fmm gpu` with `--lift-threads 12` was observed at ~0.4–1.5 GiB RSS on `st9`/`st10`/`wt9`/`ss8` (~60 GiB free). The systemd unit additionally caps memory at `MemoryHigh=48G` / `MemoryMax=54G`.

## Checking Live Progress & Harvesting Winners

```bash
bash launchers/harvest-48h.sh
```

To copy and re-verify all new winners into `runs/20261129T1003Z-structured-formats-n6/results/`:

```bash
bash launchers/harvest-48h.sh --copy-to-results
```

## Schedule Summary (6 cycles × ~8 hours = ~48 hours, 246 jobs)

- **Track 1 (`n=9, 10`)**: `st10`, `st9`, `wt9`, `kt9`, `ut9`, `uu9` (alternating `flags 233` & `1257`, `S=14` up to 448 slots, 12 lift threads).
- **Track 2 (`n=8` wide)**: `sg8`, `wg8` (auto-projects `kg8`), `ss8`, `sw8`, `ww8`, `sk8` in `S64 Z_T` (`flags 29`, `--pool-every 5`) + `kk8`, `wt8`, `st8`, `kt8`, `uk8`, `us8`, `uw8`.
- **Track 3 (`n=7` polish)**: `st7`, `wt7`, `uw7`, `uk7`, `sk7`, `sw7`, `ww7`, `kk7`, `ug7` under `flags 233`.
- **Track 4 (`n=5, 6` records)**: `kk5`, `sw5`, `ww5`, `ss5`, `uw5`, `uk6`, `uw6`, `wt6`, `sw6`, `ww6` under `flags 233`.
- **Track 5 (Octonions)**: `oct 25 -> 24 Q` cycling across diverse rank-25 starts (`slack 12..16`, `flags 233`) + `oct < 30 Z_T` (`flags 29` / `541`, `slack 16`).
