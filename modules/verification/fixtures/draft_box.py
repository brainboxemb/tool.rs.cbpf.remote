from cbpf import Axis, Box, Faces, Parameter, Plane

# Keep the x=-10 section unchanged while drafting both opposing Y faces.
model = Box(20, 12, 6, name="Slide").draft(
    angle_deg=Parameter("draft_deg", 5),
    faces=(Faces.FRONT, Faces.BACK),
    neutral_plane=Plane.YZ.move(x=-10),
    pull=Axis.X,
)
