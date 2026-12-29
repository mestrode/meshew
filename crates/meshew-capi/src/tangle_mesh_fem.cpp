// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

// tangle_mesh_fem.cpp - the C++ shim over the C ABI (issue #43, ADR 0002).
//
// Implements tangle_mesh_fem, declared in tangle_mesh.h, by calling the
// file-based C entry tangle_femm_mesh and reconstructing the Mesh object
// from the C arrays. The mesher itself is the Rust core behind the meshew
// staticlib; this translation unit moves data, it never re-implements
// meshing semantics.
//
// Contract (ADR 0002):
//  - outMesh is cleared on entry and empty after any failure, so a non-zero
//    return always means "no mesh", never a stale one.
//  - The host-read fields are populated: vertices (x, y, marker), triangles
//    (v, region_attrib), segments (v0, v1, marker), edges, pbc_pairs and
//    age_defs with their rings. holes, regions, pbc_twin, pbc_node_type,
//    pbc_defs and edge_boundary are left empty and are NOT GUARANTEED; host
//    code must not start reading them without a new decision.
//  - Marker packing ((conductor<<16)|(bmark+1), nodes positive, segments
//    and arcs negated), RCM ordering and the 1-based region_attrib are
//    produced by the core and carried over unchanged, never reconstructed
//    here.
//  - On failure the message returned by the C ABI is re-emitted verbatim to
//    std::cerr, preserving the "Error:" lines femm-qt's meshWithReason
//    captures and reformats (R14). Success-path console notes (for example
//    the openWithRetry note) are not reproduced; console text is advisory
//    except the failure "Error:" lines.
//  - rebuildAdjacency, locateTriangle and hasEdge stay declared but
//    undefined: no host code calls them, and the link error is the honest
//    signal (ADR 0002).
//  - Input resolution (full filename honored, bare base probed .fem then
//    .fee/.feh/.fec, openWithRetry) lives in the core reader path behind
//    the C ABI; this shim passes the name through unchanged.

// tangle_mesh.h and tangle_c.h both name the TangleStatus values. The C
// header guards its copy with TANGLE_STATUS_DEFINED, tangle_mesh.h does
// not; defining the guard first leaves the enum to tangle_mesh.h.
#define TANGLE_STATUS_DEFINED
#include "tangle_femm_c.h"

#include "tangle_mesh.h"

#include <iostream>
#include <string>
#include <utility>

namespace {

// The C ABI fills every array it reports through a positive count
// (tangle_femm_c.h). A violation of that contract is an internal error:
// report it instead of dereferencing a null pointer inside the host
// process. Never invents data.
bool array_present(const void* ptr, int count)
{
    return count <= 0 || ptr != nullptr;
}

// The AGE ring arrays are read through the prefix-sum offsets during the
// reconstruction below: offsets[0] == 0, agen >= 0 and
// offsets[i + 1] == offsets[i] + 2 * agen[i] must hold, or the ring assign
// would read out of bounds. Checked here so a contract violation is an
// internal error like a null pointer, never dereferenced.
bool age_offsets_consistent(const TangleFemmResult& r)
{
    if (r.nagedefs <= 0)
        return true;
    if (r.ageringoffsets[0] != 0)
        return false;
    for (int i = 0; i < r.nagedefs; ++i) {
        if (r.agen[i] < 0)
            return false;
        if (r.ageringoffsets[i + 1] != r.ageringoffsets[i] + 2 * r.agen[i])
            return false;
    }
    return true;
}

bool result_consistent(const TangleFemmResult& r)
{
    return array_present(r.pointlist, r.npoints)
        && array_present(r.pointmarkerlist, r.npoints)
        && array_present(r.trianglelist, r.ntriangles)
        && array_present(r.triangleattributelist, r.ntriangles)
        && array_present(r.segmentlist, r.nsegments)
        && array_present(r.segmentmarkerlist, r.nsegments)
        && array_present(r.edgelist, r.nedges)
        && array_present(r.pbclist, r.npbcpairs)
        && array_present(r.agename, r.nagedefs)
        && array_present(r.ageformat, r.nagedefs)
        && array_present(r.ageinnerangle, r.nagedefs)
        && array_present(r.ageouterangle, r.nagedefs)
        && array_present(r.ageri, r.nagedefs)
        && array_present(r.agero, r.nagedefs)
        && array_present(r.agetotalarclength, r.nagedefs)
        && array_present(r.agecx, r.nagedefs)
        && array_present(r.agecy, r.nagedefs)
        && array_present(r.agen, r.nagedefs)
        && array_present(r.ageringnodes, r.nagedefs)
        && array_present(r.ageringoffsets, r.nagedefs)
        && age_offsets_consistent(r);
}

}  // namespace

int tangle_mesh_fem(const std::string& inputBase, Mesh& outMesh)
{
    // Clear the caller's mesh up front: on any failure below it then stays
    // empty rather than retaining whatever it held before (the upstream
    // tangle_mesh_fem contract).
    outMesh = Mesh{};

    TangleFemmResult result;
    tangle_femm_result_init(&result);

    const int rc = tangle_femm_mesh(inputBase.c_str(), &result);

    if (rc != TANGLE_OK) {
        // Re-emit the returned message verbatim; the "Error:" lines are
        // the load-bearing part (R14). Success-path console notes are not
        // reproduced (and on this path the message is empty anyway).
        if (result.message != nullptr)
            std::cerr << result.message;
        tangle_femm_free_result(&result);
        return rc;
    }

    if (!result_consistent(result)) {
        std::cerr << "Error: internal error: inconsistent result arrays.\n";
        tangle_femm_free_result(&result);
        return TANGLE_ERR_INTERNAL;
    }

    // --- vertices: x, y and the packed node marker. id is the index; the
    // point attributes and lfs are not carried over the C ABI (no host code
    // reads them) and keep their empty/default values.
    outMesh.vertices.resize(result.npoints);
    for (int i = 0; i < result.npoints; ++i) {
        Point& p = outMesh.vertices[i];
        p.x = result.pointlist[2 * i];
        p.y = result.pointlist[2 * i + 1];
        p.id = i;
        p.marker = result.pointmarkerlist[i];
        p.attribs.clear();
        p.lfs = -1.0;
    }

    // --- triangles: the three vertices and the 1-based region attribute.
    // neighbors, region_max_area, marker and generation are not carried and
    // are NOT GUARANTEED; -1 neighbors follow the writer's "none" convention.
    outMesh.triangles.resize(result.ntriangles);
    for (int i = 0; i < result.ntriangles; ++i) {
        Triangle& t = outMesh.triangles[i];
        t.v = {result.trianglelist[3 * i], result.trianglelist[3 * i + 1],
               result.trianglelist[3 * i + 2]};
        t.neighbors = {-1, -1, -1};
        t.region_attrib = result.triangleattributelist[i];
        t.region_max_area = -1.0;
        t.marker = 0;
        t.generation = 0;
    }

    // --- segments: endpoints and the negated packed marker. The PBC
    // bookkeeping fields are not carried and keep their defaults.
    outMesh.segments.resize(result.nsegments);
    for (int i = 0; i < result.nsegments; ++i) {
        Segment& s = outMesh.segments[i];
        s.v0 = result.segmentlist[2 * i];
        s.v1 = result.segmentlist[2 * i + 1];
        s.marker = result.segmentmarkerlist[i];
        s.lfs = -1.0;
        s.pbc_type = -1;
        s.no_split = false;
        s.pbc_side = -1;
        s.pbc_partner = -1;
    }

    // --- edges: the pairs only. edge_boundary stays empty (not guaranteed).
    outMesh.edges.resize(result.nedges);
    for (int i = 0; i < result.nedges; ++i)
        outMesh.edges[i] = std::make_pair(result.edgelist[2 * i], result.edgelist[2 * i + 1]);

    // --- pbc_pairs: node_a, node_b, type.
    outMesh.pbc_pairs.resize(result.npbcpairs);
    for (int i = 0; i < result.npbcpairs; ++i) {
        outMesh.pbc_pairs[i].node_a = result.pbclist[3 * i];
        outMesh.pbc_pairs[i].node_b = result.pbclist[3 * i + 1];
        outMesh.pbc_pairs[i].type = result.pbclist[3 * i + 2];
    }

    // --- AGE definitions: the fixed-layout scalars plus the two rings,
    // unflattened through the prefix-sum offsets. The core produced the
    // ring order; this is pure data movement.
    outMesh.age_defs.resize(result.nagedefs);
    for (int i = 0; i < result.nagedefs; ++i) {
        AGEDef& age = outMesh.age_defs[i];
        age.name = (result.agename[i] != nullptr) ? result.agename[i] : "";
        age.format = result.ageformat[i];
        age.innerAngle = result.ageinnerangle[i];
        age.outerAngle = result.ageouterangle[i];
        age.ri = result.ageri[i];
        age.ro = result.agero[i];
        age.totalArcLength = result.agetotalarclength[i];
        age.cx = result.agecx[i];
        age.cy = result.agecy[i];
        const int n = result.agen[i];
        const int begin = result.ageringoffsets[i];
        age.n = n;
        age.innerNodes.assign(result.ageringnodes + begin, result.ageringnodes + begin + n);
        age.outerNodes.assign(result.ageringnodes + begin + n,
                              result.ageringnodes + result.ageringoffsets[i + 1]);
    }

    // holes, regions, pbc_twin, pbc_node_type, pbc_defs and edge_boundary
    // stay empty: not guaranteed (ADR 0002).

    tangle_femm_free_result(&result);
    return TANGLE_OK;
}
