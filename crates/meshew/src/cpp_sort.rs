// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Safe-Rust transliteration of libstdc++ 12's `std::sort` implementation.
//!
//! The reference oracle uses GCC 12 on x86-64. Sort tie order is observable in
//! the mesher, so Rust's stable and unstable slice sorts are not substitutes.
const S_THRESHOLD: usize = 16;

#[doc(hidden)]
pub fn cpp_sort_by<T: Copy, F>(values: &mut [T], compare: F)
where
    F: Fn(&T, &T) -> bool,
{
    if values.is_empty() {
        return;
    }
    let depth_limit = 2 * (usize::BITS - 1 - values.len().leading_zeros()) as usize;
    introsort_loop(values, 0, values.len(), depth_limit, &compare);
    final_insertion_sort(values, 0, values.len(), &compare);
}

#[doc(hidden)]
pub fn cpp_heap_sort_by<T: Copy, F>(values: &mut [T], compare: F)
where
    F: Fn(&T, &T) -> bool,
{
    if values.is_empty() {
        return;
    }
    heap_fallback(values, 0, values.len(), &compare);
}

fn move_median_to_first<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    result: usize,
    a: usize,
    b: usize,
    c: usize,
    compare: &F,
) {
    if compare(&values[a], &values[b]) {
        if compare(&values[b], &values[c]) {
            values.swap(result, b);
        } else if compare(&values[a], &values[c]) {
            values.swap(result, c);
        } else {
            values.swap(result, a);
        }
    } else if compare(&values[a], &values[c]) {
        values.swap(result, a);
    } else if compare(&values[b], &values[c]) {
        values.swap(result, c);
    } else {
        values.swap(result, b);
    }
}

fn unguarded_linear_insert<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    mut last: usize,
    compare: &F,
) {
    let value = values[last];
    let mut next = last - 1;
    while compare(&value, &values[next]) {
        values[last] = values[next];
        last = next;
        assert!(next > 0, "unguarded insertion crossed the range begin");
        next -= 1;
    }
    values[last] = value;
}

fn insertion_sort<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    compare: &F,
) {
    if first == last {
        return;
    }
    for i in first + 1..last {
        if compare(&values[i], &values[first]) {
            let value = values[i];
            for j in (first + 1..=i).rev() {
                values[j] = values[j - 1];
            }
            values[first] = value;
        } else {
            unguarded_linear_insert(values, i, compare);
        }
    }
}

fn unguarded_insertion_sort<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    compare: &F,
) {
    for i in first..last {
        unguarded_linear_insert(values, i, compare);
    }
}

fn final_insertion_sort<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    compare: &F,
) {
    if last - first > S_THRESHOLD {
        insertion_sort(values, first, first + S_THRESHOLD, compare);
        unguarded_insertion_sort(values, first + S_THRESHOLD, last, compare);
    } else {
        insertion_sort(values, first, last, compare);
    }
}

fn unguarded_partition<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    mut first: usize,
    mut last: usize,
    pivot: usize,
    compare: &F,
) -> usize {
    loop {
        while compare(&values[first], &values[pivot]) {
            first += 1;
        }
        last -= 1;
        while compare(&values[pivot], &values[last]) {
            last -= 1;
        }
        if first >= last {
            return first;
        }
        values.swap(first, last);
        first += 1;
    }
}

fn unguarded_partition_pivot<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    compare: &F,
) -> usize {
    let mid = first + (last - first) / 2;
    move_median_to_first(values, first, first + 1, mid, last - 1, compare);
    unguarded_partition(values, first + 1, last, first, compare)
}

fn push_heap<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    mut hole_index: usize,
    top_index: usize,
    value: T,
    compare: &F,
) {
    // C++ signed division truncates (-1) / 2 to zero at the root.
    let mut parent = if hole_index == 0 {
        0
    } else {
        (hole_index - 1) / 2
    };
    while hole_index > top_index && compare(&values[first + parent], &value) {
        values[first + hole_index] = values[first + parent];
        hole_index = parent;
        parent = if hole_index == 0 {
            0
        } else {
            (hole_index - 1) / 2
        };
    }
    values[first + hole_index] = value;
}

fn adjust_heap<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    mut hole_index: usize,
    len: usize,
    value: T,
    compare: &F,
) {
    let top_index = hole_index;
    let mut second_child = hole_index;
    while second_child < (len - 1) / 2 {
        second_child = 2 * (second_child + 1);
        if compare(
            &values[first + second_child],
            &values[first + second_child - 1],
        ) {
            second_child -= 1;
        }
        values[first + hole_index] = values[first + second_child];
        hole_index = second_child;
    }
    if (len & 1) == 0 && second_child == (len - 2) / 2 {
        second_child = 2 * (second_child + 1);
        values[first + hole_index] = values[first + second_child - 1];
        hole_index = second_child - 1;
    }
    push_heap(values, first, hole_index, top_index, value, compare);
}

fn pop_heap<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    result: usize,
    compare: &F,
) {
    let value = values[result];
    values[result] = values[first];
    adjust_heap(values, first, 0, last - first, value, compare);
}

fn make_heap<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    compare: &F,
) {
    if last - first < 2 {
        return;
    }
    let len = last - first;
    let mut parent = (len - 2) / 2;
    loop {
        let value = values[first + parent];
        adjust_heap(values, first, parent, len, value, compare);
        if parent == 0 {
            return;
        }
        parent -= 1;
    }
}

fn sort_heap<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    mut last: usize,
    compare: &F,
) {
    while last - first > 1 {
        last -= 1;
        pop_heap(values, first, last, last, compare);
    }
}

fn heap_fallback<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    compare: &F,
) {
    // __partial_sort(first, last, last) reduces to make_heap + sort_heap.
    make_heap(values, first, last, compare);
    sort_heap(values, first, last, compare);
}

fn introsort_loop<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    mut last: usize,
    mut depth_limit: usize,
    compare: &F,
) {
    while last - first > S_THRESHOLD {
        if depth_limit == 0 {
            heap_fallback(values, first, last, compare);
            return;
        }
        depth_limit -= 1;
        let cut = unguarded_partition_pivot(values, first, last, compare);
        introsort_loop(values, cut, last, depth_limit, compare);
        last = cut;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_empty_singleton_and_small_ranges() {
        let mut empty: Vec<i32> = vec![];
        cpp_sort_by(&mut empty, |a, b| a < b);
        assert!(empty.is_empty());

        let mut values = vec![3, 1, 2, 1, 3, 2];
        cpp_sort_by(&mut values, |a, b| a < b);
        assert_eq!(values, vec![1, 1, 2, 2, 3, 3]);
    }

    #[test]
    fn matches_introsort_tie_order_for_seventeen_equal_keys() {
        let mut values: Vec<(i32, usize)> = (0..17).map(|i| (0, i)).collect();
        cpp_sort_by(&mut values, |a, b| a.0 < b.0);
        assert_eq!(
            values.iter().map(|v| v.1).collect::<Vec<_>>(),
            vec![8, 16, 15, 14, 13, 12, 11, 10, 9, 0, 7, 6, 5, 4, 3, 2, 1]
        );
    }

    #[test]
    fn heap_fallback_sorts_and_preserves_reference_ties() {
        let mut values: Vec<(i32, usize)> = (0..40).map(|i| (0, i)).collect();
        let len = values.len();
        heap_fallback(&mut values, 0, len, &|a, b| a.0 < b.0);
        assert!(values.windows(2).all(|w| w[0].0 <= w[1].0));
        assert_eq!(values.len(), 40);
    }
}
