"""Plain Edge Coupler in the Center mounting coordinate system.

One symbolic geometry for the Small, Medium and Large plain controls.
The native configuration table, panel-pin suppression and optional rear
markings are deliberately outside this first geometry qualification.
"""
import math

from cbpf import *
import hub75_coupler_dimensions as dims
from hub75_coupler_mounting_features import mounting_seat, stepped_locator

from hub75_coupler_reference_features import (
    cut_reference_marks, cut_edge_reference_holes,
)

DIAGONAL = math.sqrt(0.5)


class EdgeGeometry:
    """T-shaped panel edge with two mounting seats and exact native lofts."""

    size_mm = 80
    wall_mm = 4
    base_depth_mm = 3
    guide_depth_mm = 6
    fit_mm = 0.25
    screw_d_mm = 3.4
    screw_x_mm = 8
    key_height_mm = 4
    reference_pattern = False

    def build(self):
        """Form the T stock, fit the panel and finish the selected interface."""
        # XZ view of the theoretical stock after trimming the outward arm:
        #
        #    -half                   +half
        #       +----------------------+
        #       |                      |  top / bottom of horizontal arm
        #       +-------+      +-------+
        #               |      |
        #               |      |
        #               +------+  Z=-half
        #              -arm_x  arm_x
        #
        # The real contour rounds the outer and inner corners. The rib
        # clearance is cut from the mating side, then the guide ends are
        # rounded without removing the retained rear base.
        half = self.size_mm / 2
        inside_x = dims.RIB_X_MM + self.fit_mm
        inside_top = self.fit_mm - dims.EDGE_END_REAR_MM
        inside_bottom = -dims.EDGE_END_INNER_MM - self.fit_mm
        arm_x = inside_x + self.wall_mm
        top = inside_top + self.wall_mm
        bottom = inside_bottom - self.wall_mm
        # The stock half-width is always greater than the half-height:
        # dims.RIB_X_MM > (dims.EDGE_END_INNER_MM - dims.EDGE_END_REAR_MM) / 2.
        # Cancel the common fit and wall terms without freezing either.
        outer = cadmath.min(
            dims.OUTER_RADIUS_MM,
            (dims.EDGE_END_INNER_MM - dims.EDGE_END_REAR_MM) / 2
            + self.fit_mm + self.wall_mm - 0.01,
        )
        # A straight segment lies between every convex and concave round.
        shortest_arm_span_mm = cadmath.min(
            half - arm_x,
            half - cadmath.max(cadmath.abs(top), cadmath.abs(bottom)),
        )
        inner = cadmath.min(
            dims.INNER_RADIUS_MM,
            shortest_arm_span_mm - outer - dims.MIN_STRAIGHT_MM,
        )
        stock_body = self._build_rounded_blank(half, arm_x, top, bottom, outer, inner)
        # Trim the outward arm above top+1, retaining the source edge land.
        clip = Box(self.size_mm+2, self.base_depth_mm+self.guide_depth_mm+2,
                   half-top, anchor=Anchor.BOTTOM).at(
                       y=(self.guide_depth_mm-self.base_depth_mm)/2, z=top+1)
        body = stock_body - clip
        support_z = -dims.EDGE_SCREW_IN_MM - dims.BUSHING_Z_MM
        body = self._add_screw_supports(body, support_z)
        body = body - self._rib_clearance(inside_x, inside_top, inside_bottom)
        body = self._mounting_features(body, support_z)
        body = self._rounded_ends(body, stock_body, half, outer, inside_x, inside_top, inside_bottom)
        body = body + self._seam_guide()
        # Optional rear measurement marks use the original stock face.
        if self.reference_pattern:
            body = cut_reference_marks(body, stock_body.front, self.base_depth_mm, (
                (Axis.X, -1, 10), (Axis.X, 1, 10),
                (Axis.Y, -1, 10), (Axis.Y, 1, 2),
            ))
            body = cut_edge_reference_holes(
                body, self.size_mm, self.base_depth_mm, arm_x, -bottom,
            )
        body = self._tube_interface(body)
        return body

    def _build_rounded_blank(self, half, arm_x, top, bottom, outer, inner):
        """Extrude the complete rounded outline through the base and guide depth."""
        with Sketch("Rounded stock", plane=Plane.XZ, offset=self.base_depth_mm) as stock:
            Path2D([
                Start(-arm_x, half, radius=outer),
                LineTo(arm_x, half),
                LineTo(arm_x, top, radius=outer),
                LineTo(half, top, radius=inner),
                LineTo(half, bottom, radius=outer),
                LineTo(arm_x, bottom, radius=outer),
                LineTo(arm_x, -half, radius=inner),
                LineTo(-arm_x, -half, radius=outer),
                LineTo(-arm_x, bottom, radius=outer),
                LineTo(-half, bottom, radius=inner),
                LineTo(-half, top, radius=outer),
                LineTo(-arm_x, top, radius=outer),
                Close(radius=inner),
            ])
        return stock.extrude(
            self.base_depth_mm + self.guide_depth_mm,
            dir=Direction.NEGATIVE, name="Edge",
        )

    def _add_screw_supports(self, body, support_z):
        """Join two equal bushing support cylinders before cutting recesses."""
        support = Cylinder(
            r=dims.BUSHING_RADIUS_MM+dims.BUSHING_GAP_MM+self.wall_mm,
            h=self.base_depth_mm+self.guide_depth_mm,
            axis=Axis.Y, anchor=Anchor.FRONT,
        )
        for sign in (-1, 1):
            body = body + support.at(x=sign*self.screw_x_mm, y=-self.base_depth_mm, z=support_z)
        return body

    def _tube_interface(self, body):
        """Leave the standard Edge coupler without tube hardware."""
        return body

    def _rib_clearance(self, inside_x, inside_top, inside_bottom):
        """Loft the rib recess with clearance and tapered insertion tip."""
        depth = self.guide_depth_mm + dims.GUIDE_MARGIN_MM
        radius = dims.BAY_RADIUS_MM - self.fit_mm
        taper = 0.1 * cadmath.min(depth, dims.TAPER_LENGTH_MM)
        with Sketch("Rib clearance foot", plane=Plane.XZ) as foot:
            Path2D(_rib_path(inside_x, inside_top, inside_bottom, radius))
        with Sketch("Rib clearance tip", plane=Plane.XZ, offset=-depth) as tip:
            Path2D(_rib_path(inside_x, inside_top+taper, inside_bottom, radius))
        return Loft([foot, tip])

    def _mounting_features(self, body, support_z):
        """Cut the two coaxial mounting seats and join the stepped locators."""
        clearance = Cylinder(r=dims.BUSHING_RADIUS_MM+dims.BUSHING_GAP_MM,
                             h=self.guide_depth_mm+dims.GUIDE_MARGIN_MM,
                             axis=Axis.Y, anchor=Anchor.FRONT)
        for sign in (-1, 1):
            body = body - clearance.at(x=sign*self.screw_x_mm, z=support_z)
        for sign in (-1, 1):
            body = body - mounting_seat(
                self.base_depth_mm, self.screw_d_mm,
                x_mm=sign * self.screw_x_mm, z_mm=-dims.EDGE_SCREW_IN_MM,
            )
            body = body + stepped_locator(
                dims.GUIDE_MARGIN_MM, x_mm=sign * self.screw_x_mm, z_mm=support_z,
            )
        return body

    def _rounded_ends(self, body, stock_body, half, outer, inside_x, inside_top, inside_bottom):
        """Cut six exact tangent wedges in one applied extrusion."""
        wall = self.wall_mm
        radius = cadmath.min(dims.GUIDE_RADIUS_MM, wall / 2 - dims.GUIDE_MARGIN_MM)
        # Work in arm-local coordinates: s along the arm, t across the wall.
        # The smaller tip circle is internally tangent to the outside round.
        # Compute the three wedge vertices and one point on each arc.
        u = half - outer
        center_distance = outer - radius
        cos_theta = (outer - wall + radius) / center_distance
        sin_theta = cadmath.sqrt(1 - cos_theta * cos_theta)
        cos_start = (outer - wall) / outer
        sin_start = cadmath.sqrt(1 - cos_start * cos_start)
        run = center_distance * sin_theta
        a = (u + run, 0)
        b = (u + outer * sin_start, 0)
        c = (u + outer * sin_theta, wall - outer + outer * cos_theta)
        # Normalize the sum of the two unit radial directions. Their
        # midpoint gives an exact through-point on the outside circle.
        dx = sin_start + sin_theta
        dy = cos_start + cos_theta
        norm = cadmath.sqrt(2 + 2 * (sin_start * sin_theta + cos_start * cos_theta))
        outer_mid = (u + outer * (dx / norm),
                     wall - outer + outer * (dy / norm))
        tip_mid = (u + run + radius * cadmath.sqrt((1 + cos_theta) / 2),
                   radius - radius * cadmath.sqrt((1 - cos_theta) / 2))

        # The stock back datum is at +guide_depth in Y; local vertical is -Z.
        # Map the same local wedge onto the three right-hand guide ends,
        # reflect each across the sketch Y axis, then cut inward to Y=0.
        # Do not cut through the retained rear base.
        with Sketch("Rounded guide ends", plane=stock_body.back) as ends:
            for frame in (
                lambda s, t: (s, -(inside_bottom-t)),  # lower horizontal guide
                lambda s, t: (inside_x+t, s),          # vertical guide
                lambda s, t: (s, -(inside_top+t)),     # upper horizontal guide
            ):
                right = Path2D([
                    Start(*frame(*a)),
                    LineTo(*frame(*b)),
                    ArcTo(through=frame(*outer_mid), end=frame(*c)),
                    ArcTo(through=frame(*tip_mid), end=frame(*a)),
                    Close(),
                ])
                ends.mirror(right, Axis.Y)
        return body - ends.extrude(self.guide_depth_mm, dir=Direction.NEGATIVE)

    def _seam_guide(self):
        """Loft the tapered lower-arm seam key from foot to tip."""
        half = self.size_mm/2
        width = dims.SEAM_WIDTH_MM-2*self.fit_mm
        taper = 2*dims.TAPER_INSET_MM*cadmath.min(self.key_height_mm, dims.TAPER_LENGTH_MM)/dims.TAPER_LENGTH_MM
        tip_width = width-taper
        with Sketch("Seam foot", plane=Plane.XZ, offset=dims.SEAM_OVERLAP_MM) as foot:
            RoundedRectangle2D(width, half, radius=cadmath.min(dims.KEY_END_RADIUS_MM, width/2-0.01)).move(y=-half/2)
        with Sketch("Seam tip", plane=Plane.XZ, offset=-self.key_height_mm-dims.SEAM_OVERLAP_MM) as tip:
            RoundedRectangle2D(tip_width, half, radius=cadmath.min(dims.KEY_END_RADIUS_MM, tip_width/2-0.01)).move(y=-half/2)
        return Loft([foot, tip])



def _rib_path(inside_x, top, bottom, r):
    d, q = DIAGONAL, 1-DIAGONAL
    extent = dims.CLEARANCE_SPAN_MM
    return [
        Start(-extent, top), LineTo(extent, top),
        LineTo(extent, bottom), LineTo(inside_x+r, bottom),
        ArcBy(through=(-d*r, -q*r), end=(-r, -r)),
        LineTo(inside_x, -extent), LineTo(-inside_x, -extent),
        LineTo(-inside_x, bottom-r),
        ArcBy(through=(-q*r, d*r), end=(-r, r)),
        LineTo(-extent, bottom), Close(),
    ]


EdgeCoupler = component(name="EdgeCoupler")(EdgeGeometry)
