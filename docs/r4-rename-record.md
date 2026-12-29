# R4 rename record

Complete inventory of every identifier renamed in rung R4 (issue #36),
old name -> new name -> module, generated from the authoritative rustc
lint inventory (616 `non_snake_case`/`non_camel_case_types` findings on
main de755d9, obtained with `--force-warn` over the unchanged tree).
The naming policy and its deliberate exceptions are recorded in ADR 0009.

Rules applied:

- Functions, methods, variables and fields: snake_case, exactly the rustc
  lint suggestion (mechanical, no judgment calls except the free names below).
- Types and enum variants: upper camel case (`float256` -> `Float256`,
  `u256` -> `U256`, `TANGLE_ERR_NO_FILE` -> `TangleErrNoFile`).
- Constants: verified already SCREAMING_SNAKE_CASE (`non_upper_case_globals`
  is clean on main); no constant renames.
- Free names beyond the mechanical conversion (ADR 0009): `iPrefix` ->
  `starts_with_ignore_ascii_case`, `buildV2T` -> `build_v2t`, the
  collision-avoiding local `H` -> `bg` in the refine.rs seed loop (an `h`
  already exists in the same scope), and the `orient2d_xy` edge-vector
  locals `Ax`/`Ay`/`Bx`/`By` -> `ab_x`/`ab_y`/`ac_x`/`ac_y` (the
  mechanical names are the parameters, which the body reads again).
- All user-visible strings (usage text, "Error:" reason texts, warnings,
  summaries) are byte-identical; only identifiers change.
- String literals were masked during the mechanical sweep, so test-only
  string literals kept the pre-R4 names (panic messages such as
  `"runMeshPipeline must succeed"`). A follow-up commit on the same branch
  aligned those test-only panic messages and one comment quote with the
  renamed API; user-visible strings were never touched. Two masked literals
  deliberately keep their camelCase because they are not API names: the
  golden-file dump labels `nAttribs`/`nMarkers` (pinned by
  tests/golden/a3 and a4 expectations) and the C++ oracle dump column name
  `inCircle` (tests/cpp/pred_test.cpp output format).

## Crate meshew-io

### meshew-io::fem_reader

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `ageRingProblem` | `age_ring_problem` | pub |
| `angleSort` | `angle_sort` | private |
| `cppLround` | `cpp_lround` | private |
| `iPrefix` | `starts_with_ignore_ascii_case` | pub |
| `parseDouble` | `parse_double` | private |
| `parseInt` | `parse_int` | private |
| `parseNums` | `parse_nums` | pub |
| `percent1eRoundTrip` | `percent1e_round_trip` | private |
| `readFemFile` | `read_fem_file` | pub |
| `ringMut` | `ring_mut` | private |
| `setLfs` | `set_lfs` | private |
| `streamCursor` | `stream_cursor` | private |
| `stripKey` | `strip_key` | pub |

**Struct fields**

| Old | New | Visibility |
| --- | --- | --- |
| `arcIndices` | `arc_indices` | private |
| `arcLength` | `arc_length` | private |
| `bdryIdx` | `bdry_idx` | private |
| `innerAngle` | `inner_angle` | private |
| `maxSideLength` | `max_side_length` | private |
| `outerAngle` | `outer_angle` | private |
| `totalArcElements` | `total_arc_elements` | private |
| `totalArcLength` | `total_arc_length` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `ageArcIndices` | `age_arc_indices` | private |
| `ageDefs` | `age_defs` | private |
| `ageInfoMap` | `age_info_map` | private |
| `altMaxSideLength` | `alt_max_side_length` | private |
| `angA` | `ang_a` | private |
| `angB` | `ang_b` | private |
| `arcChordOverride` | `arc_chord_override` | private |
| `bdryIdx` | `bdry_idx` | private |
| `bdryProps` | `bdry_props` | private |
| `blockType` | `block_type` | private |
| `circIdx` | `circ_idx` | private |
| `cosD` | `cos_d` | private |
| `defaultArea` | `default_area` | private |
| `diagLen` | `diag_len` | private |
| `dL` | `d_l` | private |
| `doSmartMesh` | `do_smart_mesh` | private |
| `extRegionIndices` | `ext_region_indices` | private |
| `extRi` | `ext_ri` | private |
| `extRo` | `ext_ro` | private |
| `femArcRange` | `fem_arc_range` | private |
| `femSegRange` | `fem_seg_range` | private |
| `femSegs` | `fem_segs` | private |
| `firstSeg` | `first_seg` | private |
| `FMT_ANTIPERIOD_AGE` | `fmt_antiperiod_age` | private |
| `FMT_ANTIPERIODIC` | `fmt_antiperiodic` | private |
| `FMT_PERIODIC` | `fmt_periodic` | private |
| `FMT_PERIODIC_AGE` | `fmt_periodic_age` | private |
| `hasConductors` | `has_conductors` | private |
| `innerSpan` | `inner_span` | private |
| `isAGE` | `is_age` | private |
| `isExt` | `is_ext` | private |
| `isHeat` | `is_heat` | private |
| `isMagnetics` | `is_magnetics` | private |
| `isOuter` | `is_outer` | private |
| `magDir` | `mag_dir` | private |
| `maxN` | `max_n` | pub |
| `maxX` | `max_x` | private |
| `maxY` | `max_y` | private |
| `midR` | `mid_r` | private |
| `minAngle` | `min_angle` | private |
| `minX` | `min_x` | private |
| `minY` | `min_y` | private |
| `myMaxSideLength` | `my_max_side_length` | private |
| `nBdryProps` | `n_bdry_props` | private |
| `nChords` | `n_chords` | private |
| `newIdx` | `new_idx` | private |
| `outerSpan` | `outer_span` | private |
| `pbcFemArcs` | `pbc_fem_arcs` | private |
| `pbcFemSegs` | `pbc_fem_segs` | private |
| `perArcs` | `per_arcs` | private |
| `prevIdx` | `prev_idx` | private |
| `ptLfs` | `pt_lfs` | private |
| `segLfs` | `seg_lfs` | private |
| `sinD` | `sin_d` | private |
| `totalLen` | `total_len` | private |

### meshew-io::file_io

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `fileExists` | `file_exists` | pub |
| `fsPath` | `fs_path` | pub |
| `openWithRetry` | `open_with_retry` | pub |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `mustExist` | `must_exist` | pub |

### meshew-io::geometry

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `edgeKey` | `edge_key` | pub |

**Methods**

| Old | New | Visibility |
| --- | --- | --- |
| `hasEdge` | `has_edge` | pub |
| `rebuildAdjacency` | `rebuild_adjacency` | pub |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `edgeToTriEdge` | `edge_to_tri_edge` | private |

### meshew-io::mesh

**Enum variants**

| Old | New | Visibility |
| --- | --- | --- |
| `TANGLE_ERR_MESH` | `TangleErrMesh` | private |
| `TANGLE_ERR_NO_FILE` | `TangleErrNoFile` | private |
| `TANGLE_ERR_OPTION` | `TangleErrOption` | private |
| `TANGLE_ERR_PARSE` | `TangleErrParse` | private |
| `TANGLE_ERR_USAGE` | `TangleErrUsage` | private |
| `TANGLE_OK` | `TangleOk` | private |

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `cppIntCast` | `cpp_int_cast` | pub |
| `cppMax` | `cpp_max` | pub |
| `cppMin` | `cpp_min` | pub |
| `reportError` | `report_error` | pub |

**Struct fields**

| Old | New | Visibility |
| --- | --- | --- |
| `innerAngle` | `inner_angle` | pub |
| `innerNodes` | `inner_nodes` | pub |
| `outerAngle` | `outer_angle` | pub |
| `outerNodes` | `outer_nodes` | pub |
| `totalArcLength` | `total_arc_length` | pub |

### meshew-io::number_format

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `appendDefaultfloat` | `append_defaultfloat` | pub |
| `appendG17` | `append_g17` | pub |
| `appendInt` | `append_int` | pub |
| `appendSpecial` | `append_special` | private |
| `compareDistance` | `compare_distance` | private |
| `considerDecimal` | `consider_decimal` | private |
| `decimalDistance` | `decimal_distance` | private |
| `decrementDecimal` | `decrement_decimal` | private |
| `fixedFromParts` | `fixed_from_parts` | private |
| `flushIfBig` | `flush_if_big` | pub |
| `generateAtPrecision` | `generate_at_precision` | private |
| `incrementDecimal` | `increment_decimal` | private |
| `normalizeDecimal` | `normalize_decimal` | private |
| `scientificFromParts` | `scientific_from_parts` | private |
| `scientificParts` | `scientific_parts` | private |
| `selectShortest` | `select_shortest` | private |
| `targetDecimal` | `target_decimal` | private |

**Methods**

| Old | New | Visibility |
| --- | --- | --- |
| `addSmall` | `add_small` | private |
| `fromDecimal` | `from_decimal` | private |
| `fromU64` | `from_u64` | private |
| `isZero` | `is_zero` | private |
| `mulPow10` | `mul_pow10` | private |
| `mulSmall` | `mul_small` | private |
| `mulU64` | `mul_u64` | private |
| `shlBits` | `shl_bits` | private |

**Struct fields**

| Old | New | Visibility |
| --- | --- | --- |
| `decimalExponent` | `decimal_exponent` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `bestLen` | `best_len` | private |
| `bitShift` | `bit_shift` | private |
| `candidateCoefficient` | `candidate_coefficient` | private |
| `candidateEven` | `candidate_even` | private |
| `candidateScaled` | `candidate_scaled` | private |
| `commonExponent` | `common_exponent` | private |
| `decimalExponent` | `decimal_exponent` | private |
| `initialExponent` | `initial_exponent` | private |
| `integerDigits` | `integer_digits` | private |
| `leftScaled` | `left_scaled` | private |
| `rightScaled` | `right_scaled` | private |
| `selectedDistance` | `selected_distance` | private |
| `selectedEven` | `selected_even` | private |
| `targetBits` | `target_bits` | private |
| `targetExponent` | `target_exponent` | private |
| `targetScaled` | `target_scaled` | private |
| `useScientific` | `use_scientific` | private |
| `wordShift` | `word_shift` | private |

### meshew-io::poly_reader

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `isStrtolSpace` | `is_strtol_space` | private |
| `readNodeFile` | `read_node_file` | pub |
| `readPolyFile` | `read_poly_file` | pub |
| `strtolPrefix` | `strtol_prefix` | private |

**Methods**

| Old | New | Visibility |
| --- | --- | --- |
| `lineDouble` | `line_double` | private |
| `nextDouble` | `next_double` | private |
| `nextInt` | `next_int` | private |
| `skipComments` | `skip_comments` | private |
| `skipToEol` | `skip_to_eol` | private |
| `skipWs` | `skip_ws` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `arcFirst` | `arc_first` | private |
| `arcHasMarkers` | `arc_has_markers` | private |
| `arcIdx` | `arc_idx` | private |
| `arcLfs` | `arc_lfs` | private |
| `cosD` | `cos_d` | private |
| `firstVertIdx` | `first_vert_idx` | private |
| `markerA` | `marker_a` | private |
| `markerB` | `marker_b` | private |
| `maxSegAngle` | `max_seg_angle` | private |
| `nArcs` | `n_arcs` | private |
| `nAttribs` | `n_attribs` | private |
| `newIdx` | `new_idx` | private |
| `nMarkers` | `n_markers` | private |
| `nodeFile` | `node_file` | private |
| `nPBCs` | `n_pbcs` | private |
| `nPlainSegs` | `n_plain_segs` | private |
| `polyArcs` | `poly_arcs` | private |
| `prevIdx` | `prev_idx` | private |
| `sinD` | `sin_d` | private |

### meshew-io::strtod

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `hexFloat` | `hex_float` | private |
| `hexValue` | `hex_value` | private |
| `isSpace` | `is_space` | private |
| `matchesWord` | `matches_word` | private |
| `nanPayload` | `nan_payload` | private |
| `parseDecimal` | `parse_decimal` | private |
| `parseExponent` | `parse_exponent` | private |
| `parseHex` | `parse_hex` | private |
| `roundRight` | `round_right` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `binaryExponent` | `binary_exponent` | private |
| `bitIndex` | `bit_index` | private |
| `digitIndex` | `digit_index` | private |
| `digitStart` | `digit_start` | private |
| `exponentPos` | `exponent_pos` | private |
| `firstDigit` | `first_digit` | private |
| `highestBit` | `highest_bit` | private |
| `integerDigits` | `integer_digits` | private |
| `lowerBits` | `lower_bits` | private |
| `lowerMask` | `lower_mask` | private |
| `mantissaEnd` | `mantissa_end` | private |
| `roundBit` | `round_bit` | private |

### meshew-io::writers

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `writeEdgeFile` | `write_edge_file` | pub |
| `writeEleFile` | `write_ele_file` | pub |
| `writeNeighFile` | `write_neigh_file` | pub |
| `writeNodeFile` | `write_node_file` | pub |
| `writePbcFile` | `write_pbc_file` | pub |
| `writePolyFile` | `write_poly_file` | pub |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `cosI` | `cos_i` | private |
| `cosO` | `cos_o` | private |
| `dL` | `d_l` | private |
| `edgeCount` | `edge_count` | private |
| `hasAttrib` | `has_attrib` | pub |
| `hasLfs` | `has_lfs` | private |
| `hasMarkers` | `has_markers` | private |
| `hasSegLfs` | `has_seg_lfs` | private |
| `haveFlags` | `have_flags` | private |
| `innerNode` | `inner_node` | private |
| `innerRing` | `inner_ring` | private |
| `iRotDeg` | `i_rot_deg` | private |
| `iRotRad` | `i_rot_rad` | private |
| `isBoundary` | `is_boundary` | private |
| `nAgeOut` | `n_age_out` | private |
| `nAttribs` | `n_attribs` | private |
| `oRotDeg` | `o_rot_deg` | private |
| `oRotRad` | `o_rot_rad` | private |
| `outerNode` | `outer_node` | private |
| `outerRing` | `outer_ring` | private |
| `segMarker` | `seg_marker` | private |
| `sinI` | `sin_i` | private |
| `sinO` | `sin_o` | private |


## Crate meshew

### meshew::clean

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `cleanPSLG` | `clean_pslg` | pub |

### meshew::constraints

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `buildV2T` | `build_v2t` | private |
| `earClip` | `ear_clip` | private |
| `enforceConstraints` | `enforce_constraints` | pub |
| `lowerBound` | `lower_bound` | private |
| `segsCross` | `segs_cross` | private |
| `upperBound` | `upper_bound` | private |
| `v2tAddCurrent` | `v2t_add_current` | private |
| `v2tDrop` | `v2t_drop` | private |

**Struct fields**

| Old | New | Visibility |
| --- | --- | --- |
| `outerTri` | `outer_tri` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `adjMap` | `adj_map` | private |
| `anyFixed` | `any_fixed` | private |
| `bestIdx` | `best_idx` | private |
| `bestTurn` | `best_turn` | private |
| `bndEdges` | `bnd_edges` | private |
| `chainOK` | `chain_ok` | private |
| `crossedSet` | `crossed_set` | private |
| `crossedVec` | `crossed_vec` | private |
| `curV` | `cur_v` | private |
| `edgeMap2` | `edge_map2` | private |
| `EPS2len2` | `eps2len2` | private |
| `flipPasses` | `flip_passes` | private |
| `hasSv` | `has_sv` | private |
| `inAngle` | `in_angle` | private |
| `inDx` | `in_dx` | private |
| `inDy` | `in_dy` | private |
| `N_aq` | `n_aq` | private |
| `N_bp` | `n_bp` | private |
| `N_pa` | `n_pa` | private |
| `N_qb` | `n_qb` | private |
| `newSegs` | `new_segs` | private |
| `newTris` | `new_tris` | private |
| `oldCrossedV2` | `old_crossed_v2` | private |
| `oldV` | `old_v` | private |
| `onPoly` | `on_poly` | private |
| `onSeg` | `on_seg` | private |
| `outAngle` | `out_angle` | private |
| `oVnb` | `o_vnb` | private |
| `oVti` | `o_vti` | private |
| `prevV` | `prev_v` | private |
| `segSet` | `seg_set` | private |
| `startV` | `start_v` | private |
| `suIdx` | `su_idx` | private |
| `suTris` | `su_tris` | private |
| `svIdx` | `sv_idx` | private |
| `totalNew` | `total_new` | private |
| `totalOld` | `total_old` | private |
| `usedEdges` | `used_edges` | private |

### meshew::cpp_sort

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `adjustHeap` | `adjust_heap` | private |
| `cppHeapSortBy` | `cpp_heap_sort_by` | pub |
| `cppSortBy` | `cpp_sort_by` | pub |
| `finalInsertionSort` | `final_insertion_sort` | private |
| `heapFallback` | `heap_fallback` | private |
| `insertionSort` | `insertion_sort` | private |
| `introsortLoop` | `introsort_loop` | private |
| `makeHeap` | `make_heap` | private |
| `moveMedianToFirst` | `move_median_to_first` | private |
| `popHeap` | `pop_heap` | private |
| `pushHeap` | `push_heap` | private |
| `sortHeap` | `sort_heap` | private |
| `unguardedInsertionSort` | `unguarded_insertion_sort` | private |
| `unguardedLinearInsert` | `unguarded_linear_insert` | private |
| `unguardedPartition` | `unguarded_partition` | private |
| `unguardedPartitionPivot` | `unguarded_partition_pivot` | private |

### meshew::delaunay

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `buildDelaunay` | `build_delaunay` | pub |
| `deadTriangle` | `dead_triangle` | private |

**Struct fields**

| Old | New | Visibility |
| --- | --- | --- |
| `outerLocalEdge` | `outer_local_edge` | private |
| `outerTri` | `outer_tri` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `badEpoch` | `bad_epoch` | private |
| `badSet` | `bad_set` | private |
| `bboxDiag` | `bbox_diag` | private |
| `containTri` | `contain_tri` | private |
| `inMesh` | `in_mesh` | private |
| `lastTri` | `last_tri` | private |
| `maxX` | `max_x` | private |
| `maxY` | `max_y` | private |
| `minX` | `min_x` | private |
| `minY` | `min_y` | private |
| `negEdge` | `neg_edge` | private |
| `newTris` | `new_tris` | private |
| `nNew` | `n_new` | private |
| `orphanEpoch` | `orphan_epoch` | private |
| `orphanVisitEpoch` | `orphan_visit_epoch` | private |
| `pidxEdges` | `pidx_edges` | private |
| `pidxFan` | `pidx_fan` | private |
| `skippedPts` | `skipped_pts` | private |
| `startTri` | `start_tri` | private |
| `tooClose` | `too_close` | private |
| `visitEpoch` | `visit_epoch` | private |

### meshew::float256

**Types**

| Old | New | Visibility |
| --- | --- | --- |
| `float256` | `Float256` | pub |
| `u256` | `U256` | private |

### meshew::geometry

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `cppClamp` | `cpp_clamp` | private |
| `locateTriangle` | `locate_triangle` | pub |
| `minAngle` | `min_angle` | private |
| `triArea` | `tri_area` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `cosA` | `cos_a` | private |
| `cosB` | `cos_b` | private |
| `cosC` | `cos_c` | private |

### meshew::insertion

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `assignedTriangle` | `assigned_triangle` | private |
| `insertPointLawson` | `insert_point_lawson` | pub |
| `triCCW` | `tri_ccw` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `constrainedEdges` | `constrained_edges` | private |
| `flipBuf` | `flip_buf` | private |
| `flipStack` | `flip_stack` | private |
| `flipStackLocal` | `flip_stack_local` | private |
| `hintTri` | `hint_tri` | private |
| `minDist2` | `min_dist2` | private |
| `negEdge` | `neg_edge` | private |
| `onEdge` | `on_edge` | private |
| `rejR2` | `rej_r2` | private |

### meshew::metric

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `triMetric` | `tri_metric` | pub |

**Struct fields**

| Old | New | Visibility |
| --- | --- | --- |
| `angViol` | `ang_viol` | pub |
| `areaViol` | `area_viol` | pub |
| `effectiveMaxArea` | `effective_max_area` | pub |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `angViol` | `ang_viol` | private |
| `areaViol` | `area_viol` | private |
| `cosMinAng` | `cos_min_ang` | private |
| `effectiveMaxArea` | `effective_max_area` | private |
| `globalMaxA` | `global_max_a` | private |
| `lfsArea` | `lfs_area` | private |
| `maxCosRatio` | `max_cos_ratio` | private |
| `minAng` | `min_ang` | private |
| `useRegionArea` | `use_region_area` | private |

### meshew::pbc

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `buildDirectedChain` | `build_directed_chain` | private |
| `buildPbcTwinFromCDT` | `build_pbc_twin_from_cdt` | pub |
| `extractEdges` | `extract_edges` | pub |

**Struct fields**

| Old | New | Visibility |
| --- | --- | --- |
| `pbcType` | `pbc_type` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `bdryPairs` | `bdry_pairs` | private |
| `bestJ` | `best_j` | private |
| `bestTri` | `best_tri` | private |
| `constraintFound` | `constraint_found` | private |
| `crossMarkers` | `cross_markers` | private |
| `curNode` | `cur_node` | private |
| `fromV0` | `from_v0` | private |
| `hasPbc` | `has_pbc` | private |
| `needReverse` | `need_reverse` | private |
| `pbcBoundaries` | `pbc_boundaries` | private |
| `pbcEdgeSeg` | `pbc_edge_seg` | private |
| `pbcType` | `pbc_type` | private |
| `segIndices` | `seg_indices` | private |
| `segsA` | `segs_a` | private |
| `segsB` | `segs_b` | private |
| `startNode` | `start_node` | private |

### meshew::pipeline

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `buildOutputPairs` | `build_output_pairs` | private |
| `compactTriangles` | `compact_triangles` | private |
| `jettisonUnused` | `jettison_unused` | private |
| `reorderRcm` | `reorder_rcm` | private |
| `runMeshPipeline` | `run_mesh_pipeline` | pub |
| `splitUnenforcedSegments` | `split_unenforced_segments` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `_splitRound` | `_split_round` | private |
| `cleanTol` | `clean_tol` | private |
| `fullRebuild` | `full_rebuild` | private |
| `insAffected` | `ins_affected` | private |
| `maxScore` | `max_score` | private |
| `maxX` | `max_x` | private |
| `maxY` | `max_y` | private |
| `midIdx` | `mid_idx` | private |
| `minX` | `min_x` | private |
| `minY` | `min_y` | private |
| `newPts` | `new_pts` | private |
| `nInputVerts` | `n_input_verts` | private |
| `regionAreas` | `region_areas` | private |
| `segEdges` | `seg_edges` | private |
| `segRemap` | `seg_remap` | private |
| `shiftX` | `shift_x` | private |
| `shiftY` | `shift_y` | private |
| `startNode` | `start_node` | private |
| `toSplit` | `to_split` | private |
| `totalEdges` | `total_edges` | private |

### meshew::predicates

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `inCircle` | `in_circle` | pub |

**Local variables and parameters**

The edge-vector locals of the three predicates rename per function, because
the mechanical suggestion collides in one of them (ADR 0009, collision rule):

- `orient2d_xy` (free names): the mechanical `ax`/`ay`/`bx`/`by` are the
  parameter names, which the body reads again after the locals bind, so the
  locals take the edge-vector names instead:

| Old | New | Visibility |
| --- | --- | --- |
| `Ax` | `ab_x` | private |
| `Ay` | `ab_y` | private |
| `Bx` | `ac_x` | private |
| `By` | `ac_y` | private |
| `fAx` | `f_ab_x` | private |
| `fAy` | `f_ab_y` | private |
| `fBx` | `f_ac_x` | private |
| `fBy` | `f_ac_y` | private |

- `orient2d` and `inCircle` (mechanical, no collision; the parameters are
  the points `a`/`b`/`c`/`d`):

| Old | New | Visibility |
| --- | --- | --- |
| `Ax` | `ax` | private |
| `Ay` | `ay` | private |
| `Bs` | `bs` | private |
| `Bx` | `bx` | private |
| `By` | `by` | private |
| `Cs` | `cs` | private |
| `Cx` | `cx` | private |
| `Cy` | `cy` | private |
| `fAx` | `f_ax` | private |
| `fAy` | `f_ay` | private |
| `fBx` | `f_bx` | private |
| `fBy` | `f_by` | private |
| `M` | `m` | private |

### meshew::refine

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `distToSeg` | `dist_to_seg` | private |
| `headRef` | `head_ref` | private |
| `prioKey` | `prio_key` | private |
| `refineQuality` | `refine_quality` | pub |

**Methods**

| Old | New | Visibility |
| --- | --- | --- |
| `bucketOf` | `bucket_of` | private |
| `findEncroached` | `find_encroached` | private |
| `gridAddSeg` | `grid_add_seg` | private |
| `gridRemoveSeg` | `grid_remove_seg` | private |
| `hintNear` | `hint_near` | private |
| `noteTris` | `note_tris` | private |
| `rebuildLevels` | `rebuild_levels` | private |
| `splitFraction` | `split_fraction` | private |
| `splitSegment` | `split_segment` | private |
| `splitSegmentCore` | `split_segment_core` | private |
| `updateSegBounds` | `update_seg_bounds` | private |
| `walkBlocked` | `walk_blocked` | private |

**Struct fields**

| Old | New | Visibility |
| --- | --- | --- |
| `activeLevels` | `active_levels` | private |
| `acuteApices` | `acute_apices` | private |
| `constrainedEdges` | `constrained_edges` | private |
| `cosMinAng` | `cos_min_ang` | private |
| `curB` | `cur_b` | private |
| `edgeToSeg` | `edge_to_seg` | private |
| `globalMaxA` | `global_max_a` | private |
| `maxSteiner` | `max_steiner` | private |
| `minAng` | `min_ang` | private |
| `nInputVerts` | `n_input_verts` | private |
| `nQ` | `n_q` | private |
| `qXmax` | `q_xmax` | private |
| `qYmax` | `q_ymax` | private |
| `segAdj` | `seg_adj` | private |
| `segBounds` | `seg_bounds` | private |
| `segCell` | `seg_cell` | private |
| `segLev` | `seg_lev` | private |
| `segNext` | `seg_next` | private |
| `segPrev` | `seg_prev` | private |
| `segSide` | `seg_side` | private |
| `shellApex` | `shell_apex` | private |
| `steinerCount` | `steiner_count` | private |
| `useRegionArea` | `use_region_area` | private |
| `vertTri` | `vert_tri` | private |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `A` | `a` | private |
| `angViol` | `ang_viol` | private |
| `areaViol` | `area_viol` | private |
| `B` | `b` | private |
| `badIdx` | `bad_idx` | private |
| `badInSeg` | `bad_in_seg` | private |
| `bbDiag` | `bb_diag` | private |
| `bestD` | `best_d` | private |
| `bgEst` | `bg_est` | private |
| `bgSize` | `bg_size` | private |
| `constrainedEdges` | `constrained_edges` | private |
| `cosA` | `cos_a` | private |
| `cosA0` | `cos_a0` | private |
| `cosA1` | `cos_a1` | private |
| `cosA2` | `cos_a2` | private |
| `cosB` | `cos_b` | private |
| `cosMax` | `cos_max` | private |
| `cosMinAng` | `cos_min_ang` | private |
| `cosMinAngle` | `cos_min_angle` | private |
| `D` | `d` | private |
| `dbgEncroach` | `dbg_encroach` | private |
| `dbgFail` | `dbg_fail` | private |
| `dbgInsert` | `dbg_insert` | private |
| `dbgSkip` | `dbg_skip` | private |
| `dFar` | `d_far` | private |
| `Dmag` | `dmag` | private |
| `dNear` | `d_near` | private |
| `edgeTri` | `edge_tri` | private |
| `encSeg` | `enc_seg` | private |
| `estBackground` | `est_background` | private |
| `estCap` | `est_cap` | private |
| `estGaps` | `est_gaps` | private |
| `estSeeds` | `est_seeds` | private |
| `estSegLfs` | `est_seg_lfs` | private |
| `estTotalTris` | `est_total_tris` | private |
| `exitEdge` | `exit_edge` | private |
| `flipBuf` | `flip_buf` | private |
| `globalMaxA` | `global_max_a` | private |
| `guardDist2` | `guard_dist2` | private |
| `H` | `h` | private |
| `hintTri` | `hint_tri` | private |
| `incR` | `inc_r` | private |
| `initialSegs` | `initial_segs` | private |
| `isBad` | `is_bad` | private |
| `L` | `l` | private |
| `L2seg` | `l2seg` | private |
| `Ldx` | `ldx` | private |
| `Ldy` | `ldy` | private |
| `logR` | `log_r` | private |
| `medR` | `med_r` | private |
| `midIdx` | `mid_idx` | private |
| `midLfs` | `mid_lfs` | private |
| `minAng` | `min_ang` | private |
| `minEdge2` | `min_edge2` | private |
| `minV` | `min_v` | private |
| `nBadCDT` | `n_bad_cdt` | private |
| `nCDT` | `n_cdt` | private |
| `newPt` | `new_pt` | private |
| `newSi` | `new_si` | private |
| `nInputVerts` | `n_input_verts` | private |
| `nSeeds` | `n_seeds` | private |
| `oldHead` | `old_head` | private |
| `outAffected` | `out_affected` | private |
| `P` | `p` | private |
| `partnerAffected` | `partner_affected` | private |
| `partnerHint` | `partner_hint` | private |
| `partnerMid` | `partner_mid` | private |
| `partnerSi` | `partner_si` | private |
| `Pe` | `pe` | private |
| `Pf` | `pf` | private |
| `piOverAlpha` | `pi_over_alpha` | private |
| `Pn` | `pn` | private |
| `pNewSi` | `p_new_si` | private |
| `R` | `r` | private |
| `R2` | `r2` | private |
| `seedContrib` | `seed_contrib` | private |
| `segAff` | `seg_aff` | private |
| `segCount` | `seg_count` | private |
| `segNb` | `seg_nb` | private |
| `segSet` | `seg_set` | private |
| `startTri` | `start_tri` | private |
| `stoppedShort` | `stopped_short` | private |
| `tFrac` | `t_frac` | private |
| `toCheck` | `to_check` | private |
| `totalArea` | `total_area` | private |
| `tUsed` | `t_used` | private |
| `useRegionArea` | `use_region_area` | private |
| `vertexCount` | `vertex_count` | private |
| `vertSegs` | `vert_segs` | private |
| `X` | `x` | private |
| `Y` | `y` | private |

### meshew::regions

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `assignRegions` | `assign_regions` | pub |
| `removeHoles` | `remove_holes` | pub |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `seedTri` | `seed_tri` | private |
| `segEdges` | `seg_edges` | private |


## Crate meshew-cli

### meshew-cli::lib

**Functions**

| Old | New | Visibility |
| --- | --- | --- |
| `parseOptions` | `parse_options` | pub |
| `platformMain` | `platform_main` | pub |
| `printUsage` | `print_usage` | pub |
| `stodOrAbort` | `stod_or_abort` | private |
| `tangleMain` | `tangle_main` | pub |

**Local variables and parameters**

| Old | New | Visibility |
| --- | --- | --- |
| `inputFile` | `input_file` | private |
| `isFem` | `is_fem` | private |
| `nAttribs` | `n_attribs` | private |
| `nMarkers` | `n_markers` | private |
| `outBase` | `out_base` | private |
| `segEdges` | `seg_edges` | private |
| `stampEdges` | `stamp_edges` | private |
| `stampFile` | `stamp_file` | private |
| `switchStr` | `switch_str` | pub |
| `tryExt` | `try_ext` | private |

