# thin_gap_<name>.fem: two concentric circles a small distance apart, in a box.
#
#   python make_thin_gap.py <gap_mm> <out.fem> [radius_mm] [box_half_mm] [min_angle]
#                           [outer_turn_deg] [max_chord_deg]
#
# The gap between the circles is a thin layer all the way round: meshing it to
# the minimum angle needs elements about as small as the gap along the whole
# circumference, far more than the rest of the model. Everything else is FEMM's
# default: smart mesh on, arcs chorded at 1 degree, three "Air" block labels
# (inside, outside, in the gap) with automatic mesh size.
#
# outer_turn_deg turns the outer circle's two arc end points about the centre, so
# that the chords of the two circles do not line up; max_chord_deg is the arcs'
# maximum chord angle (FEMM's default is 1). A chord cuts inside its circle by
# R*(1-cos(chord/2)); when that exceeds the gap and the circles are turned, the
# chords of one circle cross those of the other.
import math
import sys

gap = float(sys.argv[1])
out = sys.argv[2]
R = float(sys.argv[3]) if len(sys.argv) > 3 else 10.0
B = float(sys.argv[4]) if len(sys.argv) > 4 else 30.0
minang = float(sys.argv[5]) if len(sys.argv) > 5 else 30.0
turn = math.radians(float(sys.argv[6])) if len(sys.argv) > 6 else 0.0
chord = float(sys.argv[7]) if len(sys.argv) > 7 else 1.0

r2 = R + gap
ct, st = math.cos(turn), math.sin(turn)
pts = [(-R, 0.0), (R, 0.0), (-r2 * ct, 0.0 - r2 * st), (r2 * ct, r2 * st),
       (-B, -B), (B, -B), (B, B), (-B, B)]
arcs = [(0, 1), (1, 0), (2, 3), (3, 2)]            # four half circles, 180 degrees each
segs = [(4, 5), (5, 6), (6, 7), (7, 4)]            # the box, boundary property 1 (A = 0)
labels = [(0.0, 0.0), (0.0, (R + B) / 2.0), (0.0, R + gap / 2.0)]
TAB = chr(9)

L = []
L += ["[Format]      =  4.0", "[Frequency]   =  0", "[Precision]   =  1e-08",
      "[MinAngle]    =  %g" % minang, "[DoSmartMesh] =  1", "[Depth]       =  1",
      "[LengthUnits] =  millimeters", "[ProblemType] =  planar", "[Coordinates] =  cartesian",
      "[ACSolver]    =  0", "[PrevType]    =  0", '[PrevSoln]    =  ""',
      '[Comment]     =  "thin gap between concentric circles: %g mm"' % gap,
      "[PointProps]   = 0", "[BdryProps]   = 1", "  <BeginBdry>", '    <BdryName> = "A0"',
      "    <BdryType> = 0"]
L += ["    <%s> = 0" % k for k in ("A_0", "A_1", "A_2", "Phi", "c0", "c0i", "c1", "c1i",
                                   "Mu_ssd", "Sigma_ssd", "innerangle", "outerangle")]
L += ["  <EndBdry>", "[BlockProps]  = 1", "  <BeginBlock>", '    <BlockName> = "Air"',
      "    <Mu_x> = 1", "    <Mu_y> = 1"]
L += ["    <%s> = %s" % (k, v) for k, v in (
    ("H_c", 0), ("H_cAngle", 0), ("J_re", 0), ("J_im", 0), ("Sigma", 0), ("d_lam", 0),
    ("Phi_h", 0), ("Phi_hx", 0), ("Phi_hy", 0), ("LamType", 0), ("LamFill", 1),
    ("NStrands", 0), ("WireD", 0), ("BHPoints", 0))]
L += ["  <EndBlock>", "[CircuitProps]  = 0"]
L.append("[NumPoints] = %d" % len(pts))
L += [TAB.join(["%.17g" % p[0], "%.17g" % p[1], "0", "0"]) for p in pts]
L.append("[NumSegments] = %d" % len(segs))
L += [TAB.join([str(s[0]), str(s[1]), "-1", "1", "0", "0"]) for s in segs]
L.append("[NumArcSegments] = %d" % len(arcs))
L += [TAB.join([str(a[0]), str(a[1]), "180", "%g" % chord, "0", "0", "0"]) for a in arcs]
L.append("[NumHoles] = 0")
L.append("[NumBlockLabels] = %d" % len(labels))
L += [TAB.join(["%.17g" % p[0], "%.17g" % p[1], "1", "-1", "0", "0", "0", "1", "0"]) for p in labels]
open(out, "w", newline="\n").write("\n".join(L) + "\n")
print("wrote", out)
