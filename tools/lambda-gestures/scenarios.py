"""Shared input stream for live and saved runs."""

press, motion, release, cancel = 7, 8, 9, 10
clock = (press, 34, 22)
geometry = (press, 273, 21)
cases = [
    ("dock left", 1365, 769, [(press, 196, 30)]),
    ("dock boundary", 1365, 769, [(press, 197, 30)]),
    ("dock right", 1365, 769, [(press, 198, 30)]),
    ("first column", 1280, 800, [clock, (press, 83, 200)]),
    ("upper left", 1365, 769, [clock, (press, 88, 138)]),
    ("right edge", 1365, 769, [clock, (press, 655, 250)]),
    ("resize grip", 1365, 769, [clock, (press, 606, 592)]),
    ("close grip", 1365, 769, [clock, (press, 606, 139)]),
    ("overlap drag", 1365, 769, [clock, geometry, (press, 136, 153),
                               (motion, 791, 184), (release, 819, 176)]),
    ("resize cancel", 1000, 1000, [(press, 200, 40), (press, 902, 460),
                                  (motion, 550, 250), (cancel, 0, 0), (release, 550, 250)]),
    ("resize drop", 1000, 1000, [(press, 200, 40), (press, 902, 460),
                                (motion, 865, 440), (release, 812, 410)]),
]
events = [(i, width, height, command, x, y)
          for i, (_, width, height, sequence) in enumerate(cases)
          for command, x, y in sequence]
