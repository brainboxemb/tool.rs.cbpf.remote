from cbpf import Axis, Direction, Parameter, Plane, Polygon2D, Sketch

with Sketch("Section", plane=Plane.YZ, offset=24) as section:
    Polygon2D(
        [
            ("bottom", (-6, 0)),
            ("right_flank", (6, 0)),
            ("top", (3, 6)),
            ("left_flank", (-3, 6)),
        ]
    )
body = section.extrude(12, dir=Direction.NEGATIVE, name="Slide")
model = body.draft(
    angle_deg=Parameter("draft_deg", 5),
    faces=(body.segments["left_flank"], body.segments["right_flank"]),
    neutral_plane=Plane.YZ.move(x=24),
    pull=-Axis.X,
)
