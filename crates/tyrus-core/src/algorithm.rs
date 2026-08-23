//! Type definitions and target constants for the `tyrus:algorithm` native module.

use crate::ast::*;
use crate::module_loader::ExportInfo;
use crate::span::Span;
use std::collections::HashMap;

// ─── Target constants ───

pub const UNION_FIND_NEW_TARGET: &str = "__tyrus_algorithm_union_find_new";
pub const UNION_FIND_FIND_TARGET: &str = "__tyrus_algorithm_union_find_find";
pub const UNION_FIND_UNION_TARGET: &str = "__tyrus_algorithm_union_find_union";
pub const UNION_FIND_CONNECTED_TARGET: &str = "__tyrus_algorithm_union_find_connected";
pub const UNION_FIND_SET_COUNT_TARGET: &str = "__tyrus_algorithm_union_find_set_count";
pub const UNION_FIND_FREE_TARGET: &str = "__tyrus_algorithm_union_find_free";

pub const BINARY_HEAP_NEW_TARGET: &str = "__tyrus_algorithm_binary_heap_new";
pub const BINARY_HEAP_PUSH_TARGET: &str = "__tyrus_algorithm_binary_heap_push";
pub const BINARY_HEAP_POP_TARGET: &str = "__tyrus_algorithm_binary_heap_pop";
pub const BINARY_HEAP_PEEK_TARGET: &str = "__tyrus_algorithm_binary_heap_peek";
pub const BINARY_HEAP_LEN_TARGET: &str = "__tyrus_algorithm_binary_heap_len";
pub const BINARY_HEAP_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_binary_heap_is_empty";
pub const BINARY_HEAP_CLEAR_TARGET: &str = "__tyrus_algorithm_binary_heap_clear";
pub const BINARY_HEAP_FREE_TARGET: &str = "__tyrus_algorithm_binary_heap_free";

pub const BINOMIAL_HEAP_NEW_TARGET: &str = "__tyrus_algorithm_binomial_heap_new";
pub const BINOMIAL_HEAP_PUSH_TARGET: &str = "__tyrus_algorithm_binomial_heap_push";
pub const BINOMIAL_HEAP_POP_TARGET: &str = "__tyrus_algorithm_binomial_heap_pop";
pub const BINOMIAL_HEAP_PEEK_TARGET: &str = "__tyrus_algorithm_binomial_heap_peek";
pub const BINOMIAL_HEAP_LEN_TARGET: &str = "__tyrus_algorithm_binomial_heap_len";
pub const BINOMIAL_HEAP_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_binomial_heap_is_empty";
pub const BINOMIAL_HEAP_CLEAR_TARGET: &str = "__tyrus_algorithm_binomial_heap_clear";
pub const BINOMIAL_HEAP_FREE_TARGET: &str = "__tyrus_algorithm_binomial_heap_free";

pub const COUNTER_NEW_TARGET: &str = "__tyrus_algorithm_counter_new";
pub const COUNTER_FROM_ARRAY_TARGET: &str = "__tyrus_algorithm_counter_from_array";
pub const COUNTER_ADD_TARGET: &str = "__tyrus_algorithm_counter_add";
pub const COUNTER_REMOVE_TARGET: &str = "__tyrus_algorithm_counter_remove";
pub const COUNTER_COUNT_TARGET: &str = "__tyrus_algorithm_counter_count";
pub const COUNTER_MOST_COMMON_TARGET: &str = "__tyrus_algorithm_counter_most_common";
pub const COUNTER_TOTAL_TARGET: &str = "__tyrus_algorithm_counter_total";
pub const COUNTER_UNIQUE_TARGET: &str = "__tyrus_algorithm_counter_unique";
pub const COUNTER_CLEAR_TARGET: &str = "__tyrus_algorithm_counter_clear";
pub const COUNTER_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_counter_is_empty";
pub const COUNTER_FREE_TARGET: &str = "__tyrus_algorithm_counter_free";

pub const DEQUE_NEW_TARGET: &str = "__tyrus_algorithm_deque_new";
pub const DEQUE_PUSH_FRONT_TARGET: &str = "__tyrus_algorithm_deque_push_front";
pub const DEQUE_PUSH_BACK_TARGET: &str = "__tyrus_algorithm_deque_push_back";
pub const DEQUE_POP_FRONT_TARGET: &str = "__tyrus_algorithm_deque_pop_front";
pub const DEQUE_POP_BACK_TARGET: &str = "__tyrus_algorithm_deque_pop_back";
pub const DEQUE_PEEK_FRONT_TARGET: &str = "__tyrus_algorithm_deque_peek_front";
pub const DEQUE_PEEK_BACK_TARGET: &str = "__tyrus_algorithm_deque_peek_back";
pub const DEQUE_LEN_TARGET: &str = "__tyrus_algorithm_deque_len";
pub const DEQUE_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_deque_is_empty";
pub const DEQUE_CLEAR_TARGET: &str = "__tyrus_algorithm_deque_clear";
pub const DEQUE_FREE_TARGET: &str = "__tyrus_algorithm_deque_free";

pub const FENWICK_TREE_NEW_TARGET: &str = "__tyrus_algorithm_fenwick_tree_new";
pub const FENWICK_TREE_ADD_TARGET: &str = "__tyrus_algorithm_fenwick_tree_add";
pub const FENWICK_TREE_SUM_TARGET: &str = "__tyrus_algorithm_fenwick_tree_sum";
pub const FENWICK_TREE_LEN_TARGET: &str = "__tyrus_algorithm_fenwick_tree_len";
pub const FENWICK_TREE_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_fenwick_tree_is_empty";
pub const FENWICK_TREE_FREE_TARGET: &str = "__tyrus_algorithm_fenwick_tree_free";

pub const SEGMENT_TREE_NEW_TARGET: &str = "__tyrus_algorithm_segment_tree_new";
pub const SEGMENT_TREE_UPDATE_TARGET: &str = "__tyrus_algorithm_segment_tree_update";
pub const SEGMENT_TREE_QUERY_TARGET: &str = "__tyrus_algorithm_segment_tree_query";
pub const SEGMENT_TREE_LEN_TARGET: &str = "__tyrus_algorithm_segment_tree_len";
pub const SEGMENT_TREE_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_segment_tree_is_empty";
pub const SEGMENT_TREE_FREE_TARGET: &str = "__tyrus_algorithm_segment_tree_free";

pub const SPARSE_TABLE_NEW_TARGET: &str = "__tyrus_algorithm_sparse_table_new";
pub const SPARSE_TABLE_QUERY_TARGET: &str = "__tyrus_algorithm_sparse_table_query";
pub const SPARSE_TABLE_LEN_TARGET: &str = "__tyrus_algorithm_sparse_table_len";
pub const SPARSE_TABLE_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_sparse_table_is_empty";
pub const SPARSE_TABLE_FREE_TARGET: &str = "__tyrus_algorithm_sparse_table_free";

pub const SEGMENT_TREE_LAZY_NEW_TARGET: &str = "__tyrus_algorithm_segment_tree_lazy_new";
pub const SEGMENT_TREE_LAZY_UPDATE_RANGE_TARGET: &str =
    "__tyrus_algorithm_segment_tree_lazy_update_range";
pub const SEGMENT_TREE_LAZY_QUERY_TARGET: &str = "__tyrus_algorithm_segment_tree_lazy_query";
pub const SEGMENT_TREE_LAZY_LEN_TARGET: &str = "__tyrus_algorithm_segment_tree_lazy_len";
pub const SEGMENT_TREE_LAZY_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_segment_tree_lazy_is_empty";
pub const SEGMENT_TREE_LAZY_FREE_TARGET: &str = "__tyrus_algorithm_segment_tree_lazy_free";

pub const BIT_SET_NEW_TARGET: &str = "__tyrus_algorithm_bit_set_new";
pub const BIT_SET_FROM_ARRAY_TARGET: &str = "__tyrus_algorithm_bit_set_from_array";
pub const BIT_SET_SET_TARGET: &str = "__tyrus_algorithm_bit_set_set";
pub const BIT_SET_FLIP_TARGET: &str = "__tyrus_algorithm_bit_set_flip";
pub const BIT_SET_CLEAR_TARGET: &str = "__tyrus_algorithm_bit_set_clear";
pub const BIT_SET_GET_TARGET: &str = "__tyrus_algorithm_bit_set_get";
pub const BIT_SET_COUNT_TARGET: &str = "__tyrus_algorithm_bit_set_count";
pub const BIT_SET_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_bit_set_is_empty";
pub const BIT_SET_IS_SUBSET_TARGET: &str = "__tyrus_algorithm_bit_set_is_subset";
pub const BIT_SET_IS_SUPERSET_TARGET: &str = "__tyrus_algorithm_bit_set_is_superset";
pub const BIT_SET_UNION_TARGET: &str = "__tyrus_algorithm_bit_set_union";
pub const BIT_SET_INTERSECTION_TARGET: &str = "__tyrus_algorithm_bit_set_intersection";
pub const BIT_SET_DIFFERENCE_TARGET: &str = "__tyrus_algorithm_bit_set_difference";
pub const BIT_SET_COMPLEMENT_TARGET: &str = "__tyrus_algorithm_bit_set_complement";
pub const BIT_SET_FREE_TARGET: &str = "__tyrus_algorithm_bit_set_free";

pub const LINKED_LIST_NEW_TARGET: &str = "__tyrus_algorithm_linked_list_new";
pub const LINKED_LIST_FROM_ARRAY_TARGET: &str = "__tyrus_algorithm_linked_list_from_array";
pub const LINKED_LIST_PUSH_FRONT_TARGET: &str = "__tyrus_algorithm_linked_list_push_front";
pub const LINKED_LIST_PUSH_BACK_TARGET: &str = "__tyrus_algorithm_linked_list_push_back";
pub const LINKED_LIST_POP_FRONT_TARGET: &str = "__tyrus_algorithm_linked_list_pop_front";
pub const LINKED_LIST_POP_BACK_TARGET: &str = "__tyrus_algorithm_linked_list_pop_back";
pub const LINKED_LIST_FRONT_TARGET: &str = "__tyrus_algorithm_linked_list_front";
pub const LINKED_LIST_BACK_TARGET: &str = "__tyrus_algorithm_linked_list_back";
pub const LINKED_LIST_LEN_TARGET: &str = "__tyrus_algorithm_linked_list_len";
pub const LINKED_LIST_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_linked_list_is_empty";
pub const LINKED_LIST_CLEAR_TARGET: &str = "__tyrus_algorithm_linked_list_clear";
pub const LINKED_LIST_FREE_TARGET: &str = "__tyrus_algorithm_linked_list_free";

pub const DOUBLE_LINKED_LIST_NEW_TARGET: &str = "__tyrus_algorithm_double_linked_list_new";
pub const DOUBLE_LINKED_LIST_FROM_ARRAY_TARGET: &str =
    "__tyrus_algorithm_double_linked_list_from_array";
pub const DOUBLE_LINKED_LIST_PUSH_FRONT_TARGET: &str =
    "__tyrus_algorithm_double_linked_list_push_front";
pub const DOUBLE_LINKED_LIST_PUSH_BACK_TARGET: &str =
    "__tyrus_algorithm_double_linked_list_push_back";
pub const DOUBLE_LINKED_LIST_POP_FRONT_TARGET: &str =
    "__tyrus_algorithm_double_linked_list_pop_front";
pub const DOUBLE_LINKED_LIST_POP_BACK_TARGET: &str =
    "__tyrus_algorithm_double_linked_list_pop_back";
pub const DOUBLE_LINKED_LIST_FRONT_TARGET: &str = "__tyrus_algorithm_double_linked_list_front";
pub const DOUBLE_LINKED_LIST_BACK_TARGET: &str = "__tyrus_algorithm_double_linked_list_back";
pub const DOUBLE_LINKED_LIST_LEN_TARGET: &str = "__tyrus_algorithm_double_linked_list_len";
pub const DOUBLE_LINKED_LIST_IS_EMPTY_TARGET: &str =
    "__tyrus_algorithm_double_linked_list_is_empty";
pub const DOUBLE_LINKED_LIST_CLEAR_TARGET: &str = "__tyrus_algorithm_double_linked_list_clear";
pub const DOUBLE_LINKED_LIST_FREE_TARGET: &str = "__tyrus_algorithm_double_linked_list_free";

pub const AVL_TREE_NEW_TARGET: &str = "__tyrus_algorithm_avl_tree_new";
pub const AVL_TREE_INSERT_TARGET: &str = "__tyrus_algorithm_avl_tree_insert";
pub const AVL_TREE_CONTAINS_TARGET: &str = "__tyrus_algorithm_avl_tree_contains";
pub const AVL_TREE_LEN_TARGET: &str = "__tyrus_algorithm_avl_tree_len";
pub const AVL_TREE_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_avl_tree_is_empty";
pub const AVL_TREE_FREE_TARGET: &str = "__tyrus_algorithm_avl_tree_free";

pub const RED_BLACK_TREE_NEW_TARGET: &str = "__tyrus_algorithm_red_black_tree_new";
pub const RED_BLACK_TREE_INSERT_TARGET: &str = "__tyrus_algorithm_red_black_tree_insert";
pub const RED_BLACK_TREE_CONTAINS_TARGET: &str = "__tyrus_algorithm_red_black_tree_contains";
pub const RED_BLACK_TREE_LEN_TARGET: &str = "__tyrus_algorithm_red_black_tree_len";
pub const RED_BLACK_TREE_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_red_black_tree_is_empty";
pub const RED_BLACK_TREE_FREE_TARGET: &str = "__tyrus_algorithm_red_black_tree_free";

pub const SPLAY_TREE_NEW_TARGET: &str = "__tyrus_algorithm_splay_tree_new";
pub const SPLAY_TREE_INSERT_TARGET: &str = "__tyrus_algorithm_splay_tree_insert";
pub const SPLAY_TREE_CONTAINS_TARGET: &str = "__tyrus_algorithm_splay_tree_contains";
pub const SPLAY_TREE_LEN_TARGET: &str = "__tyrus_algorithm_splay_tree_len";
pub const SPLAY_TREE_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_splay_tree_is_empty";
pub const SPLAY_TREE_FREE_TARGET: &str = "__tyrus_algorithm_splay_tree_free";

pub const TREAP_NEW_TARGET: &str = "__tyrus_algorithm_treap_new";
pub const TREAP_INSERT_TARGET: &str = "__tyrus_algorithm_treap_insert";
pub const TREAP_CONTAINS_TARGET: &str = "__tyrus_algorithm_treap_contains";
pub const TREAP_LEN_TARGET: &str = "__tyrus_algorithm_treap_len";
pub const TREAP_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_treap_is_empty";
pub const TREAP_FREE_TARGET: &str = "__tyrus_algorithm_treap_free";

pub const SORTED_SET_NEW_TARGET: &str = "__tyrus_algorithm_sorted_set_new";
pub const SORTED_SET_INSERT_TARGET: &str = "__tyrus_algorithm_sorted_set_insert";
pub const SORTED_SET_REMOVE_TARGET: &str = "__tyrus_algorithm_sorted_set_remove";
pub const SORTED_SET_CONTAINS_TARGET: &str = "__tyrus_algorithm_sorted_set_contains";
pub const SORTED_SET_MIN_TARGET: &str = "__tyrus_algorithm_sorted_set_min";
pub const SORTED_SET_MAX_TARGET: &str = "__tyrus_algorithm_sorted_set_max";
pub const SORTED_SET_LEN_TARGET: &str = "__tyrus_algorithm_sorted_set_len";
pub const SORTED_SET_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_sorted_set_is_empty";
pub const SORTED_SET_CLEAR_TARGET: &str = "__tyrus_algorithm_sorted_set_clear";
pub const SORTED_SET_FREE_TARGET: &str = "__tyrus_algorithm_sorted_set_free";

pub const SORTED_MAP_NEW_TARGET: &str = "__tyrus_algorithm_sorted_map_new";
pub const SORTED_MAP_SET_TARGET: &str = "__tyrus_algorithm_sorted_map_set";
pub const SORTED_MAP_GET_TARGET: &str = "__tyrus_algorithm_sorted_map_get";
pub const SORTED_MAP_HAS_TARGET: &str = "__tyrus_algorithm_sorted_map_has";
pub const SORTED_MAP_DELETE_TARGET: &str = "__tyrus_algorithm_sorted_map_delete";
pub const SORTED_MAP_MIN_TARGET: &str = "__tyrus_algorithm_sorted_map_min";
pub const SORTED_MAP_MAX_TARGET: &str = "__tyrus_algorithm_sorted_map_max";
pub const SORTED_MAP_LEN_TARGET: &str = "__tyrus_algorithm_sorted_map_len";
pub const SORTED_MAP_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_sorted_map_is_empty";
pub const SORTED_MAP_CLEAR_TARGET: &str = "__tyrus_algorithm_sorted_map_clear";
pub const SORTED_MAP_FREE_TARGET: &str = "__tyrus_algorithm_sorted_map_free";

pub const GRAPH_NEW_TARGET: &str = "__tyrus_algorithm_graph_new";
pub const GRAPH_FREE_TARGET: &str = "__tyrus_algorithm_graph_free";
pub const GRAPH_ADD_NODE_TARGET: &str = "__tyrus_algorithm_graph_add_node";
pub const GRAPH_ADD_EDGE_TARGET: &str = "__tyrus_algorithm_graph_add_edge";
pub const GRAPH_REMOVE_NODE_TARGET: &str = "__tyrus_algorithm_graph_remove_node";
pub const GRAPH_REMOVE_EDGE_TARGET: &str = "__tyrus_algorithm_graph_remove_edge";
pub const GRAPH_HAS_NODE_TARGET: &str = "__tyrus_algorithm_graph_has_node";
pub const GRAPH_HAS_EDGE_TARGET: &str = "__tyrus_algorithm_graph_has_edge";
pub const GRAPH_EDGE_TARGET: &str = "__tyrus_algorithm_graph_edge";
pub const GRAPH_NEIGHBORS_TARGET: &str = "__tyrus_algorithm_graph_neighbors";
pub const GRAPH_DEGREE_TARGET: &str = "__tyrus_algorithm_graph_degree";
pub const GRAPH_NODE_COUNT_TARGET: &str = "__tyrus_algorithm_graph_node_count";
pub const GRAPH_EDGE_COUNT_TARGET: &str = "__tyrus_algorithm_graph_edge_count";
pub const GRAPH_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_graph_is_empty";
pub const GRAPH_NODES_TARGET: &str = "__tyrus_algorithm_graph_nodes";
pub const GRAPH_EDGES_SOURCES_TARGET: &str = "__tyrus_algorithm_graph_edges_sources";
pub const GRAPH_EDGES_TARGETS_TARGET: &str = "__tyrus_algorithm_graph_edges_targets";
pub const GRAPH_EDGES_WEIGHTS_TARGET: &str = "__tyrus_algorithm_graph_edges_weights";
pub const GRAPH_REVERSE_TARGET: &str = "__tyrus_algorithm_graph_reverse";
pub const GRAPH_TO_DOT_TARGET: &str = "__tyrus_algorithm_graph_to_dot";
pub const GRAPH_TO_STRING_TARGET: &str = "__tyrus_algorithm_graph_to_string";

pub const BFS_TARGET: &str = "__tyrus_algorithm_bfs";
pub const BFS_INFO_TARGET: &str = "__tyrus_algorithm_bfs_info";
pub const DFS_TARGET: &str = "__tyrus_algorithm_dfs";
pub const DFS_INFO_TARGET: &str = "__tyrus_algorithm_dfs_info";
pub const IDDFS_TARGET: &str = "__tyrus_algorithm_iddfs";
pub const IDDFS_INFO_TARGET: &str = "__tyrus_algorithm_iddfs_info";
pub const DIJKSTRA_TARGET: &str = "__tyrus_algorithm_dijkstra";
pub const DIJKSTRA_INFO_TARGET: &str = "__tyrus_algorithm_dijkstra_info";
pub const A_STAR_TARGET: &str = "__tyrus_algorithm_a_star";
pub const A_STAR_INFO_TARGET: &str = "__tyrus_algorithm_a_star_info";
pub const BELLMAN_FORD_TARGET: &str = "__tyrus_algorithm_bellman_ford";
pub const BELLMAN_FORD_INFO_TARGET: &str = "__tyrus_algorithm_bellman_ford_info";
pub const FLOYD_WARSHALL_TARGET: &str = "__tyrus_algorithm_floyd_warshall";
pub const FLOYD_WARSHALL_INFO_TARGET: &str = "__tyrus_algorithm_floyd_warshall_info";
pub const SPFA_TARGET: &str = "__tyrus_algorithm_spfa";
pub const SPFA_INFO_TARGET: &str = "__tyrus_algorithm_spfa_info";
pub const JOHNSON_TARGET: &str = "__tyrus_algorithm_johnson";
pub const JOHNSON_INFO_TARGET: &str = "__tyrus_algorithm_johnson_info";
pub const KRUSKAL_TARGET: &str = "__tyrus_algorithm_kruskal";
pub const KRUSKAL_INFO_TARGET: &str = "__tyrus_algorithm_kruskal_info";
pub const PRIM_TARGET: &str = "__tyrus_algorithm_prim";
pub const PRIM_INFO_TARGET: &str = "__tyrus_algorithm_prim_info";
pub const BORUVKA_TARGET: &str = "__tyrus_algorithm_boruvka";
pub const BORUVKA_INFO_TARGET: &str = "__tyrus_algorithm_boruvka_info";
pub const STEINER_TREE_TARGET: &str = "__tyrus_algorithm_steiner_tree";
pub const STEINER_TREE_INFO_TARGET: &str = "__tyrus_algorithm_steiner_tree_info";
pub const EDMONDS_KARP_TARGET: &str = "__tyrus_algorithm_edmonds_karp";
pub const DINIC_TARGET: &str = "__tyrus_algorithm_dinic";
pub const PUSH_RELABEL_TARGET: &str = "__tyrus_algorithm_push_relabel";
pub const MIN_CUT_TARGET: &str = "__tyrus_algorithm_min_cut";
pub const MIN_COST_MAX_FLOW_TARGET: &str = "__tyrus_algorithm_min_cost_max_flow";
pub const EDMONDS_KARP_INFO_TARGET: &str = "__tyrus_algorithm_edmonds_karp_info";
pub const DINIC_INFO_TARGET: &str = "__tyrus_algorithm_dinic_info";
pub const PUSH_RELABEL_INFO_TARGET: &str = "__tyrus_algorithm_push_relabel_info";
pub const MIN_CUT_INFO_TARGET: &str = "__tyrus_algorithm_min_cut_info";
pub const MIN_COST_MAX_FLOW_INFO_TARGET: &str = "__tyrus_algorithm_min_cost_max_flow_info";
pub const TOPOLOGICAL_KAHN_TARGET: &str = "__tyrus_algorithm_topological_sort_kahn";
pub const TOPOLOGICAL_DFS_TARGET: &str = "__tyrus_algorithm_topological_sort_dfs";
pub const TOPOLOGICAL_KAHN_INFO_TARGET: &str = "__tyrus_algorithm_topological_sort_kahn_info";
pub const TOPOLOGICAL_DFS_INFO_TARGET: &str = "__tyrus_algorithm_topological_sort_dfs_info";
pub const TARJAN_SCC_TARGET: &str = "__tyrus_algorithm_tarjan_scc";
pub const KOSARAJU_SCC_TARGET: &str = "__tyrus_algorithm_kosaraju_scc";
pub const TARJAN_SCC_INFO_TARGET: &str = "__tyrus_algorithm_tarjan_scc_info";
pub const KOSARAJU_SCC_INFO_TARGET: &str = "__tyrus_algorithm_kosaraju_scc_info";
pub const FLEURY_EULERIAN_TARGET: &str = "__tyrus_algorithm_fleury_eulerian";
pub const HIERHOLZER_EULERIAN_TARGET: &str = "__tyrus_algorithm_hierholzer_eulerian";
pub const FLEURY_EULERIAN_INFO_TARGET: &str = "__tyrus_algorithm_fleury_eulerian_info";
pub const HIERHOLZER_EULERIAN_INFO_TARGET: &str = "__tyrus_algorithm_hierholzer_eulerian_info";
pub const FIND_BRIDGES_INFO_TARGET: &str = "__tyrus_algorithm_find_bridges_info";
pub const FIND_CUT_VERTICES_INFO_TARGET: &str = "__tyrus_algorithm_find_cut_vertices_info";
pub const BICONNECTED_COMPONENTS_INFO_TARGET: &str =
    "__tyrus_algorithm_biconnected_components_info";
pub const EDMONDS_BLOSSOM_INFO_TARGET: &str = "__tyrus_algorithm_edmonds_blossom_info";
pub const HUNGARIAN_INFO_TARGET: &str = "__tyrus_algorithm_hungarian_info";
pub const FIND_BRIDGES_TARGET: &str = "__tyrus_algorithm_find_bridges";
pub const FIND_CUT_VERTICES_TARGET: &str = "__tyrus_algorithm_find_cut_vertices";
pub const BICONNECTED_COMPONENTS_TARGET: &str = "__tyrus_algorithm_biconnected_components";
pub const EDMONDS_BLOSSOM_TARGET: &str = "__tyrus_algorithm_edmonds_blossom";
pub const HUNGARIAN_TARGET: &str = "__tyrus_algorithm_hungarian";
pub const MERGE_SORT_TARGET: &str = "__tyrus_algorithm_merge_sort";
pub const QUICK_SORT_TARGET: &str = "__tyrus_algorithm_quick_sort";
pub const HEAP_SORT_TARGET: &str = "__tyrus_algorithm_heap_sort";
pub const COUNTING_SORT_TARGET: &str = "__tyrus_algorithm_counting_sort";
pub const RADIX_SORT_TARGET: &str = "__tyrus_algorithm_radix_sort";
pub const BUCKET_SORT_TARGET: &str = "__tyrus_algorithm_bucket_sort";
pub const TIM_SORT_TARGET: &str = "__tyrus_algorithm_tim_sort";
pub const INSERTION_SORT_TARGET: &str = "__tyrus_algorithm_insertion_sort";
pub const SHELL_SORT_TARGET: &str = "__tyrus_algorithm_shell_sort";
pub const SELECTION_SORT_TARGET: &str = "__tyrus_algorithm_selection_sort";
pub const BUBBLE_SORT_TARGET: &str = "__tyrus_algorithm_bubble_sort";
pub const BUBBLE_SORT_INFO_TARGET: &str = "__tyrus_algorithm_bubble_sort_info";
pub const SHAKER_SORT_TARGET: &str = "__tyrus_algorithm_shaker_sort";
pub const BUBBLE_SORT_NEW_TARGET: &str = "__tyrus_algorithm_bubble_sort_new";
pub const BUBBLE_SORT_STEP_TARGET: &str = "__tyrus_algorithm_bubble_sort_step";
pub const BUBBLE_SORT_RUN_TARGET: &str = "__tyrus_algorithm_bubble_sort_run";
pub const BUBBLE_SORT_VALUES_TARGET: &str = "__tyrus_algorithm_bubble_sort_values";
pub const BUBBLE_SORT_DONE_TARGET: &str = "__tyrus_algorithm_bubble_sort_done";
pub const BUBBLE_SORT_LEFT_TARGET: &str = "__tyrus_algorithm_bubble_sort_left";
pub const BUBBLE_SORT_RIGHT_TARGET: &str = "__tyrus_algorithm_bubble_sort_right";
pub const BUBBLE_SORT_SWAPPED_TARGET: &str = "__tyrus_algorithm_bubble_sort_swapped";
pub const BUBBLE_SORT_PASS_TARGET: &str = "__tyrus_algorithm_bubble_sort_pass";
pub const BUBBLE_SORT_COMPARISONS_TARGET: &str = "__tyrus_algorithm_bubble_sort_comparisons";
pub const BUBBLE_SORT_SWAPS_TARGET: &str = "__tyrus_algorithm_bubble_sort_swaps";
pub const BUBBLE_SORT_RESET_TARGET: &str = "__tyrus_algorithm_bubble_sort_reset";
pub const BUBBLE_SORT_FREE_TARGET: &str = "__tyrus_algorithm_bubble_sort_free";
pub const QUICKSELECT_TARGET: &str = "__tyrus_algorithm_quickselect";
pub const QUICKSELECT_INFO_TARGET: &str = "__tyrus_algorithm_quickselect_info";
pub const BINARY_SEARCH_TARGET: &str = "__tyrus_algorithm_binary_search";
pub const BINARY_SEARCH_INFO_TARGET: &str = "__tyrus_algorithm_binary_search_info";
pub const INTERPOLATION_SEARCH_TARGET: &str = "__tyrus_algorithm_interpolation_search";
pub const INTERPOLATION_SEARCH_INFO_TARGET: &str = "__tyrus_algorithm_interpolation_search_info";
pub const EXPONENTIAL_SEARCH_TARGET: &str = "__tyrus_algorithm_exponential_search";
pub const EXPONENTIAL_SEARCH_INFO_TARGET: &str = "__tyrus_algorithm_exponential_search_info";
pub const KMP_SEARCH_TARGET: &str = "__tyrus_algorithm_kmp_search";
pub const KMP_SEARCH_INFO_TARGET: &str = "__tyrus_algorithm_kmp_search_info";
pub const Z_ALGORITHM_TARGET: &str = "__tyrus_algorithm_z_algorithm";
pub const Z_ALGORITHM_INFO_TARGET: &str = "__tyrus_algorithm_z_algorithm_info";
pub const RABIN_KARP_TARGET: &str = "__tyrus_algorithm_rabin_karp";
pub const RABIN_KARP_INFO_TARGET: &str = "__tyrus_algorithm_rabin_karp_info";
pub const BOYER_MOORE_TARGET: &str = "__tyrus_algorithm_boyer_moore";
pub const BOYER_MOORE_INFO_TARGET: &str = "__tyrus_algorithm_boyer_moore_info";
pub const AHO_CORASICK_TARGET: &str = "__tyrus_algorithm_aho_corasick";
pub const AHO_CORASICK_INFO_TARGET: &str = "__tyrus_algorithm_aho_corasick_info";
pub const LEVENSHTEIN_TARGET: &str = "__tyrus_algorithm_levenshtein";
pub const LEVENSHTEIN_INFO_TARGET: &str = "__tyrus_algorithm_levenshtein_info";

/// Value-kind tags passed to `tyrus_graph_new`, shared with the runtime
/// (`crates/tyrus-runtime/src/graph.rs`). Nodes and weights are erased at the C
/// ABI boundary; the tags drive identity and rendering of the raw bytes.
pub const GRAPH_TAG_SIGNED: u64 = 1;
pub const GRAPH_TAG_UNSIGNED: u64 = 2;
pub const GRAPH_TAG_FLOAT: u64 = 3;
pub const GRAPH_TAG_BOOL: u64 = 4;
pub const GRAPH_TAG_STRING: u64 = 5;

pub const TRIE_NEW_TARGET: &str = "__tyrus_algorithm_trie_new";
pub const TRIE_INSERT_TARGET: &str = "__tyrus_algorithm_trie_insert";
pub const TRIE_SEARCH_TARGET: &str = "__tyrus_algorithm_trie_search";
pub const TRIE_STARTS_WITH_TARGET: &str = "__tyrus_algorithm_trie_starts_with";
pub const TRIE_LEN_TARGET: &str = "__tyrus_algorithm_trie_len";
pub const TRIE_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_trie_is_empty";
pub const TRIE_CLEAR_TARGET: &str = "__tyrus_algorithm_trie_clear";
pub const TRIE_FREE_TARGET: &str = "__tyrus_algorithm_trie_free";

pub const SUFFIX_ARRAY_TARGET: &str = "__tyrus_algorithm_suffix_array";
pub const SUFFIX_ARRAY_INFO_TARGET: &str = "__tyrus_algorithm_suffix_array_info";

pub const SUFFIX_TREE_NEW_TARGET: &str = "__tyrus_algorithm_suffix_tree_new";

pub const SUFFIX_TREE_GET_SUFFIX_ARRAY_TARGET: &str =
    "__tyrus_algorithm_suffix_tree_get_suffix_array";

pub const SUFFIX_TREE_FREE_TARGET: &str = "__tyrus_algorithm_suffix_tree_free";

pub const LCA_NEW_TARGET: &str = "__tyrus_algorithm_lca_new";

pub const LCA_QUERY_TARGET: &str = "__tyrus_algorithm_lca_query";

pub const LCA_FREE_TARGET: &str = "__tyrus_algorithm_lca_free";

pub const HLD_NEW_TARGET: &str = "__tyrus_algorithm_hld_new";

pub const HLD_QUERY_PATH_TARGET: &str = "__tyrus_algorithm_hld_query_path";

pub const HLD_POSITION_TARGET: &str = "__tyrus_algorithm_hld_position";

pub const HLD_HEAD_TARGET: &str = "__tyrus_algorithm_hld_head";

pub const HLD_FREE_TARGET: &str = "__tyrus_algorithm_hld_free";

pub const CENTROID_NEW_TARGET: &str = "__tyrus_algorithm_centroid_new";

pub const CENTROID_PARENT_OF_TARGET: &str = "__tyrus_algorithm_centroid_parent_of";

pub const CENTROID_DEPTH_TARGET: &str = "__tyrus_algorithm_centroid_depth";

pub const CENTROID_FREE_TARGET: &str = "__tyrus_algorithm_centroid_free";

pub const BLOOM_FILTER_NEW_TARGET: &str = "__tyrus_algorithm_bloom_filter_new";

pub const BLOOM_FILTER_INSERT_TARGET: &str = "__tyrus_algorithm_bloom_filter_insert";

pub const BLOOM_FILTER_CONTAINS_TARGET: &str = "__tyrus_algorithm_bloom_filter_contains";

pub const BLOOM_FILTER_FREE_TARGET: &str = "__tyrus_algorithm_bloom_filter_free";

pub const SKIP_LIST_NEW_TARGET: &str = "__tyrus_algorithm_skip_list_new";

pub const SKIP_LIST_INSERT_TARGET: &str = "__tyrus_algorithm_skip_list_insert";

pub const SKIP_LIST_REMOVE_TARGET: &str = "__tyrus_algorithm_skip_list_remove";

pub const SKIP_LIST_CONTAINS_TARGET: &str = "__tyrus_algorithm_skip_list_contains";

pub const SKIP_LIST_MIN_TARGET: &str = "__tyrus_algorithm_skip_list_min";

pub const SKIP_LIST_MAX_TARGET: &str = "__tyrus_algorithm_skip_list_max";

pub const SKIP_LIST_LEN_TARGET: &str = "__tyrus_algorithm_skip_list_len";

pub const SKIP_LIST_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_skip_list_is_empty";

pub const SKIP_LIST_CLEAR_TARGET: &str = "__tyrus_algorithm_skip_list_clear";

pub const SKIP_LIST_FREE_TARGET: &str = "__tyrus_algorithm_skip_list_free";

// ─── Helpers ───

fn algorithm_field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: false,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

// ─── UnionFind interface fields ───

pub fn union_find_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "find",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "union",
            Type::Function {
                params: vec![Type::Usize, Type::Usize],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "connected",
            Type::Function {
                params: vec![Type::Usize, Type::Usize],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "setCount",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
    ]
}

// ─── BinaryHeap interface fields ───
//
// BinaryHeap<T> is generic; the element type is erased at the C ABI boundary.
// All methods operate on opaque pointers. The type parameter T is tracked only
// at the type-checker level.

pub fn binary_heap_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "push",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "pop",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "peek",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── BinomialHeap interface fields ───
//
// BinomialHeap<T> is generic; the element type is erased at the C ABI boundary.
// All methods operate on opaque pointers. The type parameter T is tracked only
// at the type-checker level.

pub fn binomial_heap_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "push",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "pop",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "peek",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── Counter interface fields ───
//
// Counter<T> is generic; the element type is erased at the C ABI boundary.
// All methods operate on opaque pointers. The type parameter T is tracked only
// at the type-checker level.

pub fn counter_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "add",
            Type::Function {
                params: vec![Type::Unknown, Type::I32],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "remove",
            Type::Function {
                params: vec![Type::Unknown, Type::I32],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "count",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::I32),
            },
        ),
        algorithm_field(
            "mostCommon",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Array(Box::new(Type::Tuple(vec![
                    Type::Unknown,
                    Type::I32,
                ])))),
            },
        ),
        algorithm_field(
            "total",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::I32),
            },
        ),
        algorithm_field(
            "unique",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── Deque interface fields ───
//
// Deque<T> is generic; the element type is erased at the C ABI boundary.
// All methods operate on opaque pointers. The type parameter T is tracked only
// at the type-checker level.

pub fn deque_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "pushFront",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "pushBack",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "popFront",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "popBack",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "peekFront",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "peekBack",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── FenwickTree interface fields ───
//
// FenwickTree is non-generic: it stores `i32` deltas and tracks a `usize` size.
// All methods operate on the opaque handle.

pub fn fenwick_tree_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "add",
            Type::Function {
                params: vec![Type::Usize, Type::I32],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "sum",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::I32),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
    ]
}

// ─── SegmentTree interface fields ───
//
// SegmentTree is non-generic: it stores `i32` leaves and tracks a `usize` size.
// It is built from an array of `i32` values. All methods operate on the opaque
// handle.

pub fn segment_tree_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "update",
            Type::Function {
                params: vec![Type::Usize, Type::I32],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "query",
            Type::Function {
                params: vec![Type::Usize, Type::Usize],
                ret: Box::new(Type::I32),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
    ]
}

pub fn bubble_sort_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "step",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "run",
            Type::Function {
                params: vec![],
                ret: Box::new(i32_array()),
            },
        ),
        algorithm_field(
            "values",
            Type::Function {
                params: vec![],
                ret: Box::new(i32_array()),
            },
        ),
        algorithm_field(
            "done",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "left",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "right",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "swapped",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "pass",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "comparisons",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "swaps",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "reset",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── SegmentTreeLazy interface fields ───
//
// SegmentTreeLazy is non-generic: it stores `i32` leaves and pending `i32`
// deltas and tracks a `usize` size. It is built from an array of `i32` values.
// All methods operate on the opaque handle.

pub fn segment_tree_lazy_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "updateRange",
            Type::Function {
                params: vec![Type::Usize, Type::Usize, Type::I32],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "query",
            Type::Function {
                params: vec![Type::Usize, Type::Usize],
                ret: Box::new(Type::I32),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
    ]
}

// ─── SparseTable interface fields ───
//
// SparseTable is non-generic: it stores `i32` values precomputed into an
// immutable RMQ table. It is built from an array of `i32` values. All methods
// operate on the opaque handle.

pub fn sparse_table_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "query",
            Type::Function {
                params: vec![Type::Usize, Type::Usize],
                ret: Box::new(Type::I32),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
    ]
}

// ─── BitSet interface fields ───
//
// BitSet is non-generic: it stores bits and tracks a `usize` size. All methods
// operate on the opaque handle. Set operations take another BitSet handle and
// return a fresh, owned BitSet.

pub fn bit_set_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "set",
            Type::Function {
                params: vec![Type::Usize, Type::Bool],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "flip",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "get",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "count",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "isSubset",
            Type::Function {
                params: vec![Type::BitSet],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "isSuperset",
            Type::Function {
                params: vec![Type::BitSet],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "union",
            Type::Function {
                params: vec![Type::BitSet],
                ret: Box::new(Type::BitSet),
            },
        ),
        algorithm_field(
            "intersection",
            Type::Function {
                params: vec![Type::BitSet],
                ret: Box::new(Type::BitSet),
            },
        ),
        algorithm_field(
            "difference",
            Type::Function {
                params: vec![Type::BitSet],
                ret: Box::new(Type::BitSet),
            },
        ),
        algorithm_field(
            "complement",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::BitSet),
            },
        ),
    ]
}

// ─── LinkedList interface fields ───
//
// LinkedList<T> is generic; the element type is erased at the C ABI boundary.
// All methods operate on opaque pointers. The type parameter T is tracked only
// at the type-checker level.

pub fn linked_list_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "pushFront",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "pushBack",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "popFront",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "popBack",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "front",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "back",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── DoubleLinkedList interface fields ───
//
// DoubleLinkedList<T> is generic; the element type is erased at the C ABI
// boundary. All methods operate on opaque pointers. The type parameter T is
// tracked only at the type-checker level.

pub fn double_linked_list_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "pushFront",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "pushBack",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "popFront",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "popBack",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "front",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "back",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── Ordered tree interface fields ───
//
// AvlTree<T>, RedBlackTree<T>, SplayTree<T> and Treap<T> share the same
// surface: an ordered set backed by a balanced BST. The element type is erased
// at the C ABI boundary; methods operate on opaque pointers and the type
// parameter T is tracked only at the type-checker level.

fn ordered_tree_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "insert",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "contains",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
    ]
}

pub fn avl_tree_interface_fields() -> Vec<Field> {
    ordered_tree_interface_fields()
}

pub fn red_black_tree_interface_fields() -> Vec<Field> {
    ordered_tree_interface_fields()
}

pub fn splay_tree_interface_fields() -> Vec<Field> {
    ordered_tree_interface_fields()
}

pub fn treap_interface_fields() -> Vec<Field> {
    ordered_tree_interface_fields()
}

// ─── SortedSet interface fields ───
//
// SortedSet<T> is an ordered set backed by a balanced BST: `insert` reports
// whether a fresh element was added and `remove`/`min`/`max` complete the
// ordered surface. The element type is erased at the C ABI boundary; the type
// parameter T is tracked only at the type-checker level.

pub fn sorted_set_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "insert",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "remove",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "contains",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "min",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "max",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── SkipList interface fields ───
//
// SkipList<T> is an ordered set backed by a probabilistic skip list: `insert`
// reports whether a fresh element was added and `remove`/`min`/`max` complete
// the ordered surface. The element type is erased at the C ABI boundary; the
// type parameter T is tracked only at the type-checker level.

pub fn skip_list_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "insert",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "remove",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "contains",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "min",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "max",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── SortedMap interface fields ───
//
// SortedMap<K, V> is an ordered key → value map backed by a balanced BST. The
// key and value types are erased at the C ABI boundary; the type parameters K
// and V are tracked only at the type-checker level.

pub fn sorted_map_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "set",
            Type::Function {
                params: vec![Type::Unknown, Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "get",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "has",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "delete",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "min",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "max",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── Graph interface fields ───
//
// Graph<N, W> is a directed, weighted graph. The node and weight types are
// erased at the C ABI boundary; the type parameters N and W are tracked only
// at the type-checker level. Type-parameterized returns are `Unknown`.

pub fn graph_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "addEdge",
            Type::Function {
                params: vec![Type::Unknown, Type::Unknown, Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "addNode",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "removeNode",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "removeEdge",
            Type::Function {
                params: vec![Type::Unknown, Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "hasNode",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "hasEdge",
            Type::Function {
                params: vec![Type::Unknown, Type::Unknown],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "edge",
            Type::Function {
                params: vec![Type::Unknown, Type::Unknown],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "neighbors",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "degree",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "nodeCount",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "edgeCount",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "nodes",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "edges",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "reverse",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "mapEdges",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "mapNodes",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "toDot",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Str),
            },
        ),
        algorithm_field(
            "toString",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Str),
            },
        ),
    ]
}
// ─── Trie interface fields ───
//
// `Trie` stores strings: `insert`/`search`/`startsWith` operate on the string
// type at the type-checker level; the runtime receives NUL-terminated buffers.

pub fn trie_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "insert",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "search",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "startsWith",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── Suffix tree interface fields ───
//
// `SuffixTree` is built by `suffixTreeUkkonen(text)` with Ukkonen's
// linear-time algorithm and answers suffix queries over the stored string;
// `getSuffixArray` returns the starting indices of every suffix sorted
// lexicographically.

pub fn suffix_tree_interface_fields() -> Vec<Field> {
    vec![algorithm_field(
        "getSuffixArray",
        Type::Function {
            params: vec![],
            ret: Box::new(Type::Array(Box::new(Type::Usize))),
        },
    )]
}

// ─── LCA interface fields ───
//
// `Lca` is built by `lcaBinaryLifting(adj, root)` over an undirected tree given
// as an adjacency list (`adj[v]` holds the neighbors of vertex `v`) and answers
// lowest common ancestor queries with binary lifting tables.

pub fn lca_interface_fields() -> Vec<Field> {
    vec![algorithm_field(
        "query",
        Type::Function {
            params: vec![Type::Usize, Type::Usize],
            ret: Box::new(Type::Usize),
        },
    )]
}

// ─── HLD interface fields ───
//
// `Hld` is built by `heavyLightDecomposition(adj, root)` over an undirected
// tree given as an adjacency list (`adj[v]` holds the neighbors of vertex `v`)
// and decomposes it into heavy chains. `queryPath(u, v)` returns the chain
// ranges (`[l, r]` in `position` order) whose union covers the tree path
// `u -> v`; `position(v)` and `head(v)` expose the decomposition itself.

pub fn hld_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "queryPath",
            Type::Function {
                params: vec![Type::Usize, Type::Usize],
                ret: Box::new(Type::Array(Box::new(Type::Tuple(vec![
                    Type::Usize,
                    Type::Usize,
                ])))),
            },
        ),
        algorithm_field(
            "position",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "head",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Usize),
            },
        ),
    ]
}

// ─── Centroid interface fields ───
//
// `Centroid` is built by `centroidDecomposition(adj)` over an undirected tree
// given as an adjacency list (`adj[v]` holds the neighbors of vertex `v`) and
// turns it into a centroid tree. `parentOf(v)` returns the centroid-tree parent
// of `v` (`T?` — the global centroid root has none); `depth(v)` returns its
// depth in the centroid tree (root depth 0).

pub fn centroid_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "parentOf",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Optional(Box::new(Type::Usize))),
            },
        ),
        algorithm_field(
            "depth",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Usize),
            },
        ),
    ]
}

// ─── BloomFilter interface fields ───
//
// `BloomFilter` is built by `BloomFilter(k, m)` with `k` hash functions over
// `m` bits. `insert(key)` adds a string to the filter; `contains(key)` reports
// whether the string may have been inserted (never a false negative, possibly
// a false positive).

pub fn bloom_filter_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "insert",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "contains",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Bool),
            },
        ),
    ]
}

// ─── AlgorithmError interface fields ───
//
// `AlgorithmError` is thrown by path algorithms that can fail recoverably:
// `bellmanFord`/`spfa` reject negative-weight cycles (`ERR_ALGORITHM_NEGATIVE_CYCLE`).
// `code` is a stable identifier compared without parsing `message`.

pub fn algorithm_error_fields() -> Vec<Field> {
    vec![
        algorithm_field("code", Type::Str),
        algorithm_field("message", Type::Str),
    ]
}

// ─── Path algorithm input/output type helpers ───
//
// Every path algorithm accepts either a plain adjacency/edge structure or a
// `Graph` handle as its first argument; the second arm makes the parameter a
// union so both call shapes type-check. Returns stay index-based (`usize`) and
// distances are `i32` for both forms.

/// `usize[][]` — adjacency list: `adj[v]` holds the neighbors of vertex `v`.
fn unweighted_adjacency() -> Type {
    Type::Array(Box::new(Type::Array(Box::new(Type::Usize))))
}

/// `(usize, i32)[][]` — weighted adjacency: `adj[v]` holds `(neighbor, weight)`.
fn weighted_adjacency() -> Type {
    Type::Array(Box::new(Type::Array(Box::new(Type::Tuple(vec![
        Type::Usize,
        Type::I32,
    ])))))
}

/// `(i32?)[][]` — weight matrix: `m[u][v]` is the edge weight or absent.
fn weight_matrix() -> Type {
    Type::Array(Box::new(Type::Array(Box::new(Type::Optional(Box::new(
        Type::I32,
    ))))))
}

fn capacity_matrix() -> Type {
    Type::Array(Box::new(Type::Array(Box::new(Type::I32))))
}

/// Any `Graph<N, i32>` handle — accepted alongside the plain array forms.
fn any_weighted_graph() -> Type {
    Type::Graph(Box::new(Type::Infer), Box::new(Type::I32))
}

fn path_input(plain: Type) -> Type {
    Type::Union(vec![plain, any_weighted_graph()])
}

fn usize_array() -> Type {
    Type::Array(Box::new(Type::Usize))
}

fn i32_array() -> Type {
    Type::Array(Box::new(Type::I32))
}

fn edge_array() -> Type {
    Type::Array(Box::new(Type::Tuple(vec![
        Type::Usize,
        Type::Usize,
        Type::I32,
    ])))
}

fn cut_edge_array() -> Type {
    Type::Array(Box::new(Type::Tuple(vec![Type::Usize, Type::Usize])))
}

fn flow_result() -> Type {
    Type::Tuple(vec![Type::I32, edge_array()])
}

fn cut_result() -> Type {
    Type::Tuple(vec![Type::I32, cut_edge_array()])
}

fn min_cost_result() -> Type {
    Type::Tuple(vec![Type::I32, Type::I32])
}

fn pair_array() -> Type {
    Type::Array(Box::new(Type::Tuple(vec![Type::Usize, Type::Usize])))
}
fn nested_pair_array() -> Type {
    Type::Array(Box::new(pair_array()))
}
fn nested_usize_array() -> Type {
    Type::Array(Box::new(Type::Array(Box::new(Type::Usize))))
}
fn optional_usize_array() -> Type {
    Type::Optional(Box::new(usize_array()))
}

/// `[path, distance]` — the shortest path and its total weight, absent when the
/// destination is unreachable.
fn path_with_distance() -> Type {
    Type::Optional(Box::new(Type::Tuple(vec![usize_array(), Type::I32])))
}

/// `[distances, previous]` — distance from `start` per vertex and the previous
/// vertex on a shortest path (absent for `start` itself).
fn distances_with_previous() -> Type {
    Type::Tuple(vec![
        i32_array(),
        Type::Array(Box::new(Type::Optional(Box::new(Type::Usize)))),
    ])
}

/// The recoverable failure a path algorithm can report.
fn algorithm_error() -> Type {
    Type::Named("AlgorithmError".to_string())
}

/// One top-level path algorithm export shared by all nine entries.
fn path_algorithm_export(target: &str, params: Vec<Type>, ret: Type, throws: bool) -> ExportInfo {
    ExportInfo {
        target: target.to_string(),
        ty: Type::Function {
            params,
            ret: Box::new(ret),
        },
        interface_fields: None,
        behavior_info: None,
        type_alias_ty: None,
        enum_info: None,
        throws: if throws {
            vec![algorithm_error()]
        } else {
            vec![]
        },
    }
}

// ─── Algorithm namespace exports ───

/// The declared return type of the `tyrus:algorithm` builtin a target names.
///
/// Codegen holds the *target* (`__tyrus_algorithm_dijkstra`), not the exported
/// name, so it cannot ask `native_export_info`. Without this, a call whose
/// declared return is already `T?` reads as having no type at all, and the
/// binding boxes it a second time — a pointer stored where the payload should
/// be, which reads back as an empty array and a zero.
pub fn algorithm_target_return_type(target: &str) -> Option<Type> {
    algorithm_builtins().into_values().find_map(|info| {
        if info.target != target {
            return None;
        }
        match info.ty {
            Type::Function { ret, .. } => Some(*ret),
            _ => None,
        }
    })
}

/// Whether `target` is the runtime symbol of a native collection constructor —
/// a call that always hands back a freshly allocated handle the caller owns.
///
/// Derived from [`algorithm_builtins`] rather than listed by hand: a
/// constructor is exactly the entry whose declared return type is the
/// builtin's own name (`SortedSet(): SortedSet`), which is true of every
/// collection in this module and of nothing else in it — the free functions
/// return arrays, numbers or booleans. A collection added later is recognized
/// the day it is registered, with nothing here to update.
pub fn is_collection_constructor_target(target: &str) -> bool {
    algorithm_builtins().iter().any(|(name, info)| {
        info.target == target
            && matches!(
                &info.ty,
                Type::Function { ret, .. }
                    if matches!(&**ret, Type::Named(returned) if returned == name)
            )
    })
}

pub(crate) fn algorithm_builtins() -> HashMap<String, ExportInfo> {
    let mut builtins = HashMap::new();
    builtins.insert(
        "suffixArray".to_string(),
        ExportInfo {
            target: SUFFIX_ARRAY_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Array(Box::new(Type::Usize))),
            },
            interface_fields: None,
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "suffixArrayInfo".to_string(),
        ExportInfo {
            target: SUFFIX_ARRAY_INFO_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::Named("SuffixArrayInfo".to_string())),
            },
            interface_fields: None,
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "SuffixArrayInfo".to_string(),
        ExportInfo {
            target: "SuffixArrayInfo".to_string(),
            ty: Type::Named("SuffixArrayInfo".to_string()),
            interface_fields: Some(crate::builtin_interfaces::suffix_array_info_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "suffixTreeUkkonen".to_string(),
        ExportInfo {
            target: SUFFIX_TREE_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Str],
                ret: Box::new(Type::SuffixTree),
            },
            interface_fields: Some(suffix_tree_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "SuffixTree".to_string(),
        ExportInfo {
            target: "SuffixTree".to_string(),
            ty: Type::Named("SuffixTree".to_string()),
            interface_fields: Some(suffix_tree_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "lcaBinaryLifting".to_string(),
        ExportInfo {
            target: LCA_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![
                    Type::Array(Box::new(Type::Array(Box::new(Type::Usize)))),
                    Type::Usize,
                ],
                ret: Box::new(Type::Lca),
            },
            interface_fields: Some(lca_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "Lca".to_string(),
        ExportInfo {
            target: "Lca".to_string(),
            ty: Type::Named("Lca".to_string()),
            interface_fields: Some(lca_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "heavyLightDecomposition".to_string(),
        ExportInfo {
            target: HLD_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![
                    Type::Array(Box::new(Type::Array(Box::new(Type::Usize)))),
                    Type::Usize,
                ],
                ret: Box::new(Type::Hld),
            },
            interface_fields: Some(hld_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "Hld".to_string(),
        ExportInfo {
            target: "Hld".to_string(),
            ty: Type::Named("Hld".to_string()),
            interface_fields: Some(hld_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "centroidDecomposition".to_string(),
        ExportInfo {
            target: CENTROID_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Array(Box::new(Type::Array(Box::new(Type::Usize))))],
                ret: Box::new(Type::Centroid),
            },
            interface_fields: Some(centroid_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "Centroid".to_string(),
        ExportInfo {
            target: "Centroid".to_string(),
            ty: Type::Named("Centroid".to_string()),
            interface_fields: Some(centroid_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "BloomFilter".to_string(),
        ExportInfo {
            target: BLOOM_FILTER_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Usize, Type::Usize],
                ret: Box::new(Type::Named("BloomFilter".to_string())),
            },
            interface_fields: Some(bloom_filter_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    // ─── Path algorithms ───
    //
    // `bfs`/`dfs`/`iddfs` return the order in which vertices are visited;
    // `dijkstra`/`aStar` return the shortest path and its total weight (absent
    // when the destination is unreachable); `bellmanFord`/`spfa` return the
    // distances and previous-vertex arrays for every vertex and throw
    // `AlgorithmError` on a negative-weight cycle; `floydWarshall`/`johnson`
    // return the all-pairs shortest-path matrix. Every algorithm accepts either
    // the plain array form or a `Graph<N, i32>` handle, sharing index-based
    // results and `i32` distances for both forms.
    builtins.insert(
        "bfs".to_string(),
        path_algorithm_export(
            BFS_TARGET,
            vec![path_input(unweighted_adjacency()), Type::Usize],
            usize_array(),
            false,
        ),
    );
    builtins.insert(
        "dfs".to_string(),
        path_algorithm_export(
            DFS_TARGET,
            vec![path_input(unweighted_adjacency()), Type::Usize],
            usize_array(),
            false,
        ),
    );
    builtins.insert(
        "iddfs".to_string(),
        path_algorithm_export(
            IDDFS_TARGET,
            vec![path_input(unweighted_adjacency()), Type::Usize, Type::Usize],
            usize_array(),
            false,
        ),
    );
    for (name, target, params, result) in [
        (
            "bfsInfo",
            BFS_INFO_TARGET,
            vec![path_input(unweighted_adjacency()), Type::Usize],
            "TraversalInfo",
        ),
        (
            "dfsInfo",
            DFS_INFO_TARGET,
            vec![path_input(unweighted_adjacency()), Type::Usize],
            "TraversalInfo",
        ),
        (
            "iddfsInfo",
            IDDFS_INFO_TARGET,
            vec![path_input(unweighted_adjacency()), Type::Usize, Type::Usize],
            "IddfsInfo",
        ),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(target, params, Type::Named(result.to_string()), false),
        );
    }
    for (name, fields) in [
        (
            "TraversalInfo",
            crate::builtin_interfaces::traversal_info_fields(),
        ),
        ("IddfsInfo", crate::builtin_interfaces::iddfs_info_fields()),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    for (name, target, result) in [
        (
            "findBridgesInfo",
            FIND_BRIDGES_INFO_TARGET,
            "FindBridgesInfo",
        ),
        (
            "findCutVerticesInfo",
            FIND_CUT_VERTICES_INFO_TARGET,
            "FindCutVerticesInfo",
        ),
        (
            "biconnectedComponentsInfo",
            BICONNECTED_COMPONENTS_INFO_TARGET,
            "BiconnectedComponentsInfo",
        ),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(
                target,
                vec![path_input(unweighted_adjacency())],
                Type::Named(result.to_string()),
                false,
            ),
        );
    }
    for (name, fields) in [
        (
            "ConnectivityInfo",
            crate::builtin_interfaces::connectivity_info_fields(),
        ),
        (
            "FindBridgesInfo",
            crate::builtin_interfaces::find_bridges_info_fields(),
        ),
        (
            "FindCutVerticesInfo",
            crate::builtin_interfaces::find_cut_vertices_info_fields(),
        ),
        (
            "BiconnectedComponentsInfo",
            crate::builtin_interfaces::biconnected_components_info_fields(),
        ),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    builtins.insert(
        "dijkstra".to_string(),
        path_algorithm_export(
            DIJKSTRA_TARGET,
            vec![path_input(weighted_adjacency()), Type::Usize, Type::Usize],
            path_with_distance(),
            false,
        ),
    );
    builtins.insert(
        "aStar".to_string(),
        path_algorithm_export(
            A_STAR_TARGET,
            vec![
                path_input(weighted_adjacency()),
                Type::Usize,
                Type::Usize,
                i32_array(),
            ],
            path_with_distance(),
            false,
        ),
    );
    builtins.insert(
        "dijkstraInfo".to_string(),
        path_algorithm_export(
            DIJKSTRA_INFO_TARGET,
            vec![path_input(weighted_adjacency()), Type::Usize, Type::Usize],
            Type::Named("DijkstraInfo".to_string()),
            false,
        ),
    );
    builtins.insert(
        "aStarInfo".to_string(),
        path_algorithm_export(
            A_STAR_INFO_TARGET,
            vec![
                path_input(weighted_adjacency()),
                Type::Usize,
                Type::Usize,
                i32_array(),
            ],
            Type::Named("AStarInfo".to_string()),
            false,
        ),
    );
    builtins.insert(
        "bellmanFord".to_string(),
        path_algorithm_export(
            BELLMAN_FORD_TARGET,
            vec![path_input(weighted_adjacency()), Type::Usize],
            distances_with_previous(),
            true,
        ),
    );
    builtins.insert(
        "floydWarshall".to_string(),
        path_algorithm_export(
            FLOYD_WARSHALL_TARGET,
            vec![path_input(weight_matrix())],
            weight_matrix(),
            false,
        ),
    );
    builtins.insert(
        "spfa".to_string(),
        path_algorithm_export(
            SPFA_TARGET,
            vec![path_input(weighted_adjacency()), Type::Usize],
            distances_with_previous(),
            true,
        ),
    );
    builtins.insert(
        "johnson".to_string(),
        path_algorithm_export(
            JOHNSON_TARGET,
            vec![path_input(weighted_adjacency())],
            weight_matrix(),
            false,
        ),
    );
    builtins.insert(
        "bellmanFordInfo".to_string(),
        path_algorithm_export(
            BELLMAN_FORD_INFO_TARGET,
            vec![path_input(weighted_adjacency()), Type::Usize],
            Type::Named("BellmanFordInfo".to_string()),
            false,
        ),
    );
    builtins.insert(
        "spfaInfo".to_string(),
        path_algorithm_export(
            SPFA_INFO_TARGET,
            vec![path_input(weighted_adjacency()), Type::Usize],
            Type::Named("SpfaInfo".to_string()),
            true,
        ),
    );
    builtins.insert(
        "johnsonInfo".to_string(),
        path_algorithm_export(
            JOHNSON_INFO_TARGET,
            vec![path_input(weighted_adjacency())],
            Type::Named("JohnsonInfo".to_string()),
            true,
        ),
    );
    builtins.insert(
        "floydWarshallInfo".to_string(),
        path_algorithm_export(
            FLOYD_WARSHALL_INFO_TARGET,
            vec![path_input(weight_matrix())],
            Type::Named("FloydWarshallInfo".to_string()),
            false,
        ),
    );
    for (name, fields) in [
        (
            "ShortestPathInfo",
            crate::builtin_interfaces::shortest_path_info_fields(),
        ),
        (
            "DijkstraInfo",
            crate::builtin_interfaces::dijkstra_info_fields(),
        ),
        ("AStarInfo", crate::builtin_interfaces::a_star_info_fields()),
        (
            "BellmanFordInfo",
            crate::builtin_interfaces::bellman_ford_info_fields(),
        ),
        ("SpfaInfo", crate::builtin_interfaces::spfa_info_fields()),
        (
            "JohnsonInfo",
            crate::builtin_interfaces::johnson_info_fields(),
        ),
        (
            "FloydWarshallInfo",
            crate::builtin_interfaces::floyd_warshall_info_fields(),
        ),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    builtins.insert(
        "kruskal".to_string(),
        path_algorithm_export(
            KRUSKAL_TARGET,
            vec![path_input(edge_array()), Type::Usize],
            edge_array(),
            false,
        ),
    );
    builtins.insert(
        "prim".to_string(),
        path_algorithm_export(
            PRIM_TARGET,
            vec![path_input(weighted_adjacency()), Type::Usize],
            edge_array(),
            false,
        ),
    );
    builtins.insert(
        "boruvka".to_string(),
        path_algorithm_export(
            BORUVKA_TARGET,
            vec![path_input(edge_array()), Type::Usize],
            edge_array(),
            false,
        ),
    );
    builtins.insert(
        "steinerTree".to_string(),
        path_algorithm_export(
            STEINER_TREE_TARGET,
            vec![path_input(edge_array()), Type::Usize, usize_array()],
            edge_array(),
            false,
        ),
    );
    for (name, target, params, result) in [
        (
            "kruskalInfo",
            KRUSKAL_INFO_TARGET,
            vec![path_input(edge_array()), Type::Usize],
            "KruskalInfo",
        ),
        (
            "primInfo",
            PRIM_INFO_TARGET,
            vec![path_input(weighted_adjacency()), Type::Usize],
            "PrimInfo",
        ),
        (
            "boruvkaInfo",
            BORUVKA_INFO_TARGET,
            vec![path_input(edge_array()), Type::Usize],
            "BoruvkaInfo",
        ),
        (
            "steinerTreeInfo",
            STEINER_TREE_INFO_TARGET,
            vec![path_input(edge_array()), Type::Usize, usize_array()],
            "SteinerTreeInfo",
        ),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(target, params, Type::Named(result.to_string()), false),
        );
    }
    for (name, fields) in [
        (
            "SpanningTreeInfo",
            crate::builtin_interfaces::spanning_tree_info_fields(),
        ),
        (
            "KruskalInfo",
            crate::builtin_interfaces::kruskal_info_fields(),
        ),
        ("PrimInfo", crate::builtin_interfaces::prim_info_fields()),
        (
            "BoruvkaInfo",
            crate::builtin_interfaces::boruvka_info_fields(),
        ),
        (
            "SteinerTreeInfo",
            crate::builtin_interfaces::steiner_tree_info_fields(),
        ),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    builtins.insert(
        "edmondsKarp".to_string(),
        path_algorithm_export(
            EDMONDS_KARP_TARGET,
            vec![capacity_matrix(), Type::Usize, Type::Usize],
            flow_result(),
            false,
        ),
    );
    builtins.insert(
        "dinic".to_string(),
        path_algorithm_export(
            DINIC_TARGET,
            vec![capacity_matrix(), Type::Usize, Type::Usize],
            flow_result(),
            false,
        ),
    );
    builtins.insert(
        "pushRelabel".to_string(),
        path_algorithm_export(
            PUSH_RELABEL_TARGET,
            vec![capacity_matrix(), Type::Usize, Type::Usize],
            flow_result(),
            false,
        ),
    );
    builtins.insert(
        "minCut".to_string(),
        path_algorithm_export(
            MIN_CUT_TARGET,
            vec![capacity_matrix(), Type::Usize, Type::Usize],
            cut_result(),
            false,
        ),
    );
    builtins.insert(
        "minCostMaxFlow".to_string(),
        path_algorithm_export(
            MIN_COST_MAX_FLOW_TARGET,
            vec![
                Type::Array(Box::new(Type::Tuple(vec![
                    Type::Usize,
                    Type::Usize,
                    Type::I32,
                    Type::I32,
                ]))),
                Type::Usize,
                Type::Usize,
                Type::Usize,
            ],
            min_cost_result(),
            false,
        ),
    );
    for (name, target, params, result) in [
        (
            "edmondsKarpInfo",
            EDMONDS_KARP_INFO_TARGET,
            vec![capacity_matrix(), Type::Usize, Type::Usize],
            "EdmondsKarpInfo",
        ),
        (
            "dinicInfo",
            DINIC_INFO_TARGET,
            vec![capacity_matrix(), Type::Usize, Type::Usize],
            "DinicInfo",
        ),
        (
            "pushRelabelInfo",
            PUSH_RELABEL_INFO_TARGET,
            vec![capacity_matrix(), Type::Usize, Type::Usize],
            "PushRelabelInfo",
        ),
        (
            "minCutInfo",
            MIN_CUT_INFO_TARGET,
            vec![capacity_matrix(), Type::Usize, Type::Usize],
            "MinCutInfo",
        ),
        (
            "minCostMaxFlowInfo",
            MIN_COST_MAX_FLOW_INFO_TARGET,
            vec![
                Type::Array(Box::new(Type::Tuple(vec![
                    Type::Usize,
                    Type::Usize,
                    Type::I32,
                    Type::I32,
                ]))),
                Type::Usize,
                Type::Usize,
                Type::Usize,
            ],
            "MinCostMaxFlowInfo",
        ),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(target, params, Type::Named(result.to_string()), false),
        );
    }
    for (name, fields) in [
        ("FlowInfo", crate::builtin_interfaces::flow_info_fields()),
        (
            "EdmondsKarpInfo",
            crate::builtin_interfaces::edmonds_karp_info_fields(),
        ),
        ("DinicInfo", crate::builtin_interfaces::dinic_info_fields()),
        (
            "PushRelabelInfo",
            crate::builtin_interfaces::push_relabel_info_fields(),
        ),
        (
            "MinCutInfo",
            crate::builtin_interfaces::min_cut_info_fields(),
        ),
        (
            "MinCostMaxFlowInfo",
            crate::builtin_interfaces::min_cost_max_flow_info_fields(),
        ),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    builtins.insert(
        "topologicalSortKahn".to_string(),
        path_algorithm_export(
            TOPOLOGICAL_KAHN_TARGET,
            vec![path_input(unweighted_adjacency())],
            optional_usize_array(),
            false,
        ),
    );
    builtins.insert(
        "topologicalSortDfs".to_string(),
        path_algorithm_export(
            TOPOLOGICAL_DFS_TARGET,
            vec![path_input(unweighted_adjacency())],
            optional_usize_array(),
            false,
        ),
    );
    for (name, target, result) in [
        (
            "topologicalSortKahnInfo",
            TOPOLOGICAL_KAHN_INFO_TARGET,
            "TopologicalSortKahnInfo",
        ),
        (
            "topologicalSortDfsInfo",
            TOPOLOGICAL_DFS_INFO_TARGET,
            "TopologicalSortDfsInfo",
        ),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(
                target,
                vec![path_input(unweighted_adjacency())],
                Type::Named(result.to_string()),
                false,
            ),
        );
    }
    for (name, fields) in [
        (
            "TopologicalSortInfo",
            crate::builtin_interfaces::topological_sort_info_fields(),
        ),
        (
            "TopologicalSortKahnInfo",
            crate::builtin_interfaces::topological_sort_kahn_info_fields(),
        ),
        (
            "TopologicalSortDfsInfo",
            crate::builtin_interfaces::topological_sort_dfs_info_fields(),
        ),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    builtins.insert(
        "tarjanScc".to_string(),
        path_algorithm_export(
            TARJAN_SCC_TARGET,
            vec![path_input(unweighted_adjacency())],
            nested_usize_array(),
            false,
        ),
    );
    for (name, target, result) in [
        ("tarjanSccInfo", TARJAN_SCC_INFO_TARGET, "TarjanSccInfo"),
        (
            "kosarajuSccInfo",
            KOSARAJU_SCC_INFO_TARGET,
            "KosarajuSccInfo",
        ),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(
                target,
                vec![path_input(unweighted_adjacency())],
                Type::Named(result.to_string()),
                false,
            ),
        );
    }
    for (name, fields) in [
        ("SccInfo", crate::builtin_interfaces::scc_info_fields()),
        (
            "TarjanSccInfo",
            crate::builtin_interfaces::tarjan_scc_info_fields(),
        ),
        (
            "KosarajuSccInfo",
            crate::builtin_interfaces::kosaraju_scc_info_fields(),
        ),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    builtins.insert(
        "kosarajuScc".to_string(),
        path_algorithm_export(
            KOSARAJU_SCC_TARGET,
            vec![path_input(unweighted_adjacency())],
            nested_usize_array(),
            false,
        ),
    );
    builtins.insert(
        "fleuryEulerian".to_string(),
        path_algorithm_export(
            FLEURY_EULERIAN_TARGET,
            vec![path_input(unweighted_adjacency())],
            optional_usize_array(),
            false,
        ),
    );
    builtins.insert(
        "hierholzerEulerian".to_string(),
        path_algorithm_export(
            HIERHOLZER_EULERIAN_TARGET,
            vec![path_input(unweighted_adjacency())],
            optional_usize_array(),
            false,
        ),
    );
    for (name, target, result) in [
        (
            "fleuryEulerianInfo",
            FLEURY_EULERIAN_INFO_TARGET,
            "FleuryEulerianInfo",
        ),
        (
            "hierholzerEulerianInfo",
            HIERHOLZER_EULERIAN_INFO_TARGET,
            "HierholzerEulerianInfo",
        ),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(
                target,
                vec![path_input(unweighted_adjacency())],
                Type::Named(result.to_string()),
                false,
            ),
        );
    }
    for (name, fields) in [
        (
            "EulerianInfo",
            crate::builtin_interfaces::eulerian_info_fields(),
        ),
        (
            "FleuryEulerianInfo",
            crate::builtin_interfaces::fleury_eulerian_info_fields(),
        ),
        (
            "HierholzerEulerianInfo",
            crate::builtin_interfaces::hierholzer_eulerian_info_fields(),
        ),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    builtins.insert(
        "findBridges".to_string(),
        path_algorithm_export(
            FIND_BRIDGES_TARGET,
            vec![path_input(unweighted_adjacency())],
            pair_array(),
            false,
        ),
    );
    builtins.insert(
        "findCutVertices".to_string(),
        path_algorithm_export(
            FIND_CUT_VERTICES_TARGET,
            vec![path_input(unweighted_adjacency())],
            usize_array(),
            false,
        ),
    );
    builtins.insert(
        "biconnectedComponents".to_string(),
        path_algorithm_export(
            BICONNECTED_COMPONENTS_TARGET,
            vec![path_input(unweighted_adjacency())],
            nested_pair_array(),
            false,
        ),
    );
    builtins.insert(
        "edmondsBlossom".to_string(),
        path_algorithm_export(
            EDMONDS_BLOSSOM_TARGET,
            vec![unweighted_adjacency()],
            pair_array(),
            false,
        ),
    );
    builtins.insert(
        "hungarian".to_string(),
        path_algorithm_export(
            HUNGARIAN_TARGET,
            vec![capacity_matrix()],
            Type::Tuple(vec![Type::I32, pair_array()]),
            false,
        ),
    );
    for (name, target, params, result) in [
        (
            "edmondsBlossomInfo",
            EDMONDS_BLOSSOM_INFO_TARGET,
            vec![path_input(unweighted_adjacency())],
            "EdmondsBlossomInfo",
        ),
        (
            "hungarianInfo",
            HUNGARIAN_INFO_TARGET,
            vec![capacity_matrix()],
            "HungarianInfo",
        ),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(target, params, Type::Named(result.to_string()), false),
        );
    }
    for (name, fields) in [
        (
            "MatchingInfo",
            crate::builtin_interfaces::matching_info_fields(),
        ),
        (
            "EdmondsBlossomInfo",
            crate::builtin_interfaces::edmonds_blossom_info_fields(),
        ),
        (
            "HungarianInfo",
            crate::builtin_interfaces::hungarian_info_fields(),
        ),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    for (name, target) in [
        ("mergeSort", MERGE_SORT_TARGET),
        ("quickSort", QUICK_SORT_TARGET),
        ("heapSort", HEAP_SORT_TARGET),
        ("radixSort", RADIX_SORT_TARGET),
        ("bucketSort", BUCKET_SORT_TARGET),
        ("timSort", TIM_SORT_TARGET),
        ("insertionSort", INSERTION_SORT_TARGET),
        ("shellSort", SHELL_SORT_TARGET),
        ("selectionSort", SELECTION_SORT_TARGET),
        ("bubbleSort", BUBBLE_SORT_TARGET),
        ("shakerSort", SHAKER_SORT_TARGET),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(target, vec![i32_array()], i32_array(), false),
        );
    }
    builtins.insert(
        "kmpSearchInfo".to_string(),
        path_algorithm_export(
            KMP_SEARCH_INFO_TARGET,
            vec![Type::Str, Type::Str],
            Type::Named("KmpSearchInfo".to_string()),
            false,
        ),
    );
    builtins.insert(
        "rabinKarpInfo".to_string(),
        path_algorithm_export(
            RABIN_KARP_INFO_TARGET,
            vec![Type::Str, Type::Str],
            Type::Named("RabinKarpInfo".to_string()),
            false,
        ),
    );
    builtins.insert(
        "boyerMooreInfo".to_string(),
        path_algorithm_export(
            BOYER_MOORE_INFO_TARGET,
            vec![Type::Str, Type::Str],
            Type::Named("BoyerMooreInfo".to_string()),
            false,
        ),
    );
    builtins.insert(
        "ahoCorasickInfo".to_string(),
        path_algorithm_export(
            AHO_CORASICK_INFO_TARGET,
            vec![Type::Str, Type::Array(Box::new(Type::Str))],
            Type::Named("AhoCorasickInfo".to_string()),
            false,
        ),
    );
    builtins.insert(
        "levenshteinInfo".to_string(),
        path_algorithm_export(
            LEVENSHTEIN_INFO_TARGET,
            vec![Type::Str, Type::Str],
            Type::Named("EditDistanceInfo".to_string()),
            false,
        ),
    );
    builtins.insert(
        "RabinKarpInfo".to_string(),
        ExportInfo {
            target: "RabinKarpInfo".to_string(),
            ty: Type::Named("RabinKarpInfo".to_string()),
            interface_fields: Some(crate::builtin_interfaces::rabin_karp_info_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "BoyerMooreInfo".to_string(),
        ExportInfo {
            target: "BoyerMooreInfo".to_string(),
            ty: Type::Named("BoyerMooreInfo".to_string()),
            interface_fields: Some(crate::builtin_interfaces::boyer_moore_info_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "AhoCorasickInfo".to_string(),
        ExportInfo {
            target: "AhoCorasickInfo".to_string(),
            ty: Type::Named("AhoCorasickInfo".to_string()),
            interface_fields: Some(crate::builtin_interfaces::aho_corasick_info_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "EditDistanceInfo".to_string(),
        ExportInfo {
            target: "EditDistanceInfo".to_string(),
            ty: Type::Named("EditDistanceInfo".to_string()),
            interface_fields: Some(crate::builtin_interfaces::edit_distance_info_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    for (name, fields) in [
        (
            "StringSearchInfo",
            crate::builtin_interfaces::string_search_info_fields(),
        ),
        (
            "KmpSearchInfo",
            crate::builtin_interfaces::kmp_search_info_fields(),
        ),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    builtins.insert(
        "bubbleSortInfo".to_string(),
        path_algorithm_export(
            BUBBLE_SORT_INFO_TARGET,
            vec![i32_array()],
            Type::Named("BubbleSortInfo".to_string()),
            false,
        ),
    );
    builtins.insert(
        "SortInfo".to_string(),
        ExportInfo {
            target: "SortInfo".to_string(),
            ty: Type::Named("SortInfo".to_string()),
            interface_fields: Some(crate::builtin_interfaces::sort_info_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "BubbleSortInfo".to_string(),
        ExportInfo {
            target: "BubbleSortInfo".to_string(),
            ty: Type::Named("BubbleSortInfo".to_string()),
            interface_fields: Some(crate::builtin_interfaces::bubble_sort_info_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "countingSort".to_string(),
        path_algorithm_export(
            COUNTING_SORT_TARGET,
            vec![i32_array(), Type::I32],
            i32_array(),
            false,
        ),
    );
    for (name, target) in [
        ("binarySearch", BINARY_SEARCH_TARGET),
        ("interpolationSearch", INTERPOLATION_SEARCH_TARGET),
        ("exponentialSearch", EXPONENTIAL_SEARCH_TARGET),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(
                target,
                vec![i32_array(), Type::I32],
                Type::Optional(Box::new(Type::Usize)),
                false,
            ),
        );
    }
    builtins.insert(
        "quickselect".to_string(),
        path_algorithm_export(
            QUICKSELECT_TARGET,
            vec![i32_array(), Type::Usize],
            Type::Optional(Box::new(Type::I32)),
            false,
        ),
    );
    for (name, target, result) in [
        ("binarySearchInfo", BINARY_SEARCH_INFO_TARGET, "SearchInfo"),
        (
            "interpolationSearchInfo",
            INTERPOLATION_SEARCH_INFO_TARGET,
            "InterpolationSearchInfo",
        ),
        (
            "exponentialSearchInfo",
            EXPONENTIAL_SEARCH_INFO_TARGET,
            "ExponentialSearchInfo",
        ),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(
                target,
                vec![i32_array(), Type::I32],
                Type::Named(result.to_string()),
                false,
            ),
        );
    }
    builtins.insert(
        "quickselectInfo".to_string(),
        path_algorithm_export(
            QUICKSELECT_INFO_TARGET,
            vec![i32_array(), Type::Usize],
            Type::Named("SelectionInfo".to_string()),
            false,
        ),
    );
    for (name, fields) in [
        (
            "SearchInfo",
            crate::builtin_interfaces::search_info_fields(),
        ),
        (
            "InterpolationSearchInfo",
            crate::builtin_interfaces::interpolation_search_info_fields(),
        ),
        (
            "ExponentialSearchInfo",
            crate::builtin_interfaces::exponential_search_info_fields(),
        ),
        (
            "SelectionInfo",
            crate::builtin_interfaces::selection_info_fields(),
        ),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: name.to_string(),
                ty: Type::Named(name.to_string()),
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    for (name, target) in [
        ("kmpSearch", KMP_SEARCH_TARGET),
        ("rabinKarp", RABIN_KARP_TARGET),
        ("boyerMoore", BOYER_MOORE_TARGET),
    ] {
        builtins.insert(
            name.to_string(),
            path_algorithm_export(target, vec![Type::Str, Type::Str], usize_array(), false),
        );
    }
    builtins.insert(
        "zAlgorithm".to_string(),
        path_algorithm_export(Z_ALGORITHM_TARGET, vec![Type::Str], usize_array(), false),
    );
    builtins.insert(
        "zAlgorithmInfo".to_string(),
        path_algorithm_export(
            Z_ALGORITHM_INFO_TARGET,
            vec![Type::Str],
            Type::Named("ZAlgorithmInfo".to_string()),
            false,
        ),
    );
    builtins.insert(
        "ZAlgorithmInfo".to_string(),
        ExportInfo {
            target: "ZAlgorithmInfo".to_string(),
            ty: Type::Named("ZAlgorithmInfo".to_string()),
            interface_fields: Some(crate::builtin_interfaces::z_algorithm_info_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "ahoCorasick".to_string(),
        path_algorithm_export(
            AHO_CORASICK_TARGET,
            vec![Type::Str, Type::Array(Box::new(Type::Str))],
            pair_array(),
            false,
        ),
    );
    builtins.insert(
        "levenshtein".to_string(),
        path_algorithm_export(
            LEVENSHTEIN_TARGET,
            vec![Type::Str, Type::Str],
            Type::Usize,
            false,
        ),
    );
    builtins.insert(
        "AlgorithmError".to_string(),
        ExportInfo {
            target: "AlgorithmError".to_string(),
            ty: algorithm_error(),
            interface_fields: Some(algorithm_error_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "UnionFind".to_string(),
        ExportInfo {
            target: UNION_FIND_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Named("UnionFind".to_string())),
            },
            interface_fields: Some(union_find_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "BinaryHeap".to_string(),
        ExportInfo {
            target: BINARY_HEAP_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![],
                ret: Box::new(Type::Named("BinaryHeap".to_string())),
            },
            interface_fields: Some(binary_heap_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "BinomialHeap".to_string(),
        ExportInfo {
            target: BINOMIAL_HEAP_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![],
                ret: Box::new(Type::Named("BinomialHeap".to_string())),
            },
            interface_fields: Some(binomial_heap_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "Counter".to_string(),
        ExportInfo {
            target: COUNTER_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![],
                ret: Box::new(Type::Named("Counter".to_string())),
            },
            interface_fields: Some(counter_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "Deque".to_string(),
        ExportInfo {
            target: DEQUE_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![],
                ret: Box::new(Type::Named("Deque".to_string())),
            },
            interface_fields: Some(deque_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "FenwickTree".to_string(),
        ExportInfo {
            target: FENWICK_TREE_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Named("FenwickTree".to_string())),
            },
            interface_fields: Some(fenwick_tree_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "SegmentTree".to_string(),
        ExportInfo {
            target: SEGMENT_TREE_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Array(Box::new(Type::I32))],
                ret: Box::new(Type::Named("SegmentTree".to_string())),
            },
            interface_fields: Some(segment_tree_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "SparseTable".to_string(),
        ExportInfo {
            target: SPARSE_TABLE_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Array(Box::new(Type::I32))],
                ret: Box::new(Type::Named("SparseTable".to_string())),
            },
            interface_fields: Some(sparse_table_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "SegmentTreeLazy".to_string(),
        ExportInfo {
            target: SEGMENT_TREE_LAZY_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Array(Box::new(Type::I32))],
                ret: Box::new(Type::Named("SegmentTreeLazy".to_string())),
            },
            interface_fields: Some(segment_tree_lazy_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "BitSet".to_string(),
        ExportInfo {
            target: BIT_SET_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Named("BitSet".to_string())),
            },
            interface_fields: Some(bit_set_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "LinkedList".to_string(),
        ExportInfo {
            target: LINKED_LIST_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![],
                ret: Box::new(Type::Named("LinkedList".to_string())),
            },
            interface_fields: Some(linked_list_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "DoubleLinkedList".to_string(),
        ExportInfo {
            target: DOUBLE_LINKED_LIST_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![],
                ret: Box::new(Type::Named("DoubleLinkedList".to_string())),
            },
            interface_fields: Some(double_linked_list_interface_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    for (name, target, fields) in [
        ("AvlTree", AVL_TREE_NEW_TARGET, avl_tree_interface_fields()),
        (
            "RedBlackTree",
            RED_BLACK_TREE_NEW_TARGET,
            red_black_tree_interface_fields(),
        ),
        (
            "SplayTree",
            SPLAY_TREE_NEW_TARGET,
            splay_tree_interface_fields(),
        ),
        ("Treap", TREAP_NEW_TARGET, treap_interface_fields()),
        (
            "SortedSet",
            SORTED_SET_NEW_TARGET,
            sorted_set_interface_fields(),
        ),
        (
            "SkipList",
            SKIP_LIST_NEW_TARGET,
            skip_list_interface_fields(),
        ),
        (
            "SortedMap",
            SORTED_MAP_NEW_TARGET,
            sorted_map_interface_fields(),
        ),
        ("Graph", GRAPH_NEW_TARGET, graph_interface_fields()),
        ("Trie", TRIE_NEW_TARGET, trie_interface_fields()),
    ] {
        builtins.insert(
            name.to_string(),
            ExportInfo {
                target: target.to_string(),
                ty: Type::Function {
                    params: vec![],
                    ret: Box::new(Type::Named(name.to_string())),
                },
                interface_fields: Some(fields),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![],
            },
        );
    }
    builtins
}

/// Returns all types with their interface fields for registration in `self.interfaces`.
pub fn algorithm_interface_fields() -> Vec<(String, Vec<Field>)> {
    vec![
        ("UnionFind".to_string(), union_find_interface_fields()),
        ("BinaryHeap".to_string(), binary_heap_interface_fields()),
        ("BinomialHeap".to_string(), binomial_heap_interface_fields()),
        ("Counter".to_string(), counter_interface_fields()),
        ("Deque".to_string(), deque_interface_fields()),
        ("FenwickTree".to_string(), fenwick_tree_interface_fields()),
        ("SegmentTree".to_string(), segment_tree_interface_fields()),
        ("SparseTable".to_string(), sparse_table_interface_fields()),
        (
            "SegmentTreeLazy".to_string(),
            segment_tree_lazy_interface_fields(),
        ),
        ("BitSet".to_string(), bit_set_interface_fields()),
        ("LinkedList".to_string(), linked_list_interface_fields()),
        (
            "DoubleLinkedList".to_string(),
            double_linked_list_interface_fields(),
        ),
        ("AvlTree".to_string(), avl_tree_interface_fields()),
        (
            "RedBlackTree".to_string(),
            red_black_tree_interface_fields(),
        ),
        ("SplayTree".to_string(), splay_tree_interface_fields()),
        ("Treap".to_string(), treap_interface_fields()),
        ("SortedSet".to_string(), sorted_set_interface_fields()),
        ("SkipList".to_string(), skip_list_interface_fields()),
        ("SortedMap".to_string(), sorted_map_interface_fields()),
        ("Graph".to_string(), graph_interface_fields()),
        ("Trie".to_string(), trie_interface_fields()),
        ("SuffixTree".to_string(), suffix_tree_interface_fields()),
        ("Lca".to_string(), lca_interface_fields()),
        ("Hld".to_string(), hld_interface_fields()),
        ("Centroid".to_string(), centroid_interface_fields()),
        ("BloomFilter".to_string(), bloom_filter_interface_fields()),
        ("AlgorithmError".to_string(), algorithm_error_fields()),
    ]
}

/// Maps a type name and method to its runtime target constant.
pub fn algorithm_method_target(type_name: &str, method: &str) -> Option<&'static str> {
    match (type_name, method) {
        ("UnionFind", "find") => Some(UNION_FIND_FIND_TARGET),
        ("UnionFind", "union") => Some(UNION_FIND_UNION_TARGET),
        ("UnionFind", "connected") => Some(UNION_FIND_CONNECTED_TARGET),
        ("UnionFind", "setCount") => Some(UNION_FIND_SET_COUNT_TARGET),
        ("BinaryHeap", "push") => Some(BINARY_HEAP_PUSH_TARGET),
        ("BinaryHeap", "pop") => Some(BINARY_HEAP_POP_TARGET),
        ("BinaryHeap", "peek") => Some(BINARY_HEAP_PEEK_TARGET),
        ("BinaryHeap", "len") => Some(BINARY_HEAP_LEN_TARGET),
        ("BinaryHeap", "isEmpty") => Some(BINARY_HEAP_IS_EMPTY_TARGET),
        ("BinaryHeap", "clear") => Some(BINARY_HEAP_CLEAR_TARGET),
        ("BinomialHeap", "push") => Some(BINOMIAL_HEAP_PUSH_TARGET),
        ("BinomialHeap", "pop") => Some(BINOMIAL_HEAP_POP_TARGET),
        ("BinomialHeap", "peek") => Some(BINOMIAL_HEAP_PEEK_TARGET),
        ("BinomialHeap", "len") => Some(BINOMIAL_HEAP_LEN_TARGET),
        ("BinomialHeap", "isEmpty") => Some(BINOMIAL_HEAP_IS_EMPTY_TARGET),
        ("BinomialHeap", "clear") => Some(BINOMIAL_HEAP_CLEAR_TARGET),
        ("Counter", "add") => Some(COUNTER_ADD_TARGET),
        ("Counter", "remove") => Some(COUNTER_REMOVE_TARGET),
        ("Counter", "count") => Some(COUNTER_COUNT_TARGET),
        ("Counter", "mostCommon") => Some(COUNTER_MOST_COMMON_TARGET),
        ("Counter", "total") => Some(COUNTER_TOTAL_TARGET),
        ("Counter", "unique") => Some(COUNTER_UNIQUE_TARGET),
        ("Counter", "isEmpty") => Some(COUNTER_IS_EMPTY_TARGET),
        ("Counter", "clear") => Some(COUNTER_CLEAR_TARGET),
        ("Deque", "pushFront") => Some(DEQUE_PUSH_FRONT_TARGET),
        ("Deque", "pushBack") => Some(DEQUE_PUSH_BACK_TARGET),
        ("Deque", "popFront") => Some(DEQUE_POP_FRONT_TARGET),
        ("Deque", "popBack") => Some(DEQUE_POP_BACK_TARGET),
        ("Deque", "peekFront") => Some(DEQUE_PEEK_FRONT_TARGET),
        ("Deque", "peekBack") => Some(DEQUE_PEEK_BACK_TARGET),
        ("Deque", "len") => Some(DEQUE_LEN_TARGET),
        ("Deque", "isEmpty") => Some(DEQUE_IS_EMPTY_TARGET),
        ("Deque", "clear") => Some(DEQUE_CLEAR_TARGET),
        ("FenwickTree", "add") => Some(FENWICK_TREE_ADD_TARGET),
        ("FenwickTree", "sum") => Some(FENWICK_TREE_SUM_TARGET),
        ("FenwickTree", "len") => Some(FENWICK_TREE_LEN_TARGET),
        ("FenwickTree", "isEmpty") => Some(FENWICK_TREE_IS_EMPTY_TARGET),
        ("BubbleSort", "step") => Some(BUBBLE_SORT_STEP_TARGET),
        ("BubbleSort", "run") => Some(BUBBLE_SORT_RUN_TARGET),
        ("BubbleSort", "values") => Some(BUBBLE_SORT_VALUES_TARGET),
        ("BubbleSort", "done") => Some(BUBBLE_SORT_DONE_TARGET),
        ("BubbleSort", "left") => Some(BUBBLE_SORT_LEFT_TARGET),
        ("BubbleSort", "right") => Some(BUBBLE_SORT_RIGHT_TARGET),
        ("BubbleSort", "swapped") => Some(BUBBLE_SORT_SWAPPED_TARGET),
        ("BubbleSort", "pass") => Some(BUBBLE_SORT_PASS_TARGET),
        ("BubbleSort", "comparisons") => Some(BUBBLE_SORT_COMPARISONS_TARGET),
        ("BubbleSort", "swaps") => Some(BUBBLE_SORT_SWAPS_TARGET),
        ("BubbleSort", "reset") => Some(BUBBLE_SORT_RESET_TARGET),
        ("SegmentTree", "update") => Some(SEGMENT_TREE_UPDATE_TARGET),
        ("SegmentTree", "query") => Some(SEGMENT_TREE_QUERY_TARGET),
        ("SegmentTree", "len") => Some(SEGMENT_TREE_LEN_TARGET),
        ("SegmentTree", "isEmpty") => Some(SEGMENT_TREE_IS_EMPTY_TARGET),
        ("SparseTable", "query") => Some(SPARSE_TABLE_QUERY_TARGET),
        ("SparseTable", "len") => Some(SPARSE_TABLE_LEN_TARGET),
        ("SparseTable", "isEmpty") => Some(SPARSE_TABLE_IS_EMPTY_TARGET),
        ("SegmentTreeLazy", "updateRange") => Some(SEGMENT_TREE_LAZY_UPDATE_RANGE_TARGET),
        ("SegmentTreeLazy", "query") => Some(SEGMENT_TREE_LAZY_QUERY_TARGET),
        ("SegmentTreeLazy", "len") => Some(SEGMENT_TREE_LAZY_LEN_TARGET),
        ("SegmentTreeLazy", "isEmpty") => Some(SEGMENT_TREE_LAZY_IS_EMPTY_TARGET),
        ("BitSet", "set") => Some(BIT_SET_SET_TARGET),
        ("BitSet", "flip") => Some(BIT_SET_FLIP_TARGET),
        ("BitSet", "clear") => Some(BIT_SET_CLEAR_TARGET),
        ("BitSet", "get") => Some(BIT_SET_GET_TARGET),
        ("BitSet", "count") => Some(BIT_SET_COUNT_TARGET),
        ("BitSet", "isEmpty") => Some(BIT_SET_IS_EMPTY_TARGET),
        ("BitSet", "isSubset") => Some(BIT_SET_IS_SUBSET_TARGET),
        ("BitSet", "isSuperset") => Some(BIT_SET_IS_SUPERSET_TARGET),
        ("BitSet", "union") => Some(BIT_SET_UNION_TARGET),
        ("BitSet", "intersection") => Some(BIT_SET_INTERSECTION_TARGET),
        ("BitSet", "difference") => Some(BIT_SET_DIFFERENCE_TARGET),
        ("BitSet", "complement") => Some(BIT_SET_COMPLEMENT_TARGET),
        ("LinkedList", "pushFront") => Some(LINKED_LIST_PUSH_FRONT_TARGET),
        ("LinkedList", "pushBack") => Some(LINKED_LIST_PUSH_BACK_TARGET),
        ("LinkedList", "popFront") => Some(LINKED_LIST_POP_FRONT_TARGET),
        ("LinkedList", "popBack") => Some(LINKED_LIST_POP_BACK_TARGET),
        ("LinkedList", "front") => Some(LINKED_LIST_FRONT_TARGET),
        ("LinkedList", "back") => Some(LINKED_LIST_BACK_TARGET),
        ("LinkedList", "len") => Some(LINKED_LIST_LEN_TARGET),
        ("LinkedList", "isEmpty") => Some(LINKED_LIST_IS_EMPTY_TARGET),
        ("LinkedList", "clear") => Some(LINKED_LIST_CLEAR_TARGET),
        ("DoubleLinkedList", "pushFront") => Some(DOUBLE_LINKED_LIST_PUSH_FRONT_TARGET),
        ("DoubleLinkedList", "pushBack") => Some(DOUBLE_LINKED_LIST_PUSH_BACK_TARGET),
        ("DoubleLinkedList", "popFront") => Some(DOUBLE_LINKED_LIST_POP_FRONT_TARGET),
        ("DoubleLinkedList", "popBack") => Some(DOUBLE_LINKED_LIST_POP_BACK_TARGET),
        ("DoubleLinkedList", "front") => Some(DOUBLE_LINKED_LIST_FRONT_TARGET),
        ("DoubleLinkedList", "back") => Some(DOUBLE_LINKED_LIST_BACK_TARGET),
        ("DoubleLinkedList", "len") => Some(DOUBLE_LINKED_LIST_LEN_TARGET),
        ("DoubleLinkedList", "isEmpty") => Some(DOUBLE_LINKED_LIST_IS_EMPTY_TARGET),
        ("DoubleLinkedList", "clear") => Some(DOUBLE_LINKED_LIST_CLEAR_TARGET),
        ("AvlTree", "insert") => Some(AVL_TREE_INSERT_TARGET),
        ("AvlTree", "contains") => Some(AVL_TREE_CONTAINS_TARGET),
        ("AvlTree", "len") => Some(AVL_TREE_LEN_TARGET),
        ("AvlTree", "isEmpty") => Some(AVL_TREE_IS_EMPTY_TARGET),
        ("RedBlackTree", "insert") => Some(RED_BLACK_TREE_INSERT_TARGET),
        ("RedBlackTree", "contains") => Some(RED_BLACK_TREE_CONTAINS_TARGET),
        ("RedBlackTree", "len") => Some(RED_BLACK_TREE_LEN_TARGET),
        ("RedBlackTree", "isEmpty") => Some(RED_BLACK_TREE_IS_EMPTY_TARGET),
        ("SplayTree", "insert") => Some(SPLAY_TREE_INSERT_TARGET),
        ("SplayTree", "contains") => Some(SPLAY_TREE_CONTAINS_TARGET),
        ("SplayTree", "len") => Some(SPLAY_TREE_LEN_TARGET),
        ("SplayTree", "isEmpty") => Some(SPLAY_TREE_IS_EMPTY_TARGET),
        ("Treap", "insert") => Some(TREAP_INSERT_TARGET),
        ("Treap", "contains") => Some(TREAP_CONTAINS_TARGET),
        ("Treap", "len") => Some(TREAP_LEN_TARGET),
        ("Treap", "isEmpty") => Some(TREAP_IS_EMPTY_TARGET),
        ("SortedSet", "insert") => Some(SORTED_SET_INSERT_TARGET),
        ("SortedSet", "remove") => Some(SORTED_SET_REMOVE_TARGET),
        ("SortedSet", "contains") => Some(SORTED_SET_CONTAINS_TARGET),
        ("SortedSet", "min") => Some(SORTED_SET_MIN_TARGET),
        ("SortedSet", "max") => Some(SORTED_SET_MAX_TARGET),
        ("SortedSet", "len") => Some(SORTED_SET_LEN_TARGET),
        ("SortedSet", "isEmpty") => Some(SORTED_SET_IS_EMPTY_TARGET),
        ("SortedSet", "clear") => Some(SORTED_SET_CLEAR_TARGET),
        ("SkipList", "insert") => Some(SKIP_LIST_INSERT_TARGET),
        ("SkipList", "remove") => Some(SKIP_LIST_REMOVE_TARGET),
        ("SkipList", "contains") => Some(SKIP_LIST_CONTAINS_TARGET),
        ("SkipList", "min") => Some(SKIP_LIST_MIN_TARGET),
        ("SkipList", "max") => Some(SKIP_LIST_MAX_TARGET),
        ("SkipList", "len") => Some(SKIP_LIST_LEN_TARGET),
        ("SkipList", "isEmpty") => Some(SKIP_LIST_IS_EMPTY_TARGET),
        ("SkipList", "clear") => Some(SKIP_LIST_CLEAR_TARGET),
        ("SortedMap", "set") => Some(SORTED_MAP_SET_TARGET),
        ("SortedMap", "get") => Some(SORTED_MAP_GET_TARGET),
        ("SortedMap", "has") => Some(SORTED_MAP_HAS_TARGET),
        ("SortedMap", "delete") => Some(SORTED_MAP_DELETE_TARGET),
        ("SortedMap", "min") => Some(SORTED_MAP_MIN_TARGET),
        ("SortedMap", "max") => Some(SORTED_MAP_MAX_TARGET),
        ("SortedMap", "len") => Some(SORTED_MAP_LEN_TARGET),
        ("SortedMap", "isEmpty") => Some(SORTED_MAP_IS_EMPTY_TARGET),
        ("SortedMap", "clear") => Some(SORTED_MAP_CLEAR_TARGET),
        ("Graph", "addEdge") => Some(GRAPH_ADD_EDGE_TARGET),
        ("Graph", "addNode") => Some(GRAPH_ADD_NODE_TARGET),
        ("Graph", "removeNode") => Some(GRAPH_REMOVE_NODE_TARGET),
        ("Graph", "removeEdge") => Some(GRAPH_REMOVE_EDGE_TARGET),
        ("Graph", "hasNode") => Some(GRAPH_HAS_NODE_TARGET),
        ("Graph", "hasEdge") => Some(GRAPH_HAS_EDGE_TARGET),
        ("Graph", "edge") => Some(GRAPH_EDGE_TARGET),
        ("Graph", "neighbors") => Some(GRAPH_NEIGHBORS_TARGET),
        ("Graph", "degree") => Some(GRAPH_DEGREE_TARGET),
        ("Graph", "nodeCount") => Some(GRAPH_NODE_COUNT_TARGET),
        ("Graph", "edgeCount") => Some(GRAPH_EDGE_COUNT_TARGET),
        ("Graph", "isEmpty") => Some(GRAPH_IS_EMPTY_TARGET),
        ("Graph", "nodes") => Some(GRAPH_NODES_TARGET),
        ("Graph", "edgesSources") => Some(GRAPH_EDGES_SOURCES_TARGET),
        ("Graph", "edgesTargets") => Some(GRAPH_EDGES_TARGETS_TARGET),
        ("Graph", "edgesWeights") => Some(GRAPH_EDGES_WEIGHTS_TARGET),
        ("Graph", "reverse") => Some(GRAPH_REVERSE_TARGET),
        ("Graph", "toDot") => Some(GRAPH_TO_DOT_TARGET),
        ("Graph", "toString") => Some(GRAPH_TO_STRING_TARGET),
        ("Trie", "insert") => Some(TRIE_INSERT_TARGET),
        ("Trie", "search") => Some(TRIE_SEARCH_TARGET),
        ("Trie", "startsWith") => Some(TRIE_STARTS_WITH_TARGET),
        ("Trie", "len") => Some(TRIE_LEN_TARGET),
        ("Trie", "isEmpty") => Some(TRIE_IS_EMPTY_TARGET),
        ("Trie", "clear") => Some(TRIE_CLEAR_TARGET),
        ("SuffixTree", "getSuffixArray") => Some(SUFFIX_TREE_GET_SUFFIX_ARRAY_TARGET),
        ("Lca", "query") => Some(LCA_QUERY_TARGET),
        ("Hld", "queryPath") => Some(HLD_QUERY_PATH_TARGET),
        ("Hld", "position") => Some(HLD_POSITION_TARGET),
        ("Hld", "head") => Some(HLD_HEAD_TARGET),
        ("Centroid", "parentOf") => Some(CENTROID_PARENT_OF_TARGET),
        ("Centroid", "depth") => Some(CENTROID_DEPTH_TARGET),
        ("BloomFilter", "insert") => Some(BLOOM_FILTER_INSERT_TARGET),
        ("BloomFilter", "contains") => Some(BLOOM_FILTER_CONTAINS_TARGET),
        _ => None,
    }
}

/// Returns whether a synchronous native algorithm method can raise a catchable `Error`.
pub fn algorithm_method_throws(_type_name: &str, _method: &str) -> bool {
    false
}

/// Returns parameter names for a given method, for LSP signature help.
pub fn algorithm_method_parameter_names(
    type_name: &str,
    method: &str,
) -> Option<&'static [&'static str]> {
    match (type_name, method) {
        ("UnionFind", "find") => Some(&["x"]),
        ("UnionFind", "union") => Some(&["x", "y"]),
        ("UnionFind", "connected") => Some(&["x", "y"]),
        ("UnionFind", "setCount") => Some(&[]),
        ("BinaryHeap", "push") => Some(&["item"]),
        ("BinaryHeap", "pop") => Some(&[]),
        ("BinaryHeap", "peek") => Some(&[]),
        ("BinaryHeap", "len") => Some(&[]),
        ("BinaryHeap", "isEmpty") => Some(&[]),
        ("BinaryHeap", "clear") => Some(&[]),
        ("BinomialHeap", "push") => Some(&["item"]),
        ("BinomialHeap", "pop") => Some(&[]),
        ("BinomialHeap", "peek") => Some(&[]),
        ("BinomialHeap", "len") => Some(&[]),
        ("BinomialHeap", "isEmpty") => Some(&[]),
        ("BinomialHeap", "clear") => Some(&[]),
        ("Counter", "add") => Some(&["item", "count"]),
        ("Counter", "remove") => Some(&["item", "count"]),
        ("Counter", "count") => Some(&["item"]),
        ("Counter", "mostCommon") => Some(&["k"]),
        ("Counter", "total") => Some(&[]),
        ("Counter", "unique") => Some(&[]),
        ("Counter", "isEmpty") => Some(&[]),
        ("Counter", "clear") => Some(&[]),
        ("Deque", "pushFront") => Some(&["item"]),
        ("Deque", "pushBack") => Some(&["item"]),
        ("Deque", "popFront") => Some(&[]),
        ("Deque", "popBack") => Some(&[]),
        ("Deque", "peekFront") => Some(&[]),
        ("Deque", "peekBack") => Some(&[]),
        ("Deque", "len") => Some(&[]),
        ("Deque", "isEmpty") => Some(&[]),
        ("Deque", "clear") => Some(&[]),
        ("FenwickTree", "add") => Some(&["index", "delta"]),
        ("FenwickTree", "sum") => Some(&["index"]),
        ("FenwickTree", "len") => Some(&[]),
        ("FenwickTree", "isEmpty") => Some(&[]),
        ("BubbleSort", "step") => Some(&[]),
        ("BubbleSort", "run") => Some(&[]),
        ("BubbleSort", "values") => Some(&[]),
        ("BubbleSort", "done") => Some(&[]),
        ("BubbleSort", "left") => Some(&[]),
        ("BubbleSort", "right") => Some(&[]),
        ("BubbleSort", "swapped") => Some(&[]),
        ("BubbleSort", "pass") => Some(&[]),
        ("BubbleSort", "comparisons") => Some(&[]),
        ("BubbleSort", "swaps") => Some(&[]),
        ("BubbleSort", "reset") => Some(&[]),
        ("SegmentTree", "update") => Some(&["index", "value"]),
        ("SegmentTree", "query") => Some(&["from", "to"]),
        ("SegmentTree", "len") => Some(&[]),
        ("SegmentTree", "isEmpty") => Some(&[]),
        ("SparseTable", "query") => Some(&["from", "to"]),
        ("SparseTable", "len") => Some(&[]),
        ("SparseTable", "isEmpty") => Some(&[]),
        ("SegmentTreeLazy", "updateRange") => Some(&["from", "to", "delta"]),
        ("SegmentTreeLazy", "query") => Some(&["from", "to"]),
        ("SegmentTreeLazy", "len") => Some(&[]),
        ("SegmentTreeLazy", "isEmpty") => Some(&[]),
        ("BitSet", "set") => Some(&["index", "value"]),
        ("BitSet", "flip") => Some(&["index"]),
        ("BitSet", "clear") => Some(&[]),
        ("BitSet", "get") => Some(&["index"]),
        ("BitSet", "count") => Some(&[]),
        ("BitSet", "isEmpty") => Some(&[]),
        ("BitSet", "isSubset") => Some(&["other"]),
        ("BitSet", "isSuperset") => Some(&["other"]),
        ("BitSet", "union") => Some(&["other"]),
        ("BitSet", "intersection") => Some(&["other"]),
        ("BitSet", "difference") => Some(&["other"]),
        ("BitSet", "complement") => Some(&[]),
        ("LinkedList", "pushFront") => Some(&["item"]),
        ("LinkedList", "pushBack") => Some(&["item"]),
        ("LinkedList", "popFront") => Some(&[]),
        ("LinkedList", "popBack") => Some(&[]),
        ("LinkedList", "front") => Some(&[]),
        ("LinkedList", "back") => Some(&[]),
        ("LinkedList", "len") => Some(&[]),
        ("LinkedList", "isEmpty") => Some(&[]),
        ("LinkedList", "clear") => Some(&[]),
        ("DoubleLinkedList", "pushFront") => Some(&["item"]),
        ("DoubleLinkedList", "pushBack") => Some(&["item"]),
        ("DoubleLinkedList", "popFront") => Some(&[]),
        ("DoubleLinkedList", "popBack") => Some(&[]),
        ("DoubleLinkedList", "front") => Some(&[]),
        ("DoubleLinkedList", "back") => Some(&[]),
        ("DoubleLinkedList", "len") => Some(&[]),
        ("DoubleLinkedList", "isEmpty") => Some(&[]),
        ("DoubleLinkedList", "clear") => Some(&[]),
        ("AvlTree", "insert") => Some(&["key"]),
        ("AvlTree", "contains") => Some(&["key"]),
        ("AvlTree", "len") => Some(&[]),
        ("AvlTree", "isEmpty") => Some(&[]),
        ("RedBlackTree", "insert") => Some(&["key"]),
        ("RedBlackTree", "contains") => Some(&["key"]),
        ("RedBlackTree", "len") => Some(&[]),
        ("RedBlackTree", "isEmpty") => Some(&[]),
        ("SplayTree", "insert") => Some(&["key"]),
        ("SplayTree", "contains") => Some(&["key"]),
        ("SplayTree", "len") => Some(&[]),
        ("SplayTree", "isEmpty") => Some(&[]),
        ("Treap", "insert") => Some(&["key"]),
        ("Treap", "contains") => Some(&["key"]),
        ("Treap", "len") => Some(&[]),
        ("Treap", "isEmpty") => Some(&[]),
        ("SortedSet", "insert") => Some(&["item"]),
        ("SortedSet", "remove") => Some(&["item"]),
        ("SortedSet", "contains") => Some(&["item"]),
        ("SortedSet", "min") => Some(&[]),
        ("SortedSet", "max") => Some(&[]),
        ("SortedSet", "len") => Some(&[]),
        ("SortedSet", "isEmpty") => Some(&[]),
        ("SortedSet", "clear") => Some(&[]),
        ("SkipList", "insert") => Some(&["item"]),
        ("SkipList", "remove") => Some(&["item"]),
        ("SkipList", "contains") => Some(&["item"]),
        ("SkipList", "min") => Some(&[]),
        ("SkipList", "max") => Some(&[]),
        ("SkipList", "len") => Some(&[]),
        ("SkipList", "isEmpty") => Some(&[]),
        ("SkipList", "clear") => Some(&[]),
        ("SortedMap", "set") => Some(&["key", "value"]),
        ("SortedMap", "get") => Some(&["key"]),
        ("SortedMap", "has") => Some(&["key"]),
        ("SortedMap", "delete") => Some(&["key"]),
        ("SortedMap", "min") => Some(&[]),
        ("SortedMap", "max") => Some(&[]),
        ("SortedMap", "len") => Some(&[]),
        ("SortedMap", "isEmpty") => Some(&[]),
        ("SortedMap", "clear") => Some(&[]),
        ("Graph", "addEdge") => Some(&["source", "target", "weight"]),
        ("Graph", "addNode") => Some(&["node"]),
        ("Graph", "removeNode") => Some(&["node"]),
        ("Graph", "removeEdge") => Some(&["source", "target"]),
        ("Graph", "hasNode") => Some(&["node"]),
        ("Graph", "hasEdge") => Some(&["source", "target"]),
        ("Graph", "edge") => Some(&["source", "target"]),
        ("Graph", "neighbors") => Some(&["node"]),
        ("Graph", "degree") => Some(&["node"]),
        ("Graph", "nodeCount") => Some(&[]),
        ("Graph", "edgeCount") => Some(&[]),
        ("Graph", "isEmpty") => Some(&[]),
        ("Graph", "nodes") => Some(&[]),
        ("Graph", "edges") => Some(&[]),
        ("Graph", "reverse") => Some(&[]),
        ("Graph", "mapEdges") => Some(&["callback"]),
        ("Graph", "mapNodes") => Some(&["callback"]),
        ("Graph", "toDot") => Some(&[]),
        ("Graph", "toString") => Some(&[]),
        ("Trie", "insert") => Some(&["word"]),
        ("Trie", "search") => Some(&["word"]),
        ("Trie", "startsWith") => Some(&["prefix"]),
        ("Trie", "len") => Some(&[]),
        ("Trie", "isEmpty") => Some(&[]),
        ("Trie", "clear") => Some(&[]),
        ("SuffixTree", "getSuffixArray") => Some(&[]),
        ("Lca", "query") => Some(&["u", "v"]),
        ("Hld", "queryPath") => Some(&["u", "v"]),
        ("Hld", "position") => Some(&["v"]),
        ("Hld", "head") => Some(&["v"]),
        ("Centroid", "parentOf") => Some(&["v"]),
        ("Centroid", "depth") => Some(&["v"]),
        ("BloomFilter", "insert") => Some(&["key"]),
        ("BloomFilter", "contains") => Some(&["key"]),
        _ => None,
    }
}

/// Whether `name` is a native `tyrus:algorithm` type. The loader must keep
/// these names untouched when renaming type applications: the checker and the
/// code generator recognize them by their literal, user-facing names (the
/// `Type::BinaryHeap`-style variants and `resolve_apply` arms), so rewriting
/// them to their FFI symbols would make every explicit annotation resolve to
/// `Unknown`.
pub(crate) fn is_algorithm_type_name(name: &str) -> bool {
    matches!(
        name,
        "UnionFind"
            | "BinaryHeap"
            | "BinomialHeap"
            | "Counter"
            | "Deque"
            | "FenwickTree"
            | "BubbleSort"
            | "SegmentTree"
            | "SparseTable"
            | "SegmentTreeLazy"
            | "BitSet"
            | "LinkedList"
            | "DoubleLinkedList"
            | "AvlTree"
            | "RedBlackTree"
            | "SplayTree"
            | "Treap"
            | "SortedSet"
            | "SkipList"
            | "SortedMap"
            | "Graph"
            | "Trie"
            | "BloomFilter"
            | "SuffixTree"
            | "Lca"
            | "Hld"
            | "Centroid"
    )
}
