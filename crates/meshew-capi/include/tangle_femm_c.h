/* SPDX-License-Identifier: MIT
 * SPDX-FileCopyrightText: 2026 mestrode
 *
 * tangle_femm_c.h - file-based FEMM extension to the tangle_c.h interface.
 *
 * EXPERIMENTAL: the interface may still change between releases.
 *
 * tangle_c.h is in-memory only; the FEMM path needs a file-based entry. It
 * lives in this separate header so tangle_c.h stays a byte-identical copy of
 * the vendored tangle_c.h (meshew ADR 0002).
 *
 * Meshes a FEMM input file the way tangle_mesh_fem does: a full filename
 * ending in .fem/.fee/.feh/.fec is honored as-is; a bare base is probed in
 * the order .fem, .fee, .feh, .fec by existence query. The bounded open
 * retry policy (backoff 25..400 ms, 8 attempts) applies to the file open.
 *
 * Minimal use:
 *
 *     TangleFemmResult out;
 *     tangle_femm_result_init(&out);
 *     if (tangle_femm_mesh("motor.fem", &out) != TANGLE_OK)
 *         fprintf(stderr, "%s", out.message);
 *     ...
 *     tangle_femm_free_result(&out);
 *
 * OWNERSHIP
 *
 * Everything in a TangleFemmResult belongs to the library; release it with
 * tangle_femm_free_result() and never with free().
 *
 * INDEXING
 *
 * Every index starts at 0.
 *
 * RETURN CODES
 *
 * The upstream TangleStatus values as tangle_mesh_fem yields them: 0 success,
 * 2 file not found, 3 parse error, 4 meshing failed; plus 1 for a bad call
 * (null pointer, bad struct_size) and 6 for internal errors (out of memory,
 * unexpected internal error).
 *
 * FIELDS
 *
 * The arrays carry exactly the fields femm-qt host code reads (meshew ADR
 * 0002): point coordinates and markers, triangle vertices and region
 * attributes, segment endpoints and markers, edge pairs, PBC node pairs and
 * the air-gap element (AGE) definitions. Holes, regions, neighbors and the
 * PBC declarations are not carried: no host code reads them through this
 * interface.
 */
#ifndef TANGLE_FEMM_C_H
#define TANGLE_FEMM_C_H

#include <stddef.h>
#include <string.h>   /* memset, for the init macro */
#include "tangle_c.h" /* TANGLE_C_API, TANGLE_ERR_INTERNAL */

#ifdef __cplusplus
extern "C" {
#endif

typedef struct TangleFemmResult {
    size_t  struct_size;          /* set by tangle_femm_result_init(); do not change */

    double *pointlist;            /* 2 per point */
    int    *pointmarkerlist;      /* 1 per point */
    int     npoints;

    int    *trianglelist;         /* 3 per triangle */
    double *triangleattributelist;/* 1 per triangle: the region attribute */
    int     ntriangles;

    int    *segmentlist;          /* 2 per segment */
    int    *segmentmarkerlist;    /* 1 per segment */
    int     nsegments;

    int    *edgelist;             /* 2 per edge */
    int     nedges;

    int    *pbclist;              /* 3 per pair: node_a, node_b, type */
    int     npbcpairs;

    /* Air-gap elements (AGE): parallel fixed-layout arrays, one entry per
     * definition, plus one flattened ring-index array. Definition i's inner
     * ring is ageringnodes[ageringoffsets[i] .. ageringoffsets[i]+agen[i]]
     * and its outer ring is
     * ageringnodes[ageringoffsets[i]+agen[i] .. ageringoffsets[i]+2*agen[i]];
     * ageringoffsets holds nagedefs+1 prefix sums. */
    char  **agename;              /* nagedefs NUL-terminated strings */
    int    *ageformat;
    double *ageinnerangle;
    double *ageouterangle;
    double *ageri;
    double *agero;
    double *agetotalarclength;
    double *agecx;
    double *agecy;
    int    *agen;                 /* nodes in one ring of this definition */
    int    *ageringnodes;
    int    *ageringoffsets;
    int     nagedefs;

    /* On failure, the error text; on success an empty string. NULL only if
     * the call could not use the struct at all. */
    char   *message;
} TangleFemmResult;

/* Zero a struct and set its struct_size. Call before first use. */
#define tangle_femm_result_init(p) \
    do { memset((p), 0, sizeof(TangleFemmResult)); (p)->struct_size = sizeof(TangleFemmResult); } while (0)

/* Mesh the FEMM input named by filename (full filename or bare base) and put
 * the result in out. Returns TANGLE_OK or an error code; on error out holds
 * no mesh, only a message. Whatever out held before is overwritten, not
 * freed. Call tangle_femm_free_result(out) afterwards in every case. */
TANGLE_C_API int tangle_femm_mesh(const char *filename, TangleFemmResult *out);

/* Release everything tangle_femm_mesh() put in out. Safe on a struct that
 * was only initialised, and safe to call twice. */
TANGLE_C_API void tangle_femm_free_result(TangleFemmResult *out);

#ifdef __cplusplus
}
#endif

#endif /* TANGLE_FEMM_C_H */
