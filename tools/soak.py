#!/usr/bin/env python3
"""Plays the real game for a long time and tells whether it stays quick, small and alive.

    python3 tools/soak.py --game target/release/mundarium --minutes 65 --out FOLDER [--world FILE | --seed 16 --size 512 --years 125]
                          [-- options for the game]

The player mostly watches, as on a second screen, and now and then casts a power, opens panels, changes maps, travels, saves and
loads. The game itself writes down its frame times and memory every ten seconds; this script turns them into numbers and a chart.
"""
import argparse, os, pathlib, statistics, subprocess, sys, time

POWERS = ["Rain", "Fire", "Harvest", "Lightning", "Storm", "Forest", "Flood", "Heal", "Tornado", "Herd", "Quake", "Meteor", "Plague", "Inspire", "Volcano", "Cleanse", "Bomb", "Discord", "Mist", "Atom", "Lance"]


def script(a, out):
    lines = ["set hints false", "focus on"]
    if a.world:
        lines += [f"load {a.world}", "wait 5"]
    else:
        lines += [f"new {a.seed} {a.size}", "speed 4", f"until {a.years}"]
    lines += [f"speed {a.speed}", "say", "observe on", "wait 60"]
    keep = out / "soak.mun"
    casts = 0
    for m in range(a.minutes):
        k = m % 8
        if m % 15 == 14:
            lines += ["print", f"save {keep}", "wait 10", f"load {keep}", "wait 3", f"speed {a.speed}", "observe on", "wait 45"]
        elif k in (1, 5):
            p = POWERS[casts % len(POWERS)]
            lines += ["observe off", f"town {casts % 7} 45", "wait 4", f"casttown {p} {casts % 7} 1", "wait 26", "observe on", "wait 29"]
            casts += 1
        elif k == 2:
            lines += ["key KeyC", "wait 10", "key KeyC", "key KeyG", "wait 10", "key KeyG", "key KeyB", "wait 10", "key KeyB", "wait 28"]
        elif k == 4:
            lines += [x for _ in range(6) for x in ("key KeyL", "wait 5")] + ["key KeyL", "wait 29"]
        elif k == 6:
            lines += ["observe off", "town 1 160", "wait 5", "wheel 500 300 6", "wait 5", "drag 600 350 300 250 right 2", "wait 5", "wheel 500 300 -8", "wait 10", "observe on", "wait 30"]
        elif k == 7:
            lines += ["speed 4", "wait 20", f"speed {a.speed}", "wait 40"]
        else:
            lines += ["wait 60"]
        if m % 5 == 0:
            lines.append("say")
    return lines + ["say", "print", f"shot {out / 'end.png'}", "quit"]


def read(log):
    rows = []
    for line in log.read_text(encoding="utf-8").splitlines():
        r = {}
        for part in line.split():
            k, _, v = part.partition("=")
            try:
                r[k] = float(v)
            except ValueError:
                pass
        if "t" in r and "fps" in r:
            rows.append(r)
    return rows


def slope(xs, ys):
    mx, my = statistics.fmean(xs), statistics.fmean(ys)
    d = sum((x - mx) ** 2 for x in xs)
    return sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / d if d else 0.0


def chart(rows, title):
    """Two small charts above each other, one measure each."""
    w, left, pw = 920, 64, 820
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} 430" font-family="system-ui, \'Segoe UI\', Helvetica, Arial, sans-serif">',
           f'<rect width="{w}" height="430" rx="10" fill="#1a1c22"/>', f'<text x="{left}" y="32" fill="#f2ead8" font-size="17" font-weight="600">{title}</text>']
    end = rows[-1]["t"]

    def panel(top, h, key, name, high, step):
        out.append(f'<text x="{left}" y="{top - 9}" fill="#b8ae99" font-size="13">{name}</text>')
        for i in range(int(high / step) + 1):
            y = top + h - h * i * step / high
            out.append(f'<line x1="{left}" y1="{y:.1f}" x2="{left + pw}" y2="{y:.1f}" stroke="#fff" stroke-opacity="{0.28 if i == 0 else 0.08}"/>')
            out.append(f'<text x="{left - 8}" y="{y + 4:.1f}" fill="#8f8674" font-size="11" text-anchor="end">{i * step:g}</text>')
        pts = " ".join(f'{left + pw * r["t"] / end:.1f},{top + h - h * min(r[key], high) / high:.1f}' for r in rows)
        out.append(f'<polyline points="{pts}" fill="none" stroke="#5b86d0" stroke-width="2" stroke-linejoin="round"/>')
        every = next(s for s in (10, 30, 60, 120) if end / 60 / s <= 12)
        for q in range(0, int(end // 60) + 1, every):
            out.append(f'<text x="{left + pw * q * 60 / end:.1f}" y="{top + h + 16}" fill="#8f8674" font-size="11" text-anchor="middle">{q} min</text>')

    most = max(r["rss_mb"] for r in rows)
    step = next(s for s in (50, 100, 200, 500) if most / s <= 5)
    panel(74, 130, "rss_mb", "Pamięć, MB", (int(most / step) + 1) * step, step)
    panel(268, 120, "fps", "Klatki na sekundę (średnia z 10 s)", 70, 10)
    return "\n".join(out) + "\n</svg>\n"


def main():
    # The console of Windows may speak an old code page.
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    p = argparse.ArgumentParser()
    p.add_argument("--game", required=True)
    p.add_argument("--out", required=True)
    p.add_argument("--minutes", type=int, default=65)
    p.add_argument("--world")
    p.add_argument("--seed", type=int, default=16)
    p.add_argument("--size", type=int, default=512)
    p.add_argument("--years", type=int, default=125)
    p.add_argument("--speed", type=int, default=2)
    p.add_argument("--title", default="Godzinny test prawdziwej gry")
    p.add_argument("rest", nargs="*")
    a = p.parse_args()
    out = pathlib.Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    if a.world:
        a.world = str(pathlib.Path(a.world).resolve())
    (out / "script.txt").write_text("\n".join(script(a, out)) + "\n", encoding="utf-8")
    log = out / "log.txt"
    log.unlink(missing_ok=True)
    cmd = [os.path.abspath(a.game), "--data", str(out / "data"), "--script", str(out / "script.txt"), "--log", str(log), "--mute"] + a.rest
    began = time.time()
    with open(out / "said.txt", "w", encoding="utf-8") as said:
        code = subprocess.run(cmd, stdout=said, stderr=subprocess.STDOUT, timeout=a.minutes * 60 + 5400).returncode
    rows = read(log)
    # Growing a world at full speed is not what is measured here.
    first = next((i for i, r in enumerate(rows) if r["year"] >= a.years), 0) if not a.world else 0
    rows = rows[first:]
    zero = rows[0]["t"]
    for r in rows:
        r["t"] -= zero
    calm = [r for r in rows if r["t"] >= 60]
    fps = sorted(r["fps"] for r in calm)
    mem = [r["rss_mb"] for r in calm]
    late = [r for r in calm if r["t"] >= 600] or calm
    n = max(1, min(30, len(calm) // 4))
    worst = sorted(calm, key=lambda r: -r["worst"])[:5]
    hours = [[r for r in rows if h * 3600 <= r["t"] < h * 3600 + 3600] for h in range(int(rows[-1]["t"] // 3600) + 1)]
    hours = [h for h in hours if len(h) >= 60]
    lines = [
        f"exit code {code}, {rows[-1]['t'] / 60:.1f} minutes measured, {(time.time() - began) / 60:.1f} in all",
        f"years {rows[0]['year']:.0f} to {rows[-1]['year']:.0f}, people {min(r['people'] for r in calm):.0f} to {max(r['people'] for r in calm):.0f}",
        f"FPS: mean {statistics.fmean(fps):.1f}, lowest twentieth {fps[len(fps) // 20]:.1f}, lowest ten seconds {fps[0]:.1f}",
        f"99 % of frames within {statistics.median(r['frame99'] for r in calm):.1f} ms (middle of all ten seconds)",
        f"memory: first five minutes {statistics.fmean(mem[:n]):.0f} MB, last five {statistics.fmean(mem[-n:]):.0f} MB, most {max(mem):.0f} MB",
        f"memory trend after ten minutes: {slope([r['t'] / 3600 for r in late], [r['rss_mb'] for r in late]):+.1f} MB per hour",
        "hour by hour, memory: " + ", ".join(f"{statistics.fmean(r['rss_mb'] for r in h):.0f}" for h in hours) + " MB",
        "hour by hour, FPS: " + ", ".join(f"{statistics.fmean(r['fps'] for r in h):.1f}" for h in hours),
        "longest frames: " + ", ".join(f"{r['worst']:.0f} ms at {r['t'] / 60:.0f} min" for r in worst),
    ]
    text = "\n".join(lines) + "\n"
    print(text, end="")
    (out / "report.txt").write_text(text, encoding="utf-8")
    (out / "chart.svg").write_text(chart(rows, a.title), encoding="utf-8")
    sys.exit(code)


main()
