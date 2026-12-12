"""Fixed panel-interface dimensions shared by Center, Edge and Corner.

These are retained design dimensions, not additional user parameters.
The coupler's size, wall, fit and depths remain on each physical component.
"""
# Local panel plane XZ; Y is the front/back mounting direction.
# Panel rib and bay dimensions are measured from the mating datum:
#
#             +Z
#              ^
#              |       rib
#              |   +--------+
#              |   |        )
#              +---+--------+----> +X
#                 RIB_X_MM   rounded bay (BAY_RADIUS_MM)
#
# The center rib has its own Z dimension. Edge/Corner share the
# panel's outward end and screw inset datums below.
# Fixed panel-interface dimensions from the retained SolidCraft design.
RIB_X_MM = 12.6265625
RIB_Z_MM = 9.9909375
BAY_RADIUS_MM = 4.990625

# Rounded base and tangent guide wall.
OUTER_RADIUS_MM = 6
INNER_RADIUS_MM = 10
# Minimum unrounded span shared by neighboring convex and concave radii.
MIN_STRAIGHT_MM = 0.25
GUIDE_RADIUS_MM = 1.5
GUIDE_MARGIN_MM = 0.05

# Panel mounting seats, bushings and stepped locators.
# TUBE_* describes the panel screw tube, not the frame support tube.
BUSHING_Z_MM = 11
BUSHING_RADIUS_MM = 7
BUSHING_GAP_MM = 0.45
RELIEF_RADIUS_MM = 0.4
RELIEF_DEPTH_MM = 0.2
TUBE_RADIUS_MM = 4.25
TUBE_GAP_MM = 0.45
TUBE_DEPTH_MM = 0.9
PAD_RADIUS_MM = 4.7
PAD_HEIGHT_MM = 2.4
PIN_RADIUS_MM = 1.05
PIN_HEIGHT_MM = 2

# Tapered seam guide.
SEAM_WIDTH_MM = 2.8
TAPER_LENGTH_MM = 12.5
TAPER_INSET_MM = 1.25
KEY_END_RADIUS_MM = 1
SEAM_OVERLAP_MM = 0.05

# Rear reference scale and blind-hole dimensions.
REF_PITCH_MM = 10
REF_MARGIN_MM = 4
REF_WIDTH_MM = 0.8
REF_MINOR_MM = 2.2
REF_MAJOR_MM = 4
REF_CROSS_MM = 6
REF_MARK_DEPTH_MM = 0.4
REF_D_MM = 3
REF_TIP_D_MM = 2
REF_DEPTH_MM = 2
REF_TIP_HEIGHT_MM = 0.5
REF_FLOOR_MM = 0.7
REF_LANE_GRID_MM = 2.5

# Panel border geometry shared by Edge and Corner.
EDGE_END_REAR_MM = 1.395
EDGE_END_INNER_MM = 10.8852578125
EDGE_SCREW_IN_MM = 8

# Oversized relief contour span; it encloses the qualified stock sizes.
CLEARANCE_SPAN_MM = 100
