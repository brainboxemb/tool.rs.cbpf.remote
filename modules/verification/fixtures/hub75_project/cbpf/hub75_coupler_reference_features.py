"""Optional rear reference marks and blind holes for Edge and Corner."""
from cbpf import *
import hub75_coupler_dimensions as dims


def cut_reference_marks(body, rear_face, base_depth_mm, rays):
    """Fixed retained tick profiles, clipped by the actual stock."""
    # Rear-face view: alternating 5 mm ticks, each same-length row
    # repeated every dims.REF_PITCH_MM=10 mm. The caller chooses each ray.
    #
    #   major  minor  major  minor
    #     |      .      |      .      +  center cross
    #   -20    -15    -10     -5      0 mm
    #
    # Oversized retained rays are clipped by the actual stock.
    with Sketch("Rear reference marks", plane=rear_face) as marks:
        Rectangle2D(dims.REF_CROSS_MM, dims.REF_WIDTH_MM)
        Rectangle2D(dims.REF_WIDTH_MM, dims.REF_CROSS_MM)
        for axis, sign, last_tick_index in rays:
            for index, length_mm in ((1, dims.REF_MINOR_MM), (2, dims.REF_MAJOR_MM)):
                count = (last_tick_index-index)//2+1
                position_mm = sign*index*dims.REF_PITCH_MM/2
                if axis is Axis.X:
                    tick = Rectangle2D(dims.REF_WIDTH_MM, length_mm).move(x=position_mm)
                else:
                    tick = Rectangle2D(length_mm, dims.REF_WIDTH_MM).move(y=position_mm)
                if count > 1:
                    marks.linear_pattern(
                        tick, count=count, spacing=dims.REF_PITCH_MM,
                        direction=axis, reversed=sign < 0,
                    )
    return body - marks.extrude(
        cadmath.min(dims.REF_MARK_DEPTH_MM, base_depth_mm-0.2),
        dir=Direction.NEGATIVE,
    )


def cut_edge_reference_holes(body, size_mm, base_depth_mm, arm_x_mm, arm_z_mm):
    """Place the two horizontal bore rows and the lower two-lane row."""
    lane_mm = cadmath.round(arm_x_mm/2/dims.REF_LANE_GRID_MM)*dims.REF_LANE_GRID_MM
    count = station_count(size_mm)
    for sign in (-1, 1):
        body = cut_hole_pattern(
            body, x_mm=sign*2*dims.REF_PITCH_MM,
            z_mm=-(arm_z_mm-arm_x_mm+lane_mm), base_depth_mm=base_depth_mm,
            count=(count, 1), spacing=(dims.REF_PITCH_MM, dims.REF_PITCH_MM),
            reversed_axes=(sign < 0, False),
        )
    return cut_hole_pattern(
        body, x_mm=-lane_mm, z_mm=-2*dims.REF_PITCH_MM, base_depth_mm=base_depth_mm,
        count=(2, count), spacing=(2*lane_mm, dims.REF_PITCH_MM),
        reversed_axes=(False, True),
    )


def cut_corner_reference_holes(body, size_mm, base_depth_mm, arm_x_mm, arm_z_mm):
    """Place one horizontal and one vertical bore row on the retained arms."""
    min_arm_mm = cadmath.min(arm_x_mm, arm_z_mm)
    lane_mm = cadmath.round(min_arm_mm/2/dims.REF_LANE_GRID_MM)*dims.REF_LANE_GRID_MM
    count = station_count(size_mm)
    body = cut_hole_pattern(
        body, x_mm=2*dims.REF_PITCH_MM, z_mm=-(lane_mm+arm_z_mm-min_arm_mm),
        base_depth_mm=base_depth_mm, count=(count, 1),
        spacing=(dims.REF_PITCH_MM, dims.REF_PITCH_MM), reversed_axes=(False, False),
    )
    return cut_hole_pattern(
        body, x_mm=lane_mm+arm_x_mm-min_arm_mm, z_mm=-2*dims.REF_PITCH_MM,
        base_depth_mm=base_depth_mm, count=(1, count),
        spacing=(dims.REF_PITCH_MM, dims.REF_PITCH_MM), reversed_axes=(False, True),
    )


def reference_hole(base_depth_mm, *, x_mm, z_mm):
    """Revolve one blind bore with its truncated tapered floor about Y."""
    depth_mm = cadmath.min(dims.REF_DEPTH_MM, base_depth_mm-dims.REF_FLOOR_MM)
    tip_mm = cadmath.min(dims.REF_TIP_HEIGHT_MM, depth_mm)
    straight_mm = depth_mm-tip_mm
    radius_mm = dims.REF_D_MM/2
    tip_radius_mm = dims.REF_TIP_D_MM/2

    # XY radial section: +Y points inward from the rear face.
    #          axis
    # floor      |--+   tip radius
    #            |   \\
    #            |    | bore radius
    # rear face  |----+
    plane = Plane.XY.move(x=x_mm, y=-base_depth_mm, z=z_mm)
    with Sketch("Reference hole section", plane=plane) as section:
        Path2D([
            Start(0, 0),
            Right(radius_mm),
            Up(straight_mm),
            LineTo(tip_radius_mm, depth_mm),
            Left(tip_radius_mm),
            Close(),
        ])
    return section.revolve(axis=Axis.Y)


def station_count(size_mm):
    """Limit each ray to the retained maximum of three bore stations."""
    return cadmath.min(3, cadmath.floor(
        (size_mm/2-dims.REF_MARGIN_MM-dims.REF_D_MM/2)/dims.REF_PITCH_MM
    )-1)


def cut_hole_pattern(body, *, x_mm, z_mm, base_depth_mm, count, spacing, reversed_axes):
    """Apply one bore and repeat that exact cut on the XZ rear plane."""
    bore = reference_hole(base_depth_mm, x_mm=x_mm, z_mm=z_mm)
    body = body - bore
    return body.rectangular_pattern(
        bore, count=count, spacing=spacing, plane=Plane.XZ, reversed=reversed_axes,
    )
