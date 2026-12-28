#!/usr/bin/env python3
"""Compare shared Antimatter and Uniscreen regions at native size (optional Pillow)."""
import argparse

from PIL import Image, ImageChops


# Half-open bounds from the 1024 × 768 Geometry desk at 1× scale.
# The full bar includes OS-specific controls. Report individual controls too.
bar = {
    "whole bar": (0, 0, 1024, 33),
    "application name": (8, 4, 85, 28),
    "split across": (227, 4, 251, 28),
    "split down": (253, 4, 277, 28),
    "collapse": (279, 4, 303, 28),
    "palette command": (940, 4, 964, 28),
    "reactor": (966, 4, 990, 28),
    "settings": (992, 4, 1016, 28),
}
regions = {
    "surface": {
        "corner bottom left": (0, 702, 62, 768),
        "plain field above cards": (120, 64, 904, 190),
    },
    "palette": {
        "input": (253, 126, 771, 171),
        "first row background": (425, 175, 660, 218),
        "first row heading": (269, 181, 340, 199),
        "palette border left": (252, 178, 253, 555),
        "palette right interior": (757, 178, 767, 555),
    },
    "settings": {
        "settings heading": (224, 73, 376, 112),
        "settings first section": (224, 148, 276, 166),
    },
}


def exec_anomalous_uniscreen_compare(reference, guest, preset):
    # Each pixel contributes its largest absolute RGB channel error (0–255).
    red, green, blue = ImageChops.difference(reference, guest).split()
    errors = ImageChops.lighter(ImageChops.lighter(red, green), blue)
    print(f"{'region':24} {'pixels':>7} {'mean peak':>10} {'exact':>8} {'within 3':>9}")
    for name, bounds in {**bar, **regions[preset]}.items():
        counts = errors.crop(bounds).histogram()
        size = sum(counts)
        mean = sum(error * count for error, count in enumerate(counts)) / size
        print(f"{name:24} {size:7} {mean:10.2f} {counts[0]/size:8.1%} {sum(counts[:4])/size:9.1%}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("preset", choices=regions)
    parser.add_argument("reference", help="Antimatter capture at 1× scale")
    parser.add_argument("guest", help="matching QEMU capture in the same theme")
    args = parser.parse_args()
    try:
        with Image.open(args.reference) as reference, Image.open(args.guest) as guest:
            for image in (reference, guest):
                if image.size != (1024, 768):
                    parser.error(f"{image.filename} must be 1024 × 768, got {image.width} × {image.height}")
            exec_anomalous_uniscreen_compare(reference.convert("RGB"), guest.convert("RGB"), args.preset)
    except OSError as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
