from cbpf import Axis, Box, Faces, Parameter, Plane

stock = Box(44, 60, 12, name="Stock").move(z=6)
tool = Box(20, 8, 6, name="Tool").move(x=12, y=-15, z=7).draft(
    angle_deg=Parameter("draft_deg", 3),
    faces=(Faces.FRONT, Faces.BACK),
    neutral_plane=Plane.YZ.move(x=2),
    pull=Axis.X,
)
stock = stock - tool
stock = stock.linear_pattern(
    tool, count=Parameter("repeat_count", 3), spacing=15, direction=Axis.Y,
)
model = stock.mirror(Plane.YZ, source=[tool, stock])
