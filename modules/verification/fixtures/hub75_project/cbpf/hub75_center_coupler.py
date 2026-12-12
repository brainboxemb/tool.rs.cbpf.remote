"""Reusable HUB75 Center Coupler, with native associative geometry.

Small/Medium/Large share one symbolic geometry. Native configuration tables
are separate future qualification work.
"""

import math
from typing import NamedTuple

from cbpf import *

import hub75_coupler_dimensions as dims
from hub75_coupler_mounting_features import mounting_seat, stepped_locator
from hub75_coupler_reference_features import cut_hole_pattern



@component
class CenterCoupler:
    """Join four panel corners around the centered XZ mounting datum."""

    reference_pattern = True

    # Independent editable inputs; the remaining dimensions are derived.
    size_mm = 80
    wall_mm = 4
    base_depth_mm = 3
    guide_depth_mm = 6
    fit_mm = 0.25
    screw_d_mm = 3.4
    screw_x_mm = 8
    key_height_mm = 4

    def build(self):
        """Build the base, panel interface, and rear reference details."""
        base = self._build_base()
        body = base + self._build_guides(base)
        body = self._add_mounting_features(body)
        body = body + self._build_seam_guide()
        if self.reference_pattern:
            body = self._cut_reference_marks(body, base)
            body = self._cut_reference_holes(body)
        return body

    def _build_base(self):
        """Extrude one rounded quadrant mirrored about both sketch axes."""
        # XZ plane: +X right, +Z up; extrusion points toward -Y.
        # One quadrant, mirrored to form the complete cross:
        #       +Z
        #        ^
        #        +----)  outer radius
        #        |    |
        #        |    (-----)  inner/outer radii
        #        O----------+--> +X
        (
            half_size_mm, arm_half_width_x_mm, arm_half_width_z_mm,
            outer_radius_mm, inner_radius_mm,
        ) = self._rounded_base_dimensions()
        with Sketch("Rounded cross base", plane=Plane.XZ) as sketch:
            quadrant = Path2D([
                Start(0, 0),
                LineTo(0, half_size_mm),
                LineTo(arm_half_width_x_mm, half_size_mm),
                LineTo(arm_half_width_x_mm, arm_half_width_z_mm, radius=outer_radius_mm),
                LineTo(half_size_mm, arm_half_width_z_mm, radius=inner_radius_mm),
                LineTo(half_size_mm, 0, radius=outer_radius_mm),
                Close(),
            ])
            left = sketch.mirror(quadrant, Axis.Y)
            sketch.mirror(quadrant, Axis.X)
            sketch.mirror(left, Axis.X)

        base = sketch.extrude(self.base_depth_mm, name="Center")
        return base

    def _build_guides(self, base):
        """Create a rounded guide wall around the panel rib and bay."""
        # Local sketch frame on the back of the base: negative u/v quadrant.
        # The path follows the outside from the horizontal tip to the
        # vertical tip, then returns along the rib and rounded bay clearance.
        #
        #       negative v
        #            |
        #            |    vertical tip
        #            |   /---.
        #            |   |   |
        #            |   |   '----.
        #            |   '---.     '----. horizontal tip
        #            |       '----------'
        #            +-------------------------- negative u
        #
        # Each arm tip uses two internally tangent arcs.
        half_size_mm, _, _, outer_radius_mm, inner_radius_mm = (
            self._rounded_base_dimensions()
        )
        with Sketch("Guides", plane=base.back) as sketch:
            tip_radius_mm = cadmath.min(
                dims.GUIDE_RADIUS_MM, self.wall_mm / 2 - dims.GUIDE_MARGIN_MM
            )
            inside_x = dims.RIB_X_MM + self.fit_mm
            inside_z = dims.RIB_Z_MM + self.fit_mm
            outside_x = inside_x + self.wall_mm
            outside_z = inside_z + self.wall_mm
            horizontal = _tangent_tip(
                half_size_mm, outside_z, self.wall_mm, outer_radius_mm, tip_radius_mm
            )
            vertical = _tangent_tip(
                half_size_mm, outside_x, self.wall_mm, outer_radius_mm, tip_radius_mm
            )
            bay_x = dims.RIB_X_MM + dims.BAY_RADIUS_MM
            bay_z = dims.RIB_Z_MM + dims.BAY_RADIUS_MM
            bay_clearance = dims.BAY_RADIUS_MM - self.fit_mm
            inner_inset = inner_radius_mm * (1 - DIAGONAL)

            guide = Path2D([
                Start(*horizontal.inner_start),
                ArcTo(through=horizontal.tip_through, end=horizontal.contact),
                ArcTo(through=horizontal.outer_through, end=horizontal.outer_end),
                LineTo(-outside_x - inner_radius_mm, -outside_z),
                ArcTo(
                    through=(-outside_x - inner_inset, -outside_z - inner_inset),
                    end=(-outside_x, -outside_z - inner_radius_mm),
                ),
                LineTo(*_swap(vertical.outer_end)),
                ArcTo(through=_swap(vertical.outer_through), end=_swap(vertical.contact)),
                ArcTo(through=_swap(vertical.tip_through), end=_swap(vertical.inner_start)),
                LineTo(-inside_x, -bay_z),
                ArcTo(
                    through=(-bay_x + bay_clearance * DIAGONAL,
                             -bay_z + bay_clearance * DIAGONAL),
                    end=(-bay_x, -inside_z),
                ),
                Close(),
            ])
            reflected = sketch.mirror(guide, Axis.Y)
            sketch.mirror(guide, Axis.X)
            sketch.mirror(reflected, Axis.X)

        return sketch.extrude(self.guide_depth_mm)

    def _rounded_base_dimensions(self):
        """Return half-size, arm half-widths and the two limited radii."""
        half_size_mm = self.size_mm / 2
        arm_half_width_x_mm = dims.RIB_X_MM + self.fit_mm + self.wall_mm
        arm_half_width_z_mm = dims.RIB_Z_MM + self.fit_mm + self.wall_mm
        outer_radius_mm = cadmath.min(
            dims.OUTER_RADIUS_MM,
            cadmath.min(arm_half_width_x_mm, arm_half_width_z_mm) - 0.01,
        )
        # A convex and a concave round share each straight arm segment.
        # Reserve space for BOTH radii, not just the concave one.
        shortest_arm_span_mm = half_size_mm - cadmath.max(
            arm_half_width_x_mm, arm_half_width_z_mm,
        )
        inner_radius_mm = cadmath.min(
            dims.INNER_RADIUS_MM,
            shortest_arm_span_mm - outer_radius_mm - dims.MIN_STRAIGHT_MM,
        )
        return (
            half_size_mm, arm_half_width_x_mm, arm_half_width_z_mm,
            outer_radius_mm, inner_radius_mm,
        )

    def _add_mounting_features(self, body):
        """Cut clearances, reuse mounting seats and place stepped locators."""
        # XZ view: two diagonal clearances/locators and two screw seats.
        #       locator o
        #    screw o --- O --- o screw
        #                       o locator
        # One cylindrical clearance, placed at both diagonal positions.
        clearance = Cylinder(
            r=dims.BUSHING_RADIUS_MM + dims.BUSHING_GAP_MM,
            h=self.guide_depth_mm, axis=Axis.Y, anchor=Anchor.FRONT,
        )
        body = body - clearance.at(x=-self.screw_x_mm, z=dims.BUSHING_Z_MM)
        body = body - clearance.at(x=self.screw_x_mm, z=-dims.BUSHING_Z_MM)

        # Cut both stepped screw seats at their panel stations.
        for sign in (-1, 1):
            body = body - mounting_seat(
                self.base_depth_mm, self.screw_d_mm,
                x_mm=sign * self.screw_x_mm, z_mm=0,
            )

        # The Center pad begins at the panel datum without extra overlap.
        for sign in (-1, 1):
            body = body + stepped_locator(
                0, x_mm=sign * self.screw_x_mm, z_mm=-sign * dims.BUSHING_Z_MM,
            )

        return body

    def _build_seam_guide(self):
        """Join two rounded cross-sections as an exact tapered loft."""
        # Side view (+Y upwards): narrow tip, wide foot at panel datum.
        #        +---+
        #       /     \
        #   ---+-------+--- Y=0
        # Exact two-section rounded seam guide.
        foot_width_mm = dims.SEAM_WIDTH_MM - 2 * self.fit_mm
        taper_ratio = cadmath.min(self.key_height_mm, dims.TAPER_LENGTH_MM) / dims.TAPER_LENGTH_MM
        tip_width_mm = foot_width_mm - 2 * dims.TAPER_INSET_MM * taper_ratio
        with Sketch("Seam foot", plane=Plane.XZ, offset=dims.SEAM_OVERLAP_MM) as foot:
            RoundedRectangle2D(
                foot_width_mm,
                self.size_mm,
                radius=cadmath.min(dims.KEY_END_RADIUS_MM, foot_width_mm / 2 - 0.01),
            )
        with Sketch("Seam tip", plane=Plane.XZ, offset=-self.key_height_mm - dims.SEAM_OVERLAP_MM) as tip:
            RoundedRectangle2D(
                tip_width_mm,
                self.size_mm,
                radius=cadmath.min(dims.KEY_END_RADIUS_MM, tip_width_mm / 2 - 0.01),
            )
        return Loft([foot, tip])

    def _cut_reference_marks(self, body, base):
        """Engrave the center cross and alternating native tick patterns."""
        half_pitch_mm = dims.REF_PITCH_MM / 2
        last_tick_index = cadmath.floor(
            (self.size_mm / 2 - dims.REF_MARGIN_MM - dims.REF_WIDTH_MM / 2) / half_pitch_mm
        )
        with Sketch("Rear reference marks", plane=base.front) as marks:
            # Center cross: two centered strokes with equal span and width.
            Rectangle2D(dims.REF_CROSS_MM, dims.REF_WIDTH_MM)
            Rectangle2D(dims.REF_WIDTH_MM, dims.REF_CROSS_MM)

            # The X axis starts at 15 mm, leaving both screw seats clear.
            for sign in (-1, 1):
                for first_tick_index, tick_length_mm in ((3, dims.REF_MINOR_MM), (4, dims.REF_MAJOR_MM)):
                    tick = Rectangle2D(dims.REF_WIDTH_MM, tick_length_mm).move(
                        x=sign * first_tick_index * half_pitch_mm
                    )
                    marks.linear_pattern(
                        tick,
                        count=cadmath.floor((last_tick_index - first_tick_index) / 2) + 1,
                        spacing=dims.REF_PITCH_MM,
                        direction=Axis.X,
                        reversed=sign < 0,
                    )
                # The Z axis starts at 5 mm.
                for first_tick_index, tick_length_mm in ((1, dims.REF_MINOR_MM), (2, dims.REF_MAJOR_MM)):
                    tick = Rectangle2D(tick_length_mm, dims.REF_WIDTH_MM).move(
                        y=sign * first_tick_index * half_pitch_mm
                    )
                    marks.linear_pattern(
                        tick,
                        count=cadmath.floor((last_tick_index - first_tick_index) / 2) + 1,
                        spacing=dims.REF_PITCH_MM,
                        direction=Axis.Y,
                        reversed=sign < 0,
                    )

        return body - marks.extrude(dims.REF_MARK_DEPTH_MM, dir=Direction.NEGATIVE)

    def _cut_reference_holes(self, body):
        """Create four feature patterns of revolved blind, tapered measuring holes."""
        # Radial XY section: Y=-base_depth at the rear, +Y into the part.
        #      axis   radius
        #       |-----+  opening
        #       |     |
        #       |    /   tapered floor
        #       +---+
        half_size_mm = self.size_mm / 2
        arm_half_width_x_mm = dims.RIB_X_MM + self.fit_mm + self.wall_mm
        arm_half_width_z_mm = dims.RIB_Z_MM + self.fit_mm + self.wall_mm
        station_count = cadmath.floor(
            (half_size_mm - dims.REF_MARGIN_MM - dims.REF_D_MM / 2) / dims.REF_PITCH_MM
        ) - 1
        x_arm_lane_mm = (
            cadmath.round(arm_half_width_z_mm / 2 / dims.REF_LANE_GRID_MM) * dims.REF_LANE_GRID_MM
        )
        z_arm_lane_mm = (
            cadmath.round(arm_half_width_x_mm / 2 / dims.REF_LANE_GRID_MM) * dims.REF_LANE_GRID_MM
        )

        for sign in (-1, 1):
            for axis, lane_mm in ((Axis.X, x_arm_lane_mm), (Axis.Z, z_arm_lane_mm)):
                if axis is Axis.X:
                    x_mm = sign * 2 * dims.REF_PITCH_MM
                    z_mm = -lane_mm
                    count = (station_count, 2)
                    spacing = (dims.REF_PITCH_MM, 2 * lane_mm)
                    reversed_axes = (sign < 0, False)
                else:
                    x_mm = -lane_mm
                    z_mm = sign * 2 * dims.REF_PITCH_MM
                    count = (2, station_count)
                    spacing = (2 * lane_mm, dims.REF_PITCH_MM)
                    reversed_axes = (False, sign < 0)

                body = cut_hole_pattern(
                    body, x_mm=x_mm, z_mm=z_mm, base_depth_mm=self.base_depth_mm,
                    count=count, spacing=spacing, reversed_axes=reversed_axes,
                )

        return body


# Exact symbolic geometry helpers. Keep the model construction above readable;
# the mathematical derivations and circle-point calculations live here.
DIAGONAL = math.sqrt(0.5)


class _TipPoints(NamedTuple):
    """Five exact points in sketch-local coordinates for a rounded guide tip.

    The contour runs from inner_start through tip_through to contact,
    where the small tip circle meets the outer circle tangentially. It
    continues through outer_through to outer_end. Coordinates can be
    symbolic Forge expressions; this record only groups them and does
    not evaluate or modify them.
    """

    inner_start: tuple
    tip_through: tuple
    contact: tuple
    outer_through: tuple
    outer_end: tuple



def _tangent_tip(
    half_size,
    outside_width,
    wall,
    outer_radius,
    tip_radius,
) -> _TipPoints:
    """Calculate five points for two internally tangent circular arcs.

    Use a positive local frame for the calculation: s along the arm,
    t across its wall. The outside circle has center O; the rounded guide
    tip has center G. They touch at T, on the line O-G:

                     T
                    /|
                   G |
                  /  |  transverse center separation
                 O---+
                    longitudinal separation

    |OG| = R - r because the smaller circle lies inside the outer circle.
    The transverse separation is R - wall + r. Dividing by R - r gives
    cos(theta); Pythagoras supplies sin(theta). This single angle locates
    both centers and T. Half-angle identities give one exact point on each
    arc, because Forge ArcTo accepts start/through/end rather than centers.

    Return negative sketch coordinates for the horizontal arm. Exchanging
    the two coordinates and traversing in reverse constructs the other tip.
    No approximation or conversion to a numeric value is performed.
    """
    inside_width = outside_width - wall
    outer_center_s = half_size - outer_radius
    outer_center_t = outside_width - outer_radius
    center_distance = outer_radius - tip_radius
    cos_theta = (outer_radius - wall + tip_radius) / center_distance
    sin_theta = cadmath.sqrt(1 - cos_theta * cos_theta)
    tip_center_s = outer_center_s + center_distance * sin_theta

    contact_s = outer_center_s + outer_radius * sin_theta
    contact_t = outer_center_t + outer_radius * cos_theta

    sin_half = cadmath.sqrt((1 - cos_theta) / 2)
    cos_half = cadmath.sqrt((1 + cos_theta) / 2)
    return _TipPoints(
        inner_start=(-tip_center_s, -inside_width),
        tip_through=(
            -tip_center_s - tip_radius * cos_half,
            -(inside_width + tip_radius) + tip_radius * sin_half,
        ),
        contact=(-contact_s, -contact_t),
        outer_through=(
            -outer_center_s - outer_radius * sin_half,
            -outer_center_t - outer_radius * cos_half,
        ),
        outer_end=(-outer_center_s, -outside_width),
    )


def _swap(point: tuple) -> tuple:
    """Exchange arm-local coordinates for the perpendicular arm."""
    return point[1], point[0]

