// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

// Synthetic A1 differential driver. Upstream references pred_test.cpp but does
// not publish it in the pinned tree. Directed cases below are recreated from
// the predicate comments in tangle.cpp; random vectors use a fixed splitmix64
// seed. All output is deterministic hexadecimal bit patterns.

#define main tangle_embedded_cli_main
#include "tangle.cpp"
#undef main

#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <iomanip>
#include <iostream>
#include <limits>
#include <sstream>
#include <string>
#include <utility>
#include <vector>

namespace {

constexpr std::uint64_t MANTISSA_MASK = (1ULL << 52) - 1;
std::uint64_t rng_state = 0x4d45534845571a31ULL;

std::uint64_t next_u64() {
    std::uint64_t z = (rng_state += 0x9e3779b97f4a7c15ULL);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

double from_bits(std::uint64_t bits) {
    double value;
    static_assert(sizeof(value) == sizeof(bits));
    std::memcpy(&value, &bits, sizeof(value));
    return value;
}

std::uint64_t bits(double value) {
    std::uint64_t result;
    std::memcpy(&result, &value, sizeof(result));
    return result;
}

std::string hex(std::uint64_t value) {
    std::ostringstream out;
    out << std::hex << std::setw(16) << std::setfill('0') << value;
    return out.str();
}

double random_normal(int min_exp, int max_exp) {
    const std::uint64_t sign = next_u64() & (1ULL << 63);
    const int span = max_exp - min_exp + 1;
    const int exp = min_exp + static_cast<int>(next_u64() % static_cast<std::uint64_t>(span));
    const std::uint64_t biased = static_cast<std::uint64_t>(exp + 1023);
    const std::uint64_t frac = next_u64() & MANTISSA_MASK;
    return from_bits(sign | (biased << 52) | frac);
}

float256 random_float256() {
    const double hi = random_normal(-1022, 1023);
    const std::uint64_t l0 = next_u64();
    const std::uint64_t l1 = next_u64();
    const std::uint64_t l2 = next_u64();
    return float256(hi, l0, l1, l2);
}

void print_header() {
    std::cout << "# meshew A1 synthetic differential vectors\n"
              << "# Oracle: vendor/tangle @ 8d6adc341347e023d6cc20e7418e4e98d1ca1da2\n"
              << "# A id op a_hi a_l0 a_l1 a_l2 b_hi b_l0 b_l1 b_l2 r_hi r_l0 r_l1 r_l2\n"
              << "# P id ax ay bx by cx cy dx dy orient2d_xy orient2d inCircle\n"
              << "# op=add|sub|mul; numeric fields are 16-digit hexadecimal bit patterns.\n"
              << "# pred_test.cpp is absent upstream; directed cases are recreated from tangle.cpp comments.\n";
}

enum class Op { Add, Sub, Mul };

const char* op_name(Op op) {
    switch (op) {
        case Op::Add: return "add";
        case Op::Sub: return "sub";
        case Op::Mul: return "mul";
    }
    return "invalid";
}

void emit_arithmetic(int id, Op op, const float256& a, const float256& b) {
    float256 r;
    switch (op) {
        case Op::Add: r = a + b; break;
        case Op::Sub: r = a - b; break;
        case Op::Mul: r = a * b; break;
    }
    std::cout << "A " << id << ' ' << op_name(op)
              << ' ' << hex(bits(a.hi)) << ' ' << hex(a.lo[0]) << ' ' << hex(a.lo[1]) << ' ' << hex(a.lo[2])
              << ' ' << hex(bits(b.hi)) << ' ' << hex(b.lo[0]) << ' ' << hex(b.lo[1]) << ' ' << hex(b.lo[2])
              << ' ' << hex(bits(r.hi)) << ' ' << hex(r.lo[0]) << ' ' << hex(r.lo[1]) << ' ' << hex(r.lo[2]) << '\n';
}

void emit_pair(int id, const float256& a, const float256& b) {
    emit_arithmetic(id, Op::Add, a, b);
    emit_arithmetic(id, Op::Sub, a, b);
    emit_arithmetic(id, Op::Mul, a, b);
}

Point make_point(double x, double y) {
    Point p;
    p.x = x;
    p.y = y;
    p.id = 0;
    p.marker = 0;
    p.lfs = -1.0;
    return p;
}

using Coords = std::array<double, 8>;

void emit_predicate(int id, const Coords& v) {
    const Point a = make_point(v[0], v[1]);
    const Point b = make_point(v[2], v[3]);
    const Point c = make_point(v[4], v[5]);
    const Point d = make_point(v[6], v[7]);
    const double xy = orient2d_xy(v[0], v[1], v[2], v[3], v[4], v[5]);
    const double orientation = orient2d(a, b, c);
    const double circle = inCircle(a, b, c, d);
    std::cout << "P " << id
              << ' ' << hex(bits(v[0])) << ' ' << hex(bits(v[1]))
              << ' ' << hex(bits(v[2])) << ' ' << hex(bits(v[3]))
              << ' ' << hex(bits(v[4])) << ' ' << hex(bits(v[5]))
              << ' ' << hex(bits(v[6])) << ' ' << hex(bits(v[7]))
              << ' ' << hex(bits(xy)) << ' ' << hex(bits(orientation)) << ' ' << hex(bits(circle)) << '\n';
}

Coords mixed_scale_case(int exp, int small_exp, bool swap) {
    const double s = std::ldexp(1.0, -small_exp);
    const double x = std::ldexp(1.0, exp);
    const double d = std::ldexp(1.0, exp - 52);
    if (swap) {
        return Coords{-s, 0.0, x + d, x + d, x, x, 0.25, 0.25};
    }
    return Coords{-s, 0.0, x, x, x + d, x + d, 0.25, 0.25};
}

} // namespace

int main() {
    print_header();

    const double max = std::numeric_limits<double>::max();
    const double denorm = std::numeric_limits<double>::denorm_min();
    const double inf = std::numeric_limits<double>::infinity();
    const std::vector<std::pair<float256, float256>> directed{
        {float256(0.0), float256(-0.0)},
        {float256(-0.0), float256(0.0)},
        {float256(1.0), float256(1.0)},
        {float256(1.0), float256(-1.0)},
        {float256(0.1), float256(0.2)},
        {float256(max), float256(max)},
        {float256(denorm), float256(-denorm)},
        {float256(inf), float256(1.0)},
        {float256(-inf), float256(2.0)},
        {float256(1.0, 0xffffffffffffffffULL, 0x0123456789abcdefULL, 0xfedcba9876543210ULL),
         float256(1.0, 1, 2, 3)},
        {float256(1.0), float256(std::ldexp(1.0, -300))},
        {float256(std::ldexp(1.0, 500), 0x8000000000000000ULL, 1, 2),
         float256(std::ldexp(1.0, -500), 3, 0x4000000000000000ULL, 4)},
    };
    int arithmetic_id = 0;
    for (const auto& pair : directed) {
        emit_pair(arithmetic_id++, pair.first, pair.second);
    }
    for (int i = 0; i < 512; ++i) {
        const float256 a = random_float256();
        const float256 b = random_float256();
        emit_pair(arithmetic_id++, a, b);
    }

    std::vector<Coords> predicate_directed{
        Coords{0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.1, 0.1},
        Coords{0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0},
        Coords{0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 0.0, 1.0},
        Coords{1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0},
    };
    const std::array<std::pair<int, int>, 4> mixed_exponents{{
        {60, 60}, {80, 40}, {100, 20}, {40, 80},
    }};
    for (const auto& exponents : mixed_exponents) {
        predicate_directed.push_back(mixed_scale_case(exponents.first, exponents.second, false));
        predicate_directed.push_back(mixed_scale_case(exponents.first, exponents.second, true));
    }
    for (int exp : {-20, 0, 20}) {
        const double x = std::ldexp(1.0, exp);
        predicate_directed.push_back(Coords{x, 0.0, 0.0, x, -x, 0.0, 0.0, x});
    }
    for (int exp : {20, 30}) {
        const double x = std::ldexp(1.0, exp);
        const double s = std::ldexp(1.0, -30);
        predicate_directed.push_back(Coords{x, 0.0, 0.0, x, -x, 0.0, s, x});
    }

    int predicate_id = 0;
    for (const auto& coords : predicate_directed) {
        emit_predicate(predicate_id++, coords);
    }
    for (int i = 0; i < 1024; ++i) {
        Coords v;
        if (i % 8 == 0) {
            const int exp = -20 + static_cast<int>(next_u64() % 61);
            const int small_exp = 20 + static_cast<int>(next_u64() % 41);
            const double x = std::ldexp(1.0, exp);
            const double s = std::ldexp(1.0, -small_exp);
            v = Coords{x, 0.0, 0.0, x, -x, 0.0, s, x};
        } else if (i % 8 == 1) {
            const int exp = 20 + static_cast<int>(next_u64() % 81);
            const int small_exp = 20 + static_cast<int>(next_u64() % 21);
            v = mixed_scale_case(exp, small_exp, (next_u64() & 1) != 0);
        } else {
            for (double& coordinate : v) {
                coordinate = random_normal(-100, 100);
            }
        }
        emit_predicate(predicate_id++, v);
    }
    return 0;
}
