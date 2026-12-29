// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Lawson point insertion transliterated from `tangle.cpp`.

#![allow(non_snake_case)]
// Stage 0 preserves the C++ signature and index loops.
#![allow(clippy::too_many_arguments, clippy::needless_range_loop)]

use std::collections::HashSet;

use crate::delaunay::deadTriangle;
use crate::geometry::{PipelineState, locateTriangle};
use crate::predicates::{inCircle, orient2d_xy};
use meshew_io::geometry::edgeKey;
use meshew_io::mesh::{Mesh, Point, Triangle, cppMax};

fn triCCW(mesh: &Mesh, a: i32, b: i32, c: i32) -> bool {
    orient2d_xy(
        mesh.vertices[a as usize].x,
        mesh.vertices[a as usize].y,
        mesh.vertices[b as usize].x,
        mesh.vertices[b as usize].y,
        mesh.vertices[c as usize].x,
        mesh.vertices[c as usize].y,
    ) > 0.0
}

fn assignedTriangle(
    v: [i32; 3],
    neighbors: [i32; 3],
    region_attrib: f64,
    region_max_area: f64,
) -> Triangle {
    Triangle {
        v,
        neighbors,
        region_attrib,
        region_max_area,
        marker: 0,
        generation: 0,
    }
}

#[doc(hidden)]
pub fn insertPointLawson(
    mesh: &mut Mesh,
    np: &Point,
    hintTri: i32,
    constrainedEdges: &HashSet<(i32, i32)>,
    affected: &mut Vec<i32>,
    flipBuf: Option<&mut Vec<(i32, i32)>>,
    minDist2: f64,
    state: &PipelineState,
) -> i32 {
    let pidx = mesh.vertices.len() as i32;
    mesh.vertices.push(np.clone());

    let mut ti = locateTriangle(mesh, np.x, np.y, hintTri, state);
    if ti < 0 {
        mesh.vertices.pop();
        return -1;
    }

    let mut onEdge = -1;
    for _refine in 0..mesh.triangles.len() as i32 {
        let tr = &mesh.triangles[ti as usize];
        if tr.v[0] < 0 {
            mesh.vertices.pop();
            return -1;
        }
        onEdge = -1;
        let mut negEdge = -1;
        for j in 0..3 {
            let o = orient2d_xy(
                mesh.vertices[tr.v[j] as usize].x,
                mesh.vertices[tr.v[j] as usize].y,
                mesh.vertices[tr.v[(j + 1) % 3] as usize].x,
                mesh.vertices[tr.v[(j + 1) % 3] as usize].y,
                np.x,
                np.y,
            );
            if o == 0.0 {
                onEdge = j as i32;
            } else if o < 0.0 {
                negEdge = j as i32;
            }
        }
        if negEdge < 0 {
            break;
        }
        let nb = tr.neighbors[negEdge as usize];
        if nb < 0 {
            break;
        }
        ti = nb;
        onEdge = -1;
    }

    let t = mesh.triangles[ti as usize].clone();
    if onEdge < 0 {
        for j in 0..3 {
            let va = t.v[j];
            let vb = t.v[(j + 1) % 3];
            let edx = mesh.vertices[vb as usize].x - mesh.vertices[va as usize].x;
            let edy = mesh.vertices[vb as usize].y - mesh.vertices[va as usize].y;
            let o = orient2d_xy(
                mesh.vertices[va as usize].x,
                mesh.vertices[va as usize].y,
                mesh.vertices[vb as usize].x,
                mesh.vertices[vb as usize].y,
                np.x,
                np.y,
            );
            if o * o < state.eps * state.eps * (edx * edx + edy * edy) {
                onEdge = j as i32;
                break;
            }
        }
    }

    let rejR2 = cppMax(state.eps * state.eps, minDist2);
    for j in 0..3 {
        let dx = mesh.vertices[t.v[j] as usize].x - np.x;
        let dy = mesh.vertices[t.v[j] as usize].y - np.y;
        if dx * dx + dy * dy < rejR2 {
            mesh.vertices.pop();
            return -1;
        }
    }

    let reg_attr = t.region_attrib;
    let reg_area = t.region_max_area;
    let mut flipStackLocal: Vec<(i32, i32)> = vec![];
    let flipStack = match flipBuf {
        Some(buffer) => buffer,
        None => &mut flipStackLocal,
    };
    flipStack.clear();

    if onEdge < 0 {
        let v0 = t.v[0];
        let v1 = t.v[1];
        let v2 = t.v[2];
        if !triCCW(mesh, v0, v1, pidx) || !triCCW(mesh, v1, v2, pidx) || !triCCW(mesh, v2, v0, pidx)
        {
            mesh.vertices.pop();
            return -1;
        }
        let n0 = t.neighbors[0];
        let n1 = t.neighbors[1];
        let n2 = t.neighbors[2];

        let t0 = ti;
        let t1 = mesh.triangles.len() as i32;
        mesh.triangles.push(deadTriangle());
        let t2 = mesh.triangles.len() as i32;
        mesh.triangles.push(deadTriangle());

        mesh.triangles[t0 as usize] =
            assignedTriangle([v0, v1, pidx], [n0, t1, t2], reg_attr, reg_area);
        mesh.triangles[t1 as usize] =
            assignedTriangle([v1, v2, pidx], [n1, t2, t0], reg_attr, reg_area);
        mesh.triangles[t2 as usize] =
            assignedTriangle([v2, v0, pidx], [n2, t0, t1], reg_attr, reg_area);

        if n1 >= 0 {
            for k in 0..3 {
                if mesh.triangles[n1 as usize].neighbors[k] == ti {
                    mesh.triangles[n1 as usize].neighbors[k] = t1;
                    break;
                }
            }
        }
        if n2 >= 0 {
            for k in 0..3 {
                if mesh.triangles[n2 as usize].neighbors[k] == ti {
                    mesh.triangles[n2 as usize].neighbors[k] = t2;
                    break;
                }
            }
        }

        flipStack.push((t0, 0));
        flipStack.push((t1, 0));
        flipStack.push((t2, 0));
        affected.push(t0);
        affected.push(t1);
        affected.push(t2);
    } else {
        let edge = onEdge as usize;
        let va = t.v[edge];
        let vb = t.v[(edge + 1) % 3];
        let vc = t.v[(edge + 2) % 3];
        let n_ab = t.neighbors[edge];
        let n_bvc = t.neighbors[(edge + 1) % 3];
        let n_cva = t.neighbors[(edge + 2) % 3];

        if n_ab < 0 {
            if !triCCW(mesh, va, pidx, vc) || !triCCW(mesh, pidx, vb, vc) {
                mesh.vertices.pop();
                return -1;
            }
            let t0 = ti;
            let t1 = mesh.triangles.len() as i32;
            mesh.triangles.push(deadTriangle());
            mesh.triangles[t0 as usize] =
                assignedTriangle([va, pidx, vc], [-1, t1, n_cva], reg_attr, reg_area);
            mesh.triangles[t1 as usize] =
                assignedTriangle([pidx, vb, vc], [-1, n_bvc, t0], reg_attr, reg_area);
            if n_bvc >= 0 {
                for k in 0..3 {
                    if mesh.triangles[n_bvc as usize].neighbors[k] == ti {
                        mesh.triangles[n_bvc as usize].neighbors[k] = t1;
                        break;
                    }
                }
            }
            flipStack.push((t0, 2));
            flipStack.push((t1, 1));
            affected.push(t0);
            affected.push(t1);
        } else {
            let tn = mesh.triangles[n_ab as usize].clone();
            let mut je = -1;
            for k in 0..3 {
                if tn.neighbors[k] == ti {
                    je = k as i32;
                    break;
                }
            }
            if je < 0 {
                mesh.vertices.pop();
                return -1;
            }
            let je = je as usize;
            let vd = tn.v[(je + 2) % 3];
            {
                let dx = mesh.vertices[vd as usize].x - np.x;
                let dy = mesh.vertices[vd as usize].y - np.y;
                if dx * dx + dy * dy < rejR2 {
                    mesh.vertices.pop();
                    return -1;
                }
            }
            let (n_avd, n_dvb) = if tn.v[je] == vb && tn.v[(je + 1) % 3] == va {
                (tn.neighbors[(je + 1) % 3], tn.neighbors[(je + 2) % 3])
            } else {
                (tn.neighbors[(je + 2) % 3], tn.neighbors[(je + 1) % 3])
            };

            if !triCCW(mesh, va, pidx, vc)
                || !triCCW(mesh, pidx, vb, vc)
                || !triCCW(mesh, vb, pidx, vd)
                || !triCCW(mesh, pidx, va, vd)
            {
                mesh.vertices.pop();
                return -1;
            }
            let reg_attr2 = tn.region_attrib;
            let reg_area2 = tn.region_max_area;

            let t0 = ti;
            let t1 = mesh.triangles.len() as i32;
            mesh.triangles.push(deadTriangle());
            let t2 = n_ab;
            let t3 = mesh.triangles.len() as i32;
            mesh.triangles.push(deadTriangle());

            mesh.triangles[t0 as usize] =
                assignedTriangle([va, pidx, vc], [t3, t1, n_cva], reg_attr, reg_area);
            mesh.triangles[t1 as usize] =
                assignedTriangle([pidx, vb, vc], [t2, n_bvc, t0], reg_attr, reg_area);
            mesh.triangles[t2 as usize] =
                assignedTriangle([vb, pidx, vd], [t1, t3, n_dvb], reg_attr2, reg_area2);
            mesh.triangles[t3 as usize] =
                assignedTriangle([pidx, va, vd], [t0, n_avd, t2], reg_attr2, reg_area2);

            if n_bvc >= 0 {
                for k in 0..3 {
                    if mesh.triangles[n_bvc as usize].neighbors[k] == ti {
                        mesh.triangles[n_bvc as usize].neighbors[k] = t1;
                        break;
                    }
                }
            }
            if n_avd >= 0 {
                for k in 0..3 {
                    if mesh.triangles[n_avd as usize].neighbors[k] == n_ab {
                        mesh.triangles[n_avd as usize].neighbors[k] = t3;
                        break;
                    }
                }
            }

            flipStack.push((t0, 2));
            flipStack.push((t1, 1));
            flipStack.push((t2, 2));
            flipStack.push((t3, 1));
            affected.push(t0);
            affected.push(t1);
            affected.push(t2);
            affected.push(t3);
        }
    }

    while let Some((ft, fj)) = flipStack.pop() {
        let tri = mesh.triangles[ft as usize].clone();
        if tri.v[0] < 0 {
            continue;
        }
        let fn_ = tri.neighbors[fj as usize];
        if fn_ < 0 {
            continue;
        }
        let fa = tri.v[fj as usize];
        let fb = tri.v[(fj as usize + 1) % 3];
        let fp = tri.v[(fj as usize + 2) % 3];
        if constrainedEdges.contains(&edgeKey(fa, fb)) {
            continue;
        }
        let tri_n = mesh.triangles[fn_ as usize].clone();
        if tri_n.v[0] < 0 {
            continue;
        }
        let mut fj2 = -1;
        for k in 0..3 {
            if tri_n.neighbors[k] == ft {
                fj2 = k as i32;
                break;
            }
        }
        if fj2 < 0 {
            continue;
        }
        let fj2 = fj2 as usize;
        let fq = tri_n.v[(fj2 + 2) % 3];
        if inCircle(
            &mesh.vertices[fa as usize],
            &mesh.vertices[fb as usize],
            &mesh.vertices[fp as usize],
            &mesh.vertices[fq as usize],
        ) <= 0.0
        {
            continue;
        }

        let n_fb_fp = tri.neighbors[(fj as usize + 1) % 3];
        let n_fp_fa = tri.neighbors[(fj as usize + 2) % 3];
        let mut n_ext1 = tri_n.neighbors[(fj2 + 1) % 3];
        let mut n_ext2 = tri_n.neighbors[(fj2 + 2) % 3];
        if tri_n.v[fj2] != fb {
            std::mem::swap(&mut n_ext1, &mut n_ext2);
        }
        let ra = tri.region_attrib;
        let ra2 = tri.region_max_area;
        let rb = tri_n.region_attrib;
        let rb2 = tri_n.region_max_area;

        mesh.triangles[ft as usize] =
            assignedTriangle([fa, fq, fp], [n_ext1, fn_, n_fp_fa], ra, ra2);
        mesh.triangles[fn_ as usize] =
            assignedTriangle([fb, fp, fq], [n_fb_fp, ft, n_ext2], rb, rb2);

        if n_ext1 >= 0 {
            for k in 0..3 {
                if mesh.triangles[n_ext1 as usize].neighbors[k] == fn_ {
                    mesh.triangles[n_ext1 as usize].neighbors[k] = ft;
                    break;
                }
            }
        }
        if n_fb_fp >= 0 {
            for k in 0..3 {
                if mesh.triangles[n_fb_fp as usize].neighbors[k] == ft {
                    mesh.triangles[n_fb_fp as usize].neighbors[k] = fn_;
                    break;
                }
            }
        }

        affected.push(ft);
        affected.push(fn_);
        flipStack.push((ft, 0));
        flipStack.push((fn_, 2));
    }

    for &ai in affected.iter() {
        if ai >= 0 && ai < mesh.triangles.len() as i32 {
            mesh.triangles[ai as usize].generation += 1;
        }
    }
    pidx
}
