"""Author a Hivemind input trace and coordinate experiment for Lambda."""
from pathlib import Path
from hive import current, fn, module, unit

from scenarios import events


def column(name, values):
    @fn(public=True, name=name)
    def lookup(index):
        value = current()(-1)
        for i, item in enumerate(values):
            value = current().select(index == i, item, value)
        return value
    return lookup

@fn(public=True)
def paint_inverse(pixel, extent):
    # Last logical edge that paints at this pixel or earlier. Keep raw
    # positions available until this step. Rounding twice loses information.
    return ((pixel + 1) * 1000 - 1) // extent

@fn(public=True)
def changed(a, b, weight):
    return current().select(a == b, 0, weight)

@fn(public=True)
def compare_rect(ax, ay, aw, ah, bx, by, bw, bh):
    return changed(ax, bx, 1) + changed(ay, by, 2) + changed(aw, bw, 4) + changed(ah, bh, 8)

@fn(public=True)
def event_count():
    return current()(len(events))

def author(captured, adjusted, target):
    rows = [(*event, *sample, *trial) for event, sample, trial in zip(events, captured, adjusted, strict=True)]
    fields = ['scenario', 'width_px', 'height_px', 'action_at', 'raw_x', 'raw_y', 'linux_x', 'linux_y', 'trial_x', 'trial_y']
    getters = [column(name, values) for name, values in zip(fields, zip(*rows), strict=True)]
    Path(target).write_bytes(unit(module('gesture'), event_count, paint_inverse, changed, compare_rect, *getters))
