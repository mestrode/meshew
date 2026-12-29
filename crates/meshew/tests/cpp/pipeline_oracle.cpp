// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

#include <cinttypes>
#include <cstring>

#define main tangle_program_main
#include "tangle.cpp"
#undef main

#include "mesh_dump.h"

static bool parseBool(const std::string& value){
    return value == "1" || value == "true";
}

static void setOption(Options& opts, const std::string& arg){
    const size_t equal = arg.find('=');
    if(equal == std::string::npos) return;
    const std::string key = arg.substr(0,equal);
    const std::string value = arg.substr(equal+1);
    if(key=="pslg") opts.pslg=parseBool(value);
    else if(key=="no_poly_out") opts.no_poly_out=parseBool(value);
    else if(key=="dump_poly") opts.dump_poly=parseBool(value);
    else if(key=="jettison") opts.jettison=parseBool(value);
    else if(key=="quality") opts.quality=parseBool(value);
    else if(key=="min_angle") opts.min_angle=std::strtod(value.c_str(),nullptr);
    else if(key=="edges") opts.edges=parseBool(value);
    else if(key=="regions") opts.regions=parseBool(value);
    else if(key=="area_limit") opts.area_limit=parseBool(value);
    else if(key=="max_area") opts.max_area=std::strtod(value.c_str(),nullptr);
    else if(key=="zero_indexed") opts.zero_indexed=parseBool(value);
    else if(key=="quiet") opts.quiet=parseBool(value);
    else if(key=="suppress_iter") opts.suppress_iter=parseBool(value);
    else if(key=="no_holes") opts.no_holes=parseBool(value);
    else if(key=="no_steiner") opts.no_steiner=parseBool(value);
    else if(key=="neighbors") opts.neighbors=parseBool(value);
    else if(key=="stamp") opts.stamp=parseBool(value);
    else if(key=="clean_pslg") opts.clean_pslg=parseBool(value);
    else if(key=="clean_tol") opts.clean_tol=std::strtod(value.c_str(),nullptr);
    else if(key=="no_lfs_output") opts.no_lfs_output=parseBool(value);
    else if(key=="reorder") opts.reorder=parseBool(value);
    else if(key=="first_index") opts.first_index=std::strtol(value.c_str(),nullptr,10);
}

static int runStage(const std::string& stage, const std::string& filename,
                    int argc, char** argv){
    Mesh mesh;
    Options opts;
    int nAttribs=0, nMarkers=0;
    const std::string ext=std::filesystem::path(filename).extension().string();
    bool ok=false;
    if(ext==".node"){
        ok=readNodeFile(filename,mesh.vertices,nAttribs,nMarkers);
    }else if(ext==".poly"){
        opts.pslg=true;
        ok=readPolyFile(filename,mesh,nAttribs);
    }else if(ext==".fem"||ext==".fee"||ext==".feh"||ext==".fec"){
        ok=readFemFile(filename,mesh.vertices,mesh.segments,mesh.holes,mesh.regions,
                       opts,mesh.age_defs);
    }else{
        std::cout<<"status 1\n";
        return TANGLE_ERR_USAGE;
    }
    double insertX=0.0, insertY=0.0;
    int insertHint=-1, insertIndex=-1;
    bool insertXY=false;
    for(int i=3;i<argc;i++){
        const std::string arg=argv[i];
        if(arg.rfind("insert_x=",0)==0){ insertX=std::strtod(arg.substr(9).c_str(),nullptr); insertXY=true; }
        else if(arg.rfind("insert_y=",0)==0){ insertY=std::strtod(arg.substr(9).c_str(),nullptr); insertXY=true; }
        else if(arg.rfind("insert_hint=",0)==0) insertHint=std::strtol(arg.substr(12).c_str(),nullptr,10);
        else if(arg.rfind("insert_index=",0)==0) insertIndex=std::strtol(arg.substr(13).c_str(),nullptr,10);
        else setOption(opts,arg);
    }
    int status=ok?TANGLE_OK:TANGLE_ERR_PARSE;
    const int nInputVerts=(int)mesh.vertices.size();
    if(ok){
        if(stage=="delaunay"){
            buildDelaunay(mesh);
        }else if(stage=="clean"){
            cleanPSLG(mesh,opts.clean_tol,opts.quiet);
        }else if(stage=="constraints"){
            buildDelaunay(mesh);
            mesh.rebuildAdjacency();
            status=enforceConstraints(mesh,opts.quiet);
        }else if(stage=="regions"){
            buildDelaunay(mesh);
            mesh.rebuildAdjacency();
            enforceConstraints(mesh,opts.quiet);
            if(opts.pslg) removeHoles(mesh,opts);
            buildPbcTwinFromCDT(mesh);
            assignRegions(mesh,opts);
        }else if(stage=="pbc"){
            buildDelaunay(mesh);
            mesh.rebuildAdjacency();
            if(opts.pslg){
                enforceConstraints(mesh,opts.quiet);
                removeHoles(mesh,opts);
            }
            buildPbcTwinFromCDT(mesh);
        }else if(stage=="refine"){
            buildDelaunay(mesh);
            mesh.rebuildAdjacency();
            if(opts.pslg){
                enforceConstraints(mesh,opts.quiet);
                removeHoles(mesh,opts);
            }
            buildPbcTwinFromCDT(mesh);
            if(opts.regions || opts.area_limit) assignRegions(mesh,opts);
            status=refineQuality(mesh,opts,nInputVerts)?TANGLE_OK:TANGLE_ERR_MESH;
        }else if(stage=="edges"){
            buildDelaunay(mesh);
            mesh.rebuildAdjacency();
            extractEdges(mesh);
        }else if(stage=="insertion"){
            buildDelaunay(mesh);
            mesh.rebuildAdjacency();
            EdgeSet segEdges;
            for(auto& s:mesh.segments) segEdges.insert(edgeKey(s.v0,s.v1));
            Point np;
            if(insertIndex>=0){
                np=mesh.vertices[insertIndex];
            }else{
                if(!insertXY && !mesh.segments.empty()){
                    const auto& s=mesh.segments[0];
                    insertX=(mesh.vertices[s.v0].x+mesh.vertices[s.v1].x)/2;
                    insertY=(mesh.vertices[s.v0].y+mesh.vertices[s.v1].y)/2;
                }
                np={insertX,insertY,(int)mesh.vertices.size(),0,{}};
            }
            std::vector<int> affected;
            status=insertPointLawson(mesh,np,insertHint,segEdges,affected);
        }else if(stage=="metric"){
            buildDelaunay(mesh);
            if(opts.regions || opts.area_limit) assignRegions(mesh,opts);
        }else if(stage=="pipeline"){
            status=runMeshPipeline(mesh,opts);
        }else{
            status=TANGLE_ERR_USAGE;
        }
    }
    std::cout<<"status "<<status<<"\n";
    // The composed-pipeline dump carries no eps line (ADR 0012).
    if(stage!="pipeline") std::cout<<"eps "<<hexDouble(EPS)<<"\n";
    dumpMesh(mesh,opts,nAttribs,nMarkers);
    if(ok && stage=="metric"){
        for(int i=0;i<(int)mesh.triangles.size();i++){
            if(mesh.triangles[i].v[0]<0) continue;
            auto m=triMetric(mesh,i,opts.min_angle,opts.max_area,opts.area_limit);
            std::cout<<"metric "<<i<<" "<<hexDouble(m.metric)<<" "<<m.angViol<<" "<<m.areaViol
                     <<" "<<hexDouble(m.area)<<" "<<hexDouble(m.effectiveMaxArea)
                     <<" "<<hexDouble(m.la2)<<" "<<hexDouble(m.lb2)<<" "<<hexDouble(m.lc2)
                     <<" "<<hexDouble(m.cross)<<"\n";
        }
    }
    return status;
}

struct SortItem {
    int key;
    int id;
};

static bool sortItemLess(const SortItem& a, const SortItem& b){
    return a.key<b.key;
}

static uint32_t nextSortRandom(uint32_t& state){
    state=state*1664525u+1013904223u;
    return state;
}

static std::vector<SortItem> makeSortItems(int n, int pattern){
    std::vector<SortItem> values;
    values.reserve(n);
    uint32_t state=0x6d2b79f5u^(uint32_t)(n*131+pattern*17);
    for(int i=0;i<n;i++){
        uint32_t r=nextSortRandom(state);
        int key=0;
        switch(pattern){
            case 0: key=0; break;
            case 1: key=(int)(r&1u); break;
            case 2: key=(int)(r%7u); break;
            case 3: key=(int)(r%17u); break;
            case 4: key=i; break;
            case 5: key=n-i; break;
            case 6: key=i<n/2?i:n-i; break;
            default: key=(int)((r>>16)%5u)-2; break;
        }
        values.push_back({key,i});
    }
    return values;
}

static void printSortIds(const char* kind, int pattern, int n,
                         const std::vector<SortItem>& values){
    std::cout<<"case "<<kind<<" "<<pattern<<" "<<n<<"\n";
    for(int i=0;i<n;i++){
        if(i) std::cout<<" ";
        std::cout<<values[i].id;
    }
    std::cout<<"\n";
}

static void runSortOracle(){
    const int lengths[]={0,1,2,3,15,16,17,31,32,33,63,64,65,127,128,129,
                         255,256,257,511,512,513,1024};
    for(int n:lengths){
        for(int pattern=0;pattern<8;pattern++){
            auto values=makeSortItems(n,pattern);
            std::sort(values.begin(),values.end(),sortItemLess);
            printSortIds("sort",pattern,n,values);
            values=makeSortItems(n,pattern);
            std::make_heap(values.begin(),values.end(),sortItemLess);
            std::sort_heap(values.begin(),values.end(),sortItemLess);
            printSortIds("heap",pattern,n,values);
        }
    }
}

int main(int argc, char** argv){
    if(argc>=2 && std::string(argv[1])=="sort"){
        runSortOracle();
        return TANGLE_OK;
    }
    if(argc<3){
        std::cout<<"status 1\n";
        return TANGLE_ERR_USAGE;
    }
    return runStage(argv[1],argv[2],argc,argv);
}
