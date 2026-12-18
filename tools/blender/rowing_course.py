# SPDX-License-Identifier: GPL-3.0-or-later
"""The rowing course: the one definition of the line, the lanes and the water.

The venue (`rowing_venue_steps/`), the land (`rowing_environment_steps/`) and
the buoys take their places from it, and `export_dressing.py` writes it to
`rowing-course-line.json`. Thus the geometry and the route cannot drift.

The course is straight and has the true scale: 1 m of course is 1 m of the
scene. FM is the FISA Manual V1.1 (2010) and R4 is Appendix R4 (2025) of the
World Rowing rules (`rowing-venue.md` has the links).

A place on the venue is (distance, offset): the metres after the start line,
and the metres to the right of the centreline in the direction of travel. In
Blender axes (z up) the direction of travel is +x and the right is -y.
"""

# The length of the course, in metres (R4).
COURSE = 2000.0
# The six lanes of the standard course (R4: six or more, each 12.5 m to 15 m).
LANE_COUNT = 6
LANE_WIDTH = 12.5
# The lanes of the two boats. Lane 1 is at the left of the starter (R4), next
# to the near bank. The bank and its line of buoys give the boats their scale.
BOATS = {"live": 2, "ghost": 1}
# The distance boards, in metres from the start (R4: each 250 m, and no board
# at the start or at the finish).
BOARDS = tuple(250.0 * k for k in range(1, 8))
# The x of the finish line. The replay still rows its loop of 30 m about the
# origin. The origin is in the clear water beyond the finish, thus the loop
# meets no buoy and no pontoon.
FINISH_X = -75.0
# The water at the two sides of the lanes. R4 gives the width of the standard
# course as a sum: 15 m for the crews that go to the start, six lanes of
# 12.5 m, and 5 m of free water at the opposite bank. The sum is 95 m.
FREE_WATER, TRAFFIC = 5.0, 15.0
# The water behind the start and after the finish (FM: 22 m and 200 m).
BEHIND, BEYOND = 130.0, 200.0
# The second channel, where the crews warm up and cool down (FM: 64 m wide,
# parallel to the course, behind an island). ISLAND is the width of the
# island. CUTS are the two openings to the course, by course distance: one
# behind the start and one after the finish (FM: 25 m to 50 m wide).
SECOND_CHANNEL, ISLAND, CUT_WIDTH = 64.0, 72.0, 28.0
CUTS = (-80.0, COURSE + 145.0)
# The course distance of the front of the fingers of the start bridge: the
# stern of a single of 8.1 m is under the front (`rowing_venue_steps/05_start.py`).
START_TIP = -7.75
# The line of buoys of the traffic water, in metres from lane 6
# (`rowing_venue_steps/09_furniture.py`).
TRAFFIC_BUOYS = 2.5
# The return lane of a boat that rows on after the finish: the middle of the
# traffic water, between its line of buoys and the bank. It is also the
# middle between the finish flag (5.5 m outside the lanes) and the open
# water of `export_dressing.py`.
RETURN = LANE_COUNT * LANE_WIDTH / 2 + (TRAFFIC_BUOYS + TRAFFIC) / 2
# The two turns of that boat. A turn is a half circle between a race lane
# and the return lane, thus its radius is half of their separation.
# TURN_AFTER is the course distance of the centre of the turn after the
# finish. No rule gives it. The turning buoys are 25 m after the line and
# 20 m from the centreline; a scull is 2.81 m from the hull to the tip of
# its blade and a turning buoy has a radius of 0.55 m. Lane 2 clears the
# left buoy with a centre before 2,012.9 m, and lane 1 clears it with a
# centre after 2,002.7 m. TURN_BEFORE is the course distance that the turn
# to the race lane reaches: the start line, because the fingers of the
# start bridge are behind it.
TURN_AFTER, TURN_BEFORE = COURSE + 8.0, 0.0
# The buoys of the lanes (R4, FM): the spacing in the start zone and after
# it, and the length of the start zone and of the finish zone.
START_SPACING, SPACING = 5.0, 10.0
START_ZONE, FINISH_ZONE = 100.0, 250.0
WHITE, RED = "#eeede6", "#d8432b"
# One point of the line at each 250 m. The line is straight.
STEP = 250.0


def lane(number):
    """The offset of the middle of a lane."""
    return (number - (LANE_COUNT + 1) / 2) * LANE_WIDTH


def lane_lines():
    """The offsets of the lines of buoys between and beside the lanes."""
    return [(k - LANE_COUNT / 2) * LANE_WIDTH for k in range(LANE_COUNT + 1)]


# The offset of the outer line of buoys.
HALF_LANES = LANE_COUNT * LANE_WIDTH / 2
# The distance from the centreline of the lanes to each bank.
EDGE = {"left": HALF_LANES + FREE_WATER, "right": HALF_LANES + TRAFFIC}
WATER_WIDTH = EDGE["left"] + EDGE["right"]


def point(distance, offset=0.0):
    """The position at a course distance and an offset (Blender axes)."""
    return FINISH_X - COURSE + distance, -offset, 0.0


def where(x, y):
    """The course distance and the offset of a Blender point."""
    return x - FINISH_X + COURSE, -y


def polyline():
    """The centreline from the start to the finish: (course distance, point)."""
    return [(STEP * i, point(STEP * i)) for i in range(round(COURSE / STEP) + 1)]


def buoy_distances():
    """The distances of the buoys of one line. The start line and the finish
    line have no buoy (FM)."""
    zone = [START_SPACING * k for k in range(1, round(START_ZONE / START_SPACING) + 1)]
    rest = [START_ZONE + SPACING * k for k in range(1, round((COURSE - START_ZONE) / SPACING))]
    return zone + rest


def buoy_colour(distance):
    """The start zone, the last 250 m and each 250 m mark have the second
    colour (R4)."""
    marked = distance <= START_ZONE or distance >= COURSE - FINISH_ZONE or distance in BOARDS
    return RED if marked else WHITE


def buoys():
    """The rows of `instances/course.xml`, in Qt axes."""
    return [{"position": [point(d)[0], 0, offset], "color": buoy_colour(d)}
            for offset in lane_lines() for d in buoy_distances()]
