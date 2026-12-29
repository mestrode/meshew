// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

// Behavioral round-trip through the C++ shim (issue #43, ADR 0002).
//
// Loads a .fem through tangle_mesh_fem (the shim over the C ABI), verifies
// the reconstructed Mesh against the arrays the C ABI returns for the same
// input, and checks the console contract: failure messages re-emitted
// verbatim to std::cerr with the "Error:" lines preserved (R14), the
// success path silent, outMesh cleared on entry and empty after failure.
//
// Usage: roundtrip <fixture.fem>
// The fixture must carry both AGE definitions and PBC pairs (the parity
// corpus generates age-pbc-base.fem for exactly that combination).

// tangle_mesh.h and tangle_c.h both name the TangleStatus values. The C
// header guards its copy with TANGLE_STATUS_DEFINED, tangle_mesh.h does
// not; defining the guard first leaves the enum to tangle_mesh.h.
#define TANGLE_STATUS_DEFINED
#include "tangle_femm_c.h"
#include "tangle_mesh.h"

#include <cstdio>
#include <cstring>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

namespace {

int failures = 0;

void check(bool ok, const std::string& what)
{
    if (!ok) {
        std::cerr << "FAIL: " << what << "\n";
        ++failures;
    }
}

// The femm-qt capture pattern (script_callbacks.cpp, meshWithReason): swap
// the cerr buffer for the duration of the call. Verifies the shim's
// re-emission is capturable exactly the way the host captures it.
int call_capturing_cerr(const std::string& input, Mesh& mesh, std::string& captured)
{
    std::ostringstream cap;
    std::streambuf* old = std::cerr.rdbuf(cap.rdbuf());
    int rc;
    try {
        rc = tangle_mesh_fem(input, mesh);
    } catch (...) {
        std::cerr.rdbuf(old);
        throw;
    }
    std::cerr.rdbuf(old);
    captured = cap.str();
    return rc;
}

// The C arrays of the same call, copied out and freed, as the reference the
// shim must reconstruct: whatever the core produced, unmoved.
struct CReference {
    int rc = -1;
    int npoints = 0, ntriangles = 0, nsegments = 0, nedges = 0, npbcpairs = 0, nagedefs = 0;
    std::vector<double> pointlist;
    std::vector<int> pointmarkerlist;
    std::vector<int> trianglelist;
    std::vector<double> triangleattributelist;
    std::vector<int> segmentlist;
    std::vector<int> segmentmarkerlist;
    std::vector<int> edgelist;
    std::vector<int> pbclist;
    std::vector<std::string> agename;
    std::vector<int> ageformat;
    std::vector<double> ageinnerangle, ageouterangle, ageri, agero;
    std::vector<double> agetotalarclength, agecx, agecy;
    std::vector<int> agen, ageringnodes, ageringoffsets;
    std::string message;
};

CReference c_reference(const std::string& input)
{
    CReference ref;
    TangleFemmResult result;
    tangle_femm_result_init(&result);
    ref.rc = tangle_femm_mesh(input.c_str(), &result);
    ref.npoints = result.npoints;
    ref.ntriangles = result.ntriangles;
    ref.nsegments = result.nsegments;
    ref.nedges = result.nedges;
    ref.npbcpairs = result.npbcpairs;
    ref.nagedefs = result.nagedefs;
    // On failure the arrays are NULL and only the message is set
    // (tangle_femm_c.h); copy the arrays on success only.
    if (ref.rc != TANGLE_OK) {
        if (result.message != nullptr) ref.message = result.message;
        tangle_femm_free_result(&result);
        return ref;
    }
    for (int i = 0; i < 2 * result.npoints; ++i) ref.pointlist.push_back(result.pointlist[i]);
    for (int i = 0; i < result.npoints; ++i) ref.pointmarkerlist.push_back(result.pointmarkerlist[i]);
    for (int i = 0; i < 3 * result.ntriangles; ++i) ref.trianglelist.push_back(result.trianglelist[i]);
    for (int i = 0; i < result.ntriangles; ++i)
        ref.triangleattributelist.push_back(result.triangleattributelist[i]);
    for (int i = 0; i < 2 * result.nsegments; ++i) ref.segmentlist.push_back(result.segmentlist[i]);
    for (int i = 0; i < result.nsegments; ++i)
        ref.segmentmarkerlist.push_back(result.segmentmarkerlist[i]);
    for (int i = 0; i < 2 * result.nedges; ++i) ref.edgelist.push_back(result.edgelist[i]);
    for (int i = 0; i < 3 * result.npbcpairs; ++i) ref.pbclist.push_back(result.pbclist[i]);
    for (int i = 0; i < result.nagedefs; ++i) {
        ref.agename.push_back(result.agename[i]);
        ref.ageformat.push_back(result.ageformat[i]);
        ref.ageinnerangle.push_back(result.ageinnerangle[i]);
        ref.ageouterangle.push_back(result.ageouterangle[i]);
        ref.ageri.push_back(result.ageri[i]);
        ref.agero.push_back(result.agero[i]);
        ref.agetotalarclength.push_back(result.agetotalarclength[i]);
        ref.agecx.push_back(result.agecx[i]);
        ref.agecy.push_back(result.agecy[i]);
        ref.agen.push_back(result.agen[i]);
    }
    for (int i = 0; i < result.nagedefs + 1; ++i)
        ref.ageringoffsets.push_back(result.ageringoffsets[i]);
    for (int i = 0; i < ref.ageringoffsets.back(); ++i)
        ref.ageringnodes.push_back(result.ageringnodes[i]);
    if (result.message != nullptr) ref.message = result.message;
    tangle_femm_free_result(&result);
    return ref;
}

bool same_double(double a, double b)
{
    return std::memcmp(&a, &b, sizeof a) == 0;  // bit-identical, not almost-equal
}

}  // namespace

int main(int argc, char** argv)
{
    if (argc != 2) {
        std::cerr << "usage: roundtrip <fixture.fem>\n";
        return 2;
    }
    const std::string fixture = argv[1];

    // --- 1. Success round-trip: the reconstructed Mesh equals the C arrays ---
    {
        Mesh mesh;
        mesh.vertices.push_back(Point{});  // stale content: must be cleared on entry
        std::string captured;
        const int rc = call_capturing_cerr(fixture, mesh, captured);
        check(rc == TANGLE_OK, "tangle_mesh_fem returns TANGLE_OK");
        check(captured.empty(), "success path prints no console notes");

        const CReference ref = c_reference(fixture);
        check(ref.rc == TANGLE_OK, "the C reference call succeeds");

        check((int)mesh.vertices.size() == ref.npoints, "vertex count matches the C arrays");
        check((int)mesh.triangles.size() == ref.ntriangles, "triangle count matches");
        check((int)mesh.segments.size() == ref.nsegments, "segment count matches");
        check((int)mesh.edges.size() == ref.nedges, "edge count matches");
        check((int)mesh.pbc_pairs.size() == ref.npbcpairs, "pbc pair count matches");
        check((int)mesh.age_defs.size() == ref.nagedefs, "AGE def count matches");

        for (int i = 0; i < ref.npoints; ++i) {
            const Point& p = mesh.vertices[i];
            check(same_double(p.x, ref.pointlist[2 * i]), "vertex x bit-identical");
            check(same_double(p.y, ref.pointlist[2 * i + 1]), "vertex y bit-identical");
            check(p.marker == ref.pointmarkerlist[i], "node marker carried unchanged");
            // No sign check on purpose: input nodes carry the positive packed
            // marker, but a Steiner point inserted on a segment takes that
            // segment's negated marker. The packing is core-produced and
            // parity-gated; this round-trip gates the carry, not the packing.
            check(p.id == i, "vertex id is the index");
        }
        for (int i = 0; i < ref.ntriangles; ++i) {
            const Triangle& t = mesh.triangles[i];
            for (int j = 0; j < 3; ++j) {
                check(t.v[j] == ref.trianglelist[3 * i + j], "triangle vertices carried unchanged");
                check(t.v[j] >= 0 && t.v[j] < ref.npoints, "triangle vertex index in range");
            }
            check(same_double(t.region_attrib, ref.triangleattributelist[i]),
                  "region_attrib carried unchanged");
            // No 1-based check on purpose: triangles outside every block
            // label (the AGE gap) carry 0; labeled regions are 1-based.
            // Both are core-produced and parity-gated.
            check(t.region_attrib >= 0.0, "region_attrib is non-negative");
        }
        for (int i = 0; i < ref.nsegments; ++i) {
            const Segment& s = mesh.segments[i];
            check(s.v0 == ref.segmentlist[2 * i] && s.v1 == ref.segmentlist[2 * i + 1],
                  "segment endpoints carried unchanged");
            check(s.marker == ref.segmentmarkerlist[i], "segment marker carried unchanged");
            check(s.marker <= 0, "segment markers are non-positive (packed, negated)");
        }
        for (int i = 0; i < ref.nedges; ++i)
            check(mesh.edges[i].first == ref.edgelist[2 * i]
                      && mesh.edges[i].second == ref.edgelist[2 * i + 1],
                  "edge pairs carried unchanged");
        for (int i = 0; i < ref.npbcpairs; ++i)
            check(mesh.pbc_pairs[i].node_a == ref.pbclist[3 * i]
                      && mesh.pbc_pairs[i].node_b == ref.pbclist[3 * i + 1]
                      && mesh.pbc_pairs[i].type == ref.pbclist[3 * i + 2],
                  "pbc pair carried unchanged");
        for (int i = 0; i < ref.nagedefs; ++i) {
            const AGEDef& age = mesh.age_defs[i];
            check(age.name == ref.agename[i], "AGE name carried unchanged");
            check(age.format == ref.ageformat[i], "AGE format carried unchanged");
            check(same_double(age.innerAngle, ref.ageinnerangle[i]), "AGE innerAngle carried unchanged");
            check(same_double(age.outerAngle, ref.ageouterangle[i]), "AGE outerAngle carried unchanged");
            check(same_double(age.ri, ref.ageri[i]), "AGE ri carried unchanged");
            check(same_double(age.ro, ref.agero[i]), "AGE ro carried unchanged");
            check(same_double(age.totalArcLength, ref.agetotalarclength[i]),
                  "AGE totalArcLength carried unchanged");
            check(same_double(age.cx, ref.agecx[i]), "AGE cx carried unchanged");
            check(same_double(age.cy, ref.agecy[i]), "AGE cy carried unchanged");
            check(age.n == ref.agen[i], "AGE n carried unchanged");
            const int begin = ref.ageringoffsets[i];
            const int end = ref.ageringoffsets[i + 1];
            check((int)age.innerNodes.size() == age.n && (int)age.outerNodes.size() == age.n,
                  "AGE rings unflattened to n entries each");
            for (int j = 0; j < age.n; ++j) {
                check(age.innerNodes[j] == ref.ageringnodes[begin + j], "inner ring carried unchanged");
                check(age.outerNodes[j] == ref.ageringnodes[begin + age.n + j],
                      "outer ring carried unchanged");
                check(age.innerNodes[j] >= 0 && age.innerNodes[j] < ref.npoints,
                      "inner ring index valid");
                check(age.outerNodes[j] >= 0 && age.outerNodes[j] < ref.npoints,
                      "outer ring index valid");
            }
            check(end == begin + 2 * age.n, "ring offsets consistent with 2n entries");
        }

        // The fixture is known to carry AGE and PBC: the reconstruction of
        // both must actually have been exercised.
        check(ref.nagedefs >= 1, "fixture carries an AGE definition");
        check(ref.npbcpairs >= 1, "fixture carries a PBC pair");

        // Not-guaranteed fields stay empty (ADR 0002).
        check(mesh.holes.empty(), "holes left empty (not guaranteed)");
        check(mesh.regions.empty(), "regions left empty (not guaranteed)");
        check(mesh.pbc_twin.empty(), "pbc_twin left empty (not guaranteed)");
        check(mesh.pbc_node_type.empty(), "pbc_node_type left empty (not guaranteed)");
        check(mesh.pbc_defs.empty(), "pbc_defs left empty (not guaranteed)");
        check(mesh.edge_boundary.empty(), "edge_boundary left empty (not guaranteed)");
    }

    // --- 2. Failure: missing file (TANGLE_ERR_NO_FILE, message verbatim) ---
    {
        Mesh mesh;
        mesh.vertices.push_back(Point{});  // must be gone after the failure
        std::string captured;
        const std::string missing = "roundtrip-missing-base";
        const int rc = call_capturing_cerr(missing, mesh, captured);
        check(rc == TANGLE_ERR_NO_FILE, "missing base returns TANGLE_ERR_NO_FILE");
        check(mesh.vertices.empty() && mesh.triangles.empty() && mesh.segments.empty(),
              "mesh empty after failure");
        const CReference ref = c_reference(missing);
        check(ref.rc == TANGLE_ERR_NO_FILE, "the C reference call fails alike");
        check(captured == ref.message, "cerr re-emits the C message verbatim");
        check(captured == "Could not find .fem file for: " + missing + "\n",
              "the no-file line is the upstream text");
    }

    // --- 3. Failure: parse error ("Error:" line preserved, verbatim) ---
    {
        const std::string bad = "roundtrip-bad.fem";
        FILE* f = fopen(bad.c_str(), "w");
        if (f == nullptr) {
            std::cerr << "FAIL: cannot write " << bad << "\n";
            return 2;
        }
        // A segment referencing a vertex that does not exist: a reader
        // refusal with an "Error:" reason line.
        fputs("[MinAngle] = 20\n[NumPoints] = 3\n0 0 0 0\n1 0 0 0\n2 1 0 0\n"
              "[NumSegments] = 1\n0 7 0 0 0 0\n[NumArcSegments] = 0\n"
              "[NumHoles] = 0\n[NumBlockLabels] = 0\n", f);
        fclose(f);

        Mesh mesh;
        mesh.triangles.push_back(Triangle{});  // must be gone after the failure
        std::string captured;
        const int rc = call_capturing_cerr(bad, mesh, captured);
        check(rc == TANGLE_ERR_PARSE, "parse refusal returns TANGLE_ERR_PARSE");
        check(mesh.vertices.empty() && mesh.triangles.empty() && mesh.segments.empty(),
              "mesh empty after failure");
        const CReference ref = c_reference(bad);
        check(ref.rc == TANGLE_ERR_PARSE, "the C reference call fails alike");
        check(captured == ref.message, "cerr re-emits the C message verbatim");
        check(captured.rfind("Error:", 0) == 0, "the parse failure text starts with Error:");
    }

    if (failures == 0) {
        std::cout << "roundtrip: all checks passed\n";
        return 0;
    }
    std::cout << "roundtrip: " << failures << " check(s) failed\n";
    return 1;
}
