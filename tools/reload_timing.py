"""Read native publication, host frame and monitor timings from a reload smoke run."""
import hashlib
import json
import math
import re
import statistics


def grid_obj(side, left=-.5):
    """Translate the complete grid, including interior points, on every edit."""
    if not 1 <= side <= 180:
        raise ValueError("grid side must be between 1 and 180")
    width = side + 1
    rows = [f"v {left + x/side:.9g} {y/side - .5:.9g} 0"
            for y in range(width) for x in range(width)]
    for y in range(side):
        for x in range(side):
            a = y * width + x + 1
            b = a + width
            rows.extend((f"f {a} {a+1} {b+1}", f"f {a} {b+1} {b}"))
    return "\n".join(rows) + "\n"


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def distribution(samples):
    require(samples and all(math.isfinite(v) and v >= 0 for v in samples), "invalid duration")
    return {"n": len(samples), "median": statistics.median(samples),
            "p99": sorted(samples)[len(samples)*99//100], "max": max(samples)}


def presentation_ms(times, count):
    if not isinstance(times, list) or len(times) != count:
        return None
    if any(type(t) not in (float, int) or not math.isfinite(t) or t <= 0 for t in times):
        return None
    if any(t <= prev for prev, t in zip(times, times[1:])):
        return None
    return [(t - prev) * 1000 for prev, t in zip(times, times[1:])]


def summarize(log, original, grid, warmup_frames=0):
    displays = re.findall(r"^MODEL DISPLAY (.+)$", log, re.M)
    require(len(displays) == 1, "expected one completed model trace")
    surface = json.loads(displays[0])
    n = surface["frames"]
    require(n >= 3 and surface["resolution"] == [1920, 1080] and not surface["resized"],
            "incomplete 1080p run")
    frames = [{key: int(value) for key, value in re.findall(r"(\w+)=(\d+)", line)}
              for line in log.splitlines() if line.startswith("MODEL FRAME ")]
    require([s["frame"] for s in frames] == list(range(2, n+1)), "missing host intervals")
    changes = []
    for line in log.splitlines():
        match = re.match(r"MODEL (PUBLISHED|GPU STAGE|FAILED) frames=(\d+) ", line)
        if match:
            keys = dict(re.findall(r"(\w+)=(\S+)", line))
            duration = "stage_us" if match[1] == "GPU STAGE" else "publication_us"
            changes.append(dict(event=match[1], next_frame=int(match[2])+1,
                                duration_ms=int(keys[duration])/1000.,
                                **{k: keys[k] for k in ("first_x", "accepted", "asset") if k in keys}))
    published = [c for c in changes if c["event"] == "PUBLISHED"]
    prepared = [c for c in changes if c.get("accepted") == "true"]
    require(len(published) >= 2 and len(prepared) >= 2, "incomplete GPU publication")
    require(float(published[0]["first_x"]) == -.5 and float(published[-1]["first_x"]) == 0.,
            "wrong mesh published")
    require(any(c["event"] == "FAILED" for c in changes), "missing broken-source interval")
    require(all(1 <= c["next_frame"] <= n for c in changes), "unobserved publication")
    times = presentation_ms(surface["display_seconds"], n)
    cold = metrics(surface, frames, changes, times)
    warm = None
    if warmup_frames:
        require(1 <= warmup_frames <= 600, "invalid warmup length")
        after = published[0]["next_frame"] + warmup_frames
        require(n - after >= 100, "too few measured intervals after warmup")
        # The initial load is still in the all-frame trace and its verdict.
        # The first invalid write is issued only after the fixed warmup.
        edits = [dict(c) for c in changes if c["next_frame"] > after]
        require(all(c["event"] != "FAILED" or c["next_frame"] > after for c in changes),
                "source changed during the warmup")
        require(any(c["event"] == "FAILED" for c in edits)
                and any(c["event"] == "PUBLISHED" for c in edits)
                and any(c.get("accepted") == "true" for c in edits), "incomplete warm reload")
        raw = surface["display_seconds"]
        ticks = None
        if isinstance(raw, list) and len(raw) == n:
            ticks = presentation_ms(raw[after-1:], n-after+1)
        rows = [dict(s) for s in frames[after-1:]]
        warm = dict(warmup_frames=warmup_frames, edit_after_frame=after, changes=edits,
                    **metrics(surface, rows, edits, ticks))
    return dict(surface=surface, grid_side=grid, triangles=2*grid**2 if grid else None,
                fixture_sha256=hashlib.sha256(original.encode()).hexdigest(),
                changes=changes, frames=frames, warm=warm, **cold)


def metrics(surface, frames, changes, times):
    first = frames[0]["frame"]
    for index, row in enumerate(frames):
        if times is not None:
            row["display_ms"] = times[index]
    for change in changes:
        if change["next_frame"] >= first:
            change["host_sample"] = frames[change["next_frame"] - first]
    host = {k[:-3]: distribution([s[k]/1000. for s in frames])
            for k in ("tick_us", "draw_us", "acquire_us", "interval_us")}
    display = distribution(times) if times else None
    ready = (display is not None and surface["skipped"] == 0
             and surface["device_type"] in ("IntegratedGpu", "DiscreteGpu")
             and display["p99"] <= 8.33 and statistics.mean(times) <= 1000/120
             and host["interval"]["p99"] <= 8.33
             and all(c["duration_ms"] <= 8.33 for c in changes)
             and all("host_sample" in c and c["host_sample"]["display_ms"] <= 8.33
                     and c["host_sample"]["interval_us"] <= 8330 for c in changes))
    return dict(host_ms=host, delivery_ms=display,
                slowest_host_frame=max(frames, key=lambda x: x["interval_us"]),
                reload_budget_passed=ready)
