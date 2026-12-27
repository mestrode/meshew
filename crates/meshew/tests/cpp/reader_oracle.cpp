// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

#include <cinttypes>
#include <cstring>

#define main tangle_program_main
#include "tangle.cpp"
#undef main

static std::string hexDouble(double value){
    uint64_t bits;
    std::memcpy(&bits, &value, sizeof(bits));
    char buf[17];
    std::snprintf(buf, sizeof(buf), "%016" PRIx64, bits);
    return buf;
}

static std::string hexName(const std::string& value){
    static const char digits[]="0123456789abcdef";
    std::string out;
    out.reserve(value.size()*2);
    for(unsigned char byte:value){
        out.push_back(digits[byte>>4]);
        out.push_back(digits[byte&15]);
    }
    return out;
}

static void optionBool(const char* name, bool value){
    std::cout<<"option "<<name<<" "<<(value?1:0)<<"\n";
}

static void optionDouble(const char* name, double value){
    std::cout<<"option "<<name<<" "<<hexDouble(value)<<"\n";
}

static void dumpOptions(const Options& o){
    optionBool("pslg",o.pslg);
    optionBool("no_poly_out",o.no_poly_out);
    optionBool("dump_poly",o.dump_poly);
    optionBool("jettison",o.jettison);
    optionBool("quality",o.quality);
    optionBool("edges",o.edges);
    optionBool("regions",o.regions);
    optionBool("area_limit",o.area_limit);
    optionBool("zero_indexed",o.zero_indexed);
    optionBool("quiet",o.quiet);
    optionBool("suppress_iter",o.suppress_iter);
    optionBool("no_holes",o.no_holes);
    optionBool("no_steiner",o.no_steiner);
    optionBool("neighbors",o.neighbors);
    optionBool("stamp",o.stamp);
    optionBool("clean_pslg",o.clean_pslg);
    optionBool("no_lfs_output",o.no_lfs_output);
    optionBool("reorder",o.reorder);
    optionDouble("min_angle",o.min_angle);
    optionDouble("max_area",o.max_area);
    optionDouble("clean_tol",o.clean_tol);
    std::cout<<"option first_index "<<o.first_index<<"\n";
}

static void dumpMesh(const Mesh& mesh, const Options& opts, int nAttribs, int nMarkers){
    std::cout<<"nAttribs "<<nAttribs<<"\n";
    std::cout<<"nMarkers "<<nMarkers<<"\n";
    dumpOptions(opts);

    std::cout<<"points "<<mesh.vertices.size()<<"\n";
    for(size_t i=0;i<mesh.vertices.size();i++){
        const auto& p=mesh.vertices[i];
        std::cout<<"point "<<i<<" "<<p.id<<" "<<p.marker<<" "
                 <<hexDouble(p.x)<<" "<<hexDouble(p.y)<<" "<<hexDouble(p.lfs)<<" "
                 <<p.attribs.size();
        for(double value:p.attribs) std::cout<<" "<<hexDouble(value);
        std::cout<<"\n";
    }
    std::cout<<"segments "<<mesh.segments.size()<<"\n";
    for(size_t i=0;i<mesh.segments.size();i++){
        const auto& s=mesh.segments[i];
        std::cout<<"segment "<<i<<" "<<s.v0<<" "<<s.v1<<" "<<s.marker<<" "
                 <<hexDouble(s.lfs)<<" "<<s.pbc_type<<" "<<(s.no_split?1:0)<<" "
                 <<s.pbc_side<<" "<<s.pbc_partner<<"\n";
    }
    std::cout<<"holes "<<mesh.holes.size()<<"\n";
    for(size_t i=0;i<mesh.holes.size();i++){
        const auto& h=mesh.holes[i];
        std::cout<<"hole "<<i<<" "<<hexDouble(h.x)<<" "<<hexDouble(h.y)<<"\n";
    }
    std::cout<<"regions "<<mesh.regions.size()<<"\n";
    for(size_t i=0;i<mesh.regions.size();i++){
        const auto& r=mesh.regions[i];
        std::cout<<"region "<<i<<" "<<hexDouble(r.x)<<" "<<hexDouble(r.y)<<" "
                 <<hexDouble(r.attrib)<<" "<<hexDouble(r.max_area)<<"\n";
    }
    std::cout<<"triangles "<<mesh.triangles.size()<<"\n";
    for(size_t i=0;i<mesh.triangles.size();i++){
        const auto& t=mesh.triangles[i];
        std::cout<<"triangle "<<i<<" "<<t.v[0]<<" "<<t.v[1]<<" "<<t.v[2]<<" "
                 <<t.neighbors[0]<<" "<<t.neighbors[1]<<" "<<t.neighbors[2]<<" "
                 <<hexDouble(t.region_attrib)<<" "<<hexDouble(t.region_max_area)<<" "
                 <<t.marker<<" "<<t.generation<<"\n";
    }
    std::cout<<"edges "<<mesh.edges.size()<<"\n";
    for(size_t i=0;i<mesh.edges.size();i++)
        std::cout<<"edge "<<i<<" "<<mesh.edges[i].first<<" "<<mesh.edges[i].second<<"\n";
    std::cout<<"edge_boundary "<<mesh.edge_boundary.size()<<"\n";
    for(size_t i=0;i<mesh.edge_boundary.size();i++)
        std::cout<<"edge_boundary "<<i<<" "<<(int)mesh.edge_boundary[i]<<"\n";
    std::cout<<"pbc_pairs "<<mesh.pbc_pairs.size()<<"\n";
    for(size_t i=0;i<mesh.pbc_pairs.size();i++){
        const auto& p=mesh.pbc_pairs[i];
        std::cout<<"pbc_pair "<<i<<" "<<p.node_a<<" "<<p.node_b<<" "<<p.type<<"\n";
    }
    std::cout<<"pbc_twin "<<mesh.pbc_twin.size()<<"\n";
    for(const auto& [node,twin]:mesh.pbc_twin)
        std::cout<<"pbc_twin "<<node<<" "<<twin<<"\n";
    std::cout<<"pbc_node_type "<<mesh.pbc_node_type.size()<<"\n";
    for(const auto& [node,type]:mesh.pbc_node_type)
        std::cout<<"pbc_node_type "<<node<<" "<<type<<"\n";
    std::cout<<"pbc_defs "<<mesh.pbc_defs.size()<<"\n";
    for(size_t i=0;i<mesh.pbc_defs.size();i++){
        const auto& p=mesh.pbc_defs[i];
        std::cout<<"pbc_def "<<i<<" "<<p.marker_a<<" "<<p.marker_b<<" "<<p.type<<"\n";
    }
    std::cout<<"age_defs "<<mesh.age_defs.size()<<"\n";
    for(size_t i=0;i<mesh.age_defs.size();i++){
        const auto& a=mesh.age_defs[i];
        std::cout<<"age "<<i<<" "<<hexName(a.name)<<" "<<a.format<<" "
                 <<hexDouble(a.innerAngle)<<" "<<hexDouble(a.outerAngle)<<" "
                 <<hexDouble(a.ri)<<" "<<hexDouble(a.ro)<<" "
                 <<hexDouble(a.totalArcLength)<<" "<<hexDouble(a.cx)<<" "
                 <<hexDouble(a.cy)<<" "<<a.n<<" "<<a.innerNodes.size()<<" "
                 <<a.outerNodes.size()<<"\n";
        for(size_t j=0;j<a.innerNodes.size();j++)
            std::cout<<"age_inner "<<i<<" "<<j<<" "<<a.innerNodes[j]<<"\n";
        for(size_t j=0;j<a.outerNodes.size();j++)
            std::cout<<"age_outer "<<i<<" "<<j<<" "<<a.outerNodes[j]<<"\n";
    }
}

static int runReader(const std::string& kind, const std::string& filename){
    std::ifstream probe;
    if(!openWithRetry(probe,filename,std::ios::in,true)){
        std::cout<<"status 2\n";
        return TANGLE_ERR_NO_FILE;
    }
    probe.close();

    Mesh mesh;
    Options opts;
    int nAttribs=0, nMarkers=0;
    bool ok=false;
    if(kind=="node"){
        ok=readNodeFile(filename,mesh.vertices,nAttribs,nMarkers);
    }else if(kind=="poly"){
        opts.pslg=true;
        ok=readPolyFile(filename,mesh,nAttribs);
    }else if(kind=="fem"){
        ok=readFemFile(filename,mesh.vertices,mesh.segments,mesh.holes,mesh.regions,opts,mesh.age_defs);
    }else{
        std::cout<<"status 1\n";
        return TANGLE_ERR_USAGE;
    }
    if(!ok){
        std::cout<<"status 3\n";
        return TANGLE_ERR_PARSE;
    }
    std::cout<<"status 0\n";
    dumpMesh(mesh,opts,nAttribs,nMarkers);
    return TANGLE_OK;
}

int main(int argc, char** argv){
    if(argc!=3){
        std::cout<<"status 1\n";
        return TANGLE_ERR_USAGE;
    }
    return runReader(argv[1],argv[2]);
}
