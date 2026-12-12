"""Flex bench dog — free (manufacturing) geometry.

Side view, not to scale:

         +-------+   Z = +20 mm, working head
         |       |
       +-+       +-+ stop collar
-------+-----------+------- Z = 0, worktop datum
        /         \\
       /     |     \\  tapered insertion stem
      /      |      \\ four flexible legs
      +------+------+ Z = -20 mm

The slots stop 4 mm below the worktop. The free stem has diametral
interference at its lower end; the Installed representation uses the nominal bore diameter.
It is a geometric fit representation, not a mechanical simulation.
"""

from math import sqrt

from cbpf import *


@component
class FlexBenchDog:
    # Editable dimensions (mm). Interference is diametral, not radial.
    hole_diameter_mm = 20.0
    interference_mm = 0.20
    rim_diameter_mm = 22.0
    slot_width_mm = 1.5
    slot_corner_radius_mm = 0.5
    installed = 0  # 0 = Free, 1 = Installed

    # Fixed design dimensions (mm).
    ABOVE_WORKTOP_MM = 20.0
    RIM_THICKNESS_MM = 1.5
    RIM_SEAT_CHAMFER_MM = 1.0
    INSERTION_LENGTH_MM = 20.0
    SLOT_LENGTH_MM = 16.0
    TOP_CHAMFER_MM = 0.6
    BOTTOM_CHAMFER_MM = 1.0
    LOGO_RADIUS_MM = 4.0
    LOGO_LINE_WIDTH_MM = 0.6
    LOGO_DEPTH_MM = 0.6

    def build(self):
        # Stop collar: 45 degree lower seat.
        rim = Cylinder(d=self.rim_diameter_mm, h=self.RIM_THICKNESS_MM,
                       anchor=Anchor.BOTTOM, name="FlexBenchDog")
        rim = rim.chamfer(self.RIM_SEAT_CHAMFER_MM,
                          edges=Edges.from_faces(Faces.BOTTOM))

        upper = Cylinder(d=self.hole_diameter_mm,
                         h=self.ABOVE_WORKTOP_MM - self.RIM_THICKNESS_MM,
                         anchor=Anchor.BOTTOM).at(z=self.RIM_THICKNESS_MM)
        dog = rim + upper

        # Free: tapered stem with diametral interference.
        # Installed: nominal cylindrical envelope for assembly fit.
        # The same feature history is used in both representations.
        stem_diameter_mm = (self.hole_diameter_mm
                            + self.interference_mm * (1 - self.installed))
        insert = Cone(d=stem_diameter_mm,
                      top_d=self.hole_diameter_mm, h=self.INSERTION_LENGTH_MM,
                      anchor=Anchor.BOTTOM).at(z=-self.INSERTION_LENGTH_MM)
        dog = dog + insert
        dog = dog.chamfer(self.BOTTOM_CHAMFER_MM,
                          edges=Edges.from_faces(Faces.BOTTOM))

        # Cross-slot profile viewed in XY; four material quadrants.
        #
        #                 +Y
        #             .---|---.
        #            / 2  |  1 \
        #      -X   |-----+-----|   +X
        #            \ 3  |  4 /
        #             '---|---'
        #                 -Y
        #
        # One closed cross contour avoids intersecting sketch loops.
        # Cut upward from the free end, leaving a 4 mm solid root.
        slot_span_mm = self.hole_diameter_mm + self.interference_mm + 2.0
        half_span_mm = slot_span_mm / 2
        half_width_mm = self.slot_width_mm / 2
        with Sketch("Flex cross", plane=Plane.XY,
                    offset=-self.INSERTION_LENGTH_MM) as slots:
            Polygon2D((
                (-half_span_mm, -half_width_mm),
                (-half_width_mm, -half_width_mm, self.slot_corner_radius_mm),
                (-half_width_mm, -half_span_mm),
                (half_width_mm, -half_span_mm),
                (half_width_mm, -half_width_mm, self.slot_corner_radius_mm),
                (half_span_mm, -half_width_mm),
                (half_span_mm, half_width_mm),
                (half_width_mm, half_width_mm, self.slot_corner_radius_mm),
                (half_width_mm, half_span_mm),
                (-half_width_mm, half_span_mm),
                (-half_width_mm, half_width_mm, self.slot_corner_radius_mm),
                (-half_span_mm, half_width_mm),
            ))
        dog = dog - slots.extrude(self.SLOT_LENGTH_MM)

        # The four concave corners are rounded in the cut profile itself.
        # The roof remains flat at Z=-4 in this equivalent construction.
        dog = dog.chamfer(self.TOP_CHAMFER_MM,
                          edges=[(num(self.hole_diameter_mm / 2), 0,
                                  self.ABOVE_WORKTOP_MM)])

        # BrainBox isometric cube: one hexagonal outline, three uncut
        # rhombus faces. The 90 degree frame matches the supplied logo
        # (two upper spokes and one downward spoke).
        #
        #              o
        #            /   \
        #           o     o
        #           |\   /|
        #           | \ / |
        #           |  o  |
        #           |  |  |
        #           o  |  o
        #            \ | /
        #              o
        #
        # Work in the regular polygon's native flat-top XY frame.
        radius_mm = self.LOGO_RADIUS_MM
        width_mm = self.LOGO_LINE_WIDTH_MM
        apothem_mm = radius_mm * sqrt(3) / 2
        inset_mm = width_mm / sqrt(3)
        with Sketch("BrainBox logo", plane=Plane.XY,
                    origin=(0, 0, self.ABOVE_WORKTOP_MM),
                    rotation=(0, 0, 90)) as logo:
            RegularPolygon2D(sides=6, across_flats=2 * apothem_mm + width_mm)
            # Right diamond, offset inwards by half the stroke width.
            Polygon2D((
                (inset_mm, 0), (radius_mm / 2, apothem_mm - width_mm),
                (radius_mm - inset_mm, 0), (radius_mm / 2, -apothem_mm + width_mm),
            ))
            # Upper-left and lower-left diamonds are mirrored faces.
            for sign in (1, -1):
                Polygon2D((
                    (-inset_mm / 2, sign * width_mm / 2),
                    (radius_mm / 2 - 3 * inset_mm / 2, sign * (apothem_mm - width_mm / 2)),
                    (-radius_mm / 2 + inset_mm / 2, sign * (apothem_mm - width_mm / 2)),
                    (-radius_mm + 3 * inset_mm / 2, sign * width_mm / 2),
                ))
        dog = dog - logo.extrude(-self.LOGO_DEPTH_MM, profiles=[(0, 0)])

        return dog


model = FlexBenchDog()
