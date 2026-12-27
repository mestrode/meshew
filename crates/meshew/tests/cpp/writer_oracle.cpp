// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

#include <cstdlib>
#include <filesystem>
#include <string>

#define main tangle_program_main
#include "tangle.cpp"
#undef main

static Point makePoint(double x, double y, int marker, double a0, double a1, double lfs){
    Point p;
    p.x=x; p.y=y; p.marker=marker; p.attribs={a0,a1}; p.lfs=lfs;
    return p;
}

static Segment makeSegment(int v0, int v1, int marker, double lfs){
    Segment s;
    s.v0=v0; s.v1=v1; s.marker=marker; s.lfs=lfs;
    return s;
}

static Mesh makeMesh(){
    Mesh mesh;
    mesh.vertices={
        makePoint(10,0,2,0.1,1e20,0.25),
        makePoint(0,10,3,-0.0,3.5,-1),
        makePoint(11,0,0,2.25,4.5,0.5),
        makePoint(0,11,9,5.25,6.5,-1),
    };
    mesh.triangles.resize(2);
    mesh.triangles[0].v={0,1,2};
    mesh.triangles[0].neighbors={-1,1,-1};
    mesh.triangles[0].region_attrib=2.5;
    mesh.triangles[1].v={1,3,2};
    mesh.triangles[1].neighbors={0,-1,-1};
    mesh.triangles[1].region_attrib=-0.0;
    mesh.segments={
        makeSegment(0,1,0,0.5),
        makeSegment(1,2,7,-1),
        makeSegment(2,3,0,0.25),
        makeSegment(3,0,4,-1),
    };
    mesh.edges={{0,1},{1,2},{2,3},{0,2},{1,3}};
    mesh.pbc_pairs={{0,2,0},{1,3,1}};
    AGEDef age;
    age.name="tied-ring";
    age.format=1;
    age.innerAngle=0;
    age.outerAngle=0;
    age.ri=10;
    age.ro=11;
    age.totalArcLength=90;
    age.cx=0;
    age.cy=0;
    age.n=2;
    age.innerNodes={0,1};
    age.outerNodes={2,3};
    mesh.age_defs={age};
    return mesh;
}

int main(int argc, char** argv){
    if(argc!=4) return TANGLE_ERR_USAGE;
    const std::filesystem::path dir=fsPath(argv[1]);
    std::filesystem::create_directories(dir);
    Options opts;
    opts.zero_indexed=std::string(argv[2])=="zero";
    opts.first_index=opts.zero_indexed?0:1;
    Mesh mesh=makeMesh();
    if(std::string(argv[3])=="flags")
        mesh.edge_boundary={1,0,1,1,1};
    const std::string base=(dir/"mesh").string();
    writeNodeFile(base+".node",mesh.vertices,2,true,opts);
    writeEleFile(base+".ele",mesh,true,opts);
    writeEdgeFile(base+".edge",mesh,opts);
    writeNeighFile(base+".neigh",mesh,opts);
    writePolyFile(base+".poly",mesh,opts);
    writePbcFile(base+".pbc",mesh,opts);
    return TANGLE_OK;
}
