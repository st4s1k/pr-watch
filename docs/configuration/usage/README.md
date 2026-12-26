# Usage

See how much of your plan PR Watch uses, across every edition and active provider. Back to [Configuration](../README.md) or the [README](../../../README.md).

Open Usage from the **Usage** button on the right rail, or with **View › Show Usage**.

![Settings, Usage](settings-usage.png)

## What Usage shows

Usage shows one view per active subscription source. Those sources are Claude Code, Antigravity Claude, and Antigravity Gemini. Your own interactive sessions are never held.

| Part | Shows |
| --- | --- |
| Source picker | Switches the active subscription chart when more than one provider is active. |
| **5-hour window** | Short window usage percent and reset time. |
| **This week** | Weekly percent, reset time, pace pill, and any active hold pill. |
| **Calendar** | Share of the 7-day week elapsed. |
| **Runs out** | When the week would hit 100 % at current pace. |
| Other sources | Compact one-line summary for each non-selected source. |

## Charts and drill-down

Use the **Week | Day | 5h** switcher above the chart. Click any day on **Week** to open **Day**. Use the adjacent day short-name links to step through days, or **Back to the week** to return.

| View | Shows |
| --- | --- |
| **Week** | Weekly total, PR Watch vs Your sessions split, **Daily budget** staircase, pace gate lines, and hover readout. |
| **Day** | Hourly usage bars under an **Each hour** line, daily pace lines scaled to the full day, the **Active 5h** span above the plot, the day's real start and end clock in the heading, and a breakdown table. |
| **5h** | Current 5-hour window curve, 5h pace line, caller split, and reset time. |

PR Watch keeps 15-minute snapshots per active subscription source in `pr-watch.db`. It filters small downward jitter up to 1 % and records mid-week quota refills.

## Read my plan's usage

When Claude Code is active, turn on **Read my plan's usage** (`usage.read`) to read `/usage` numbers using your local login. It is read-only and stays on this Mac. Turning it on with no limit set puts both safety stops at 90 %. Antigravity pools read automatically without this switch.

## Pace gate and safety stops

Pick **PR Watch may use** next to the chart switcher to control how background passes pace themselves.

| Mode (`usage.mode`) | Controls | What it does |
| --- | --- | --- |
| **Whole week** (`whole`) | Hard stops only | No pace gate; only the 5h and week safety stops hold passes. |
| **Workdays** (`workdays`) | **Keep per workday** (`usage.keep_day`) | Reserves % for each remaining workday. |
| **Calendar** (`calendar`) | **Follow the week's line**, **Ahead at most**, **Spend now** + **until**, **Pause from**, **Corner**, **Resume** + **Gap** | Shapes a smooth pace curve across the week with hysteresis. |

Under the grid, **Stop PR Watch when I'm at** sets hard limits (`usage.stop_window`, `usage.stop_week`). Those limits count PR Watch, your sessions, web, and mobile.
Under the session-kind table, **Model per review ›** opens review model settings.

## Settings reference

| Key | Type | Default |
| --- | --- | --- |
| `usage.read` | Switch | `false` |
| `usage.mode` | `whole`, `workdays`, `calendar` | `whole` |
| `usage.follow_line` | Switch | `false` |
| `usage.points` | Number (`-100` to `50` %) | `0` |
| `usage.keep_day` | Number (`0` to `100` %) | `8` |
| `usage.pause_start` | Number (`0` to `100`, start slope) | `2` |
| `usage.corner` | Number (`0` to `10`) | `1` |
| `usage.spend` | Number (`0` to `50` %) | `0` |
| `usage.spend_at` | Epoch seconds or empty | Empty |
| `usage.spend_end` | Epoch seconds or empty (after it, **Spend now** fades out) | Empty |
| `usage.resume` | Switch | `false` |
| `usage.gap` | Number (`0` to `100` %) or empty | Default gap |
| `usage.week` | `5`, `10`, `20`, `30`, `50` or empty | Empty |
| `usage.window` | `5`, `10`, `20`, `30`, `50` or empty | Empty |
| `usage.stop_week` | `70`, `80`, `90` or empty | Empty |
| `usage.stop_window` | `70`, `80`, `90` or empty | Empty |
