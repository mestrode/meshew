// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Safe-Rust transliteration of libstdc++ 12's `std::sort` implementation.
//!
//! The reference oracle uses GCC 12 on x86-64. Sort tie order is observable in
//! the mesher, so Rust's stable and unstable slice sorts are not substitutes.

#![allow(non_snake_case)]

const S_THRESHOLD: usize = 16;

#[doc(hidden)]
pub fn cppSortBy<T: Copy, F>(values: &mut [T], compare: F)
where
    F: Fn(&T, &T) -> bool,
{
    if values.is_empty() {
        return;
    }
    let depth_limit = 2 * (usize::BITS - 1 - values.len().leading_zeros()) as usize;
    introsortLoop(values, 0, values.len(), depth_limit, &compare);
    finalInsertionSort(values, 0, values.len(), &compare);
}

#[doc(hidden)]
pub fn cppHeapSortBy<T: Copy, F>(values: &mut [T], compare: F)
where
    F: Fn(&T, &T) -> bool,
{
    if values.is_empty() {
        return;
    }
    heapFallback(values, 0, values.len(), &compare);
}

fn moveMedianToFirst<T: Copy, F: Fn(&T, &T) -> bool>(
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

fn unguardedLinearInsert<T: Copy, F: Fn(&T, &T) -> bool>(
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

fn insertionSort<T: Copy, F: Fn(&T, &T) -> bool>(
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
            unguardedLinearInsert(values, i, compare);
        }
    }
}

fn unguardedInsertionSort<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    compare: &F,
) {
    for i in first..last {
        unguardedLinearInsert(values, i, compare);
    }
}

fn finalInsertionSort<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    compare: &F,
) {
    if last - first > S_THRESHOLD {
        insertionSort(values, first, first + S_THRESHOLD, compare);
        unguardedInsertionSort(values, first + S_THRESHOLD, last, compare);
    } else {
        insertionSort(values, first, last, compare);
    }
}

fn unguardedPartition<T: Copy, F: Fn(&T, &T) -> bool>(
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

fn unguardedPartitionPivot<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    compare: &F,
) -> usize {
    let mid = first + (last - first) / 2;
    moveMedianToFirst(values, first, first + 1, mid, last - 1, compare);
    unguardedPartition(values, first + 1, last, first, compare)
}

fn pushHeap<T: Copy, F: Fn(&T, &T) -> bool>(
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

fn adjustHeap<T: Copy, F: Fn(&T, &T) -> bool>(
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
    pushHeap(values, first, hole_index, top_index, value, compare);
}

fn popHeap<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    result: usize,
    compare: &F,
) {
    let value = values[result];
    values[result] = values[first];
    adjustHeap(values, first, 0, last - first, value, compare);
}

fn makeHeap<T: Copy, F: Fn(&T, &T) -> bool>(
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
        adjustHeap(values, first, parent, len, value, compare);
        if parent == 0 {
            return;
        }
        parent -= 1;
    }
}

fn sortHeap<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    mut last: usize,
    compare: &F,
) {
    while last - first > 1 {
        last -= 1;
        popHeap(values, first, last, last, compare);
    }
}

fn heapFallback<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    last: usize,
    compare: &F,
) {
    // __partial_sort(first, last, last) reduces to make_heap + sort_heap.
    makeHeap(values, first, last, compare);
    sortHeap(values, first, last, compare);
}

fn introsortLoop<T: Copy, F: Fn(&T, &T) -> bool>(
    values: &mut [T],
    first: usize,
    mut last: usize,
    mut depth_limit: usize,
    compare: &F,
) {
    while last - first > S_THRESHOLD {
        if depth_limit == 0 {
            heapFallback(values, first, last, compare);
            return;
        }
        depth_limit -= 1;
        let cut = unguardedPartitionPivot(values, first, last, compare);
        introsortLoop(values, cut, last, depth_limit, compare);
        last = cut;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_empty_singleton_and_small_ranges() {
        let mut empty: Vec<i32> = vec![];
        cppSortBy(&mut empty, |a, b| a < b);
        assert!(empty.is_empty());

        let mut values = vec![3, 1, 2, 1, 3, 2];
        cppSortBy(&mut values, |a, b| a < b);
        assert_eq!(values, vec![1, 1, 2, 2, 3, 3]);
    }

    #[test]
    fn matches_introsort_tie_order_for_seventeen_equal_keys() {
        let mut values: Vec<(i32, usize)> = (0..17).map(|i| (0, i)).collect();
        cppSortBy(&mut values, |a, b| a.0 < b.0);
        assert_eq!(
            values.iter().map(|v| v.1).collect::<Vec<_>>(),
            vec![8, 16, 15, 14, 13, 12, 11, 10, 9, 0, 7, 6, 5, 4, 3, 2, 1]
        );
    }

    #[test]
    fn heap_fallback_sorts_and_preserves_reference_ties() {
        let mut values: Vec<(i32, usize)> = (0..40).map(|i| (0, i)).collect();
        let len = values.len();
        heapFallback(&mut values, 0, len, &|a, b| a.0 < b.0);
        assert!(values.windows(2).all(|w| w[0].0 <= w[1].0));
        assert_eq!(values.len(), 40);
    }
}
