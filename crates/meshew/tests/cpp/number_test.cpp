// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

// Synthetic A2 differential driver for both number-formatter families and
// strtod. All pseudo-random vectors use a fixed splitmix64 seed.

#define main tangle_embedded_cli_main
#include "tangle.cpp"
#undef main

#include <array>
#include <clocale>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <iomanip>
#include <iostream>
#include <limits>
#include <sstream>
#include <string>
#include <vector>

namespace {

std::uint64_t rng_state = 0x4d45734865773261ULL;

std::uint64_t next_u64() {
    std::uint64_t z = (rng_state += 0x9e3779b97f4a7c15ULL);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

double from_bits(std::uint64_t bits) {
    double value;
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

std::string hexBytes(const std::string& input) {
    if(input.empty()) return "-";
    static const char digits[]="0123456789abcdef";
    std::string out;
    out.reserve(input.size()*2);
    for(unsigned char byte:input){
        out+=digits[byte>>4];
        out+=digits[byte&15];
    }
    return out;
}

std::string defaultfloat(double value, int precision) {
    std::ostringstream out;
    out.imbue(std::locale::classic());
    out << std::setprecision(precision) << std::defaultfloat << value;
    return out.str();
}

void emitParse(const std::string& input) {
    char* end=nullptr;
    double value=0.0;
    value=std::strtod(input.c_str(),&end);
    const auto consumed=static_cast<std::size_t>(end-input.c_str());
    std::cout << "S " << hexBytes(input) << ' ' << consumed << ' ' << hex(bits(value)) << '\n';
}

} // namespace

int main() {
    std::setlocale(LC_ALL,"C");

    std::vector<long long> integers={
        0,1,-1,9,10,-10,
        std::numeric_limits<long long>::max(),
        std::numeric_limits<long long>::min(),
        9223372036854775806LL,-9223372036854775807LL
    };
    for(int i=0;i<1024;i++){
        const auto raw=next_u64();
        long long value;
        std::memcpy(&value,&raw,sizeof(value));
        integers.push_back(value);
    }

    std::vector<std::uint64_t> formats;
    auto addBits=[&](std::uint64_t value){formats.push_back(value);};
    auto addNeighbors=[&](std::uint64_t value){
        addBits(value-1);
        addBits(value);
        addBits(value+1);
    };
    auto addValue=[&](double value){addBits(bits(value));};
    const std::uint64_t directed[]={
        0x0000000000000000ULL,0x8000000000000000ULL,
        0x3ff0000000000000ULL,0xbff0000000000000ULL,
        0x3fb999999999999aULL,0x3f1a36e2eb1c432dULL,
        0x3e7ad7f29abcaf48ULL,0x444b1ae4d6e2ef50ULL,
        0x7fefffffffffffffULL,0xffefffffffffffffULL,
        0x0010000000000000ULL,0x8010000000000000ULL,
        0x0000000000000001ULL,0x8000000000000001ULL,
        0x000fffffffffffffULL,0x0000000000000002ULL,
        0x7ff0000000000000ULL,0xfff0000000000000ULL,
        0x7ff8000000000000ULL,0xfff8000000000000ULL,
        0x7ff0000000000001ULL,0xfff0000000000001ULL,
        0x4341c37937e08000ULL,0x3eb0c6f7a0b5ed8dULL
    };
    for(auto value:directed) addBits(value);
    addValue(0.001);
    addValue(0.00012);
    addValue(1e14);
    addValue(1e15);
    addValue(1e16);

    for(int exponent=-324;exponent<=308;exponent++){
        const std::string text="1e"+std::to_string(exponent);
        char* end=nullptr;
        const double value=std::strtod(text.c_str(),&end);
        addNeighbors(bits(value));
    }
    const std::array<std::uint64_t,4> mantissas={
        0x0000000000000000ULL,0x0000000000000001ULL,
        0x0008000000000000ULL,0x000fffffffffffffULL
    };
    for(int biased=0;biased<2048;biased++){
        for(auto mantissa:mantissas){
            const std::uint64_t value=(static_cast<std::uint64_t>(biased)<<52)|mantissa;
            addBits(value);
            if(mantissa==0 || mantissa==mantissas.back()) addBits(value|(1ULL<<63));
        }
    }
    for(int i=0;i<4096;i++) addBits(next_u64());

    std::vector<std::string> parses={
        "", " ", ".", " \t.", "+", "-", "0x", "0xg", "0x1", "0x1.8",
        "0x1p", "0x1p+", "0x.8p1", "1e", "1e+", ".5", "1.", "1.e2",
        ".5e2", "  +.5e-2x", "1e999", "1e-999", " \t-0x1.8p+2z",
        "inf", "infinity", "infinite", "-INF", "nan", "-nan", "nan(foo)",
        "nan(0x123)", "nan()", "nan(,)", "+nan(123)x", "nan(0123)",
        "nan(0xffffffff)", "0x0.0000000000001p-1022",
        "0x1.fffffffffffffp1023", "0x1.00000000000008p0",
        "0x1.00000000000018p0", "0x1.00000000000028p0", "0x1p-1075",
        "0x1.00000000000001p-1075", "\v\f 2.5x", "INFinityx", "NAN(0X10)z"
    };
    parses.emplace_back("1\0" "2",3);
    parses.emplace_back("\0" "1",2);

    for(int i=0;i<1024;i++){
        const double value=from_bits(next_u64());
        if(!std::isfinite(value)) continue;
        char buffer[128];
        std::snprintf(buffer,sizeof(buffer),"%.17g",value);
        parses.emplace_back(std::string(buffer)+"z");
    }
    for(int i=0;i<1024;i++){
        const double value=from_bits(next_u64());
        if(!std::isfinite(value)) continue;
        char buffer[128];
        std::snprintf(buffer,sizeof(buffer),"%a",value);
        parses.emplace_back(std::string(buffer)+"z");
    }
    const char hexDigits[]="0123456789abcdef";
    for(int i=0;i<2048;i++){
        std::string text;
        if(next_u64()&1) text+='-';
        else if(next_u64()&1) text+='+';
        text+="0x";
        const int integerCount=1+static_cast<int>(next_u64()%4);
        for(int j=0;j<integerCount;j++) text+=hexDigits[next_u64()&15];
        if(next_u64()&1){
            text+='.';
            const int fractionCount=static_cast<int>(next_u64()%32);
            for(int j=0;j<fractionCount;j++) text+=hexDigits[next_u64()&15];
        }
        if(next_u64()&1){
            text+='p';
            const int exponent=static_cast<int>(next_u64()%2401)-1200;
            text+=std::to_string(exponent);
        }
        text+='z';
        parses.push_back(text);
    }

    std::cout << "A2 " << integers.size() << ' ' << formats.size() << ' ' << parses.size() << '\n'
              << "# meshew A2 synthetic oracle vectors\n"
              << "# Oracle: vendor/tangle @ 8d6adc341347e023d6cc20e7418e4e98d1ca1da2\n"
              << "# I value appended\n"
              << "# F bits to_chars defaultfloat17 defaultfloat15\n"
              << "# S input_hex consumed result_bits\n";
    for(auto value:integers){
        std::string out;
        appendInt(out,value);
        std::cout << "I " << value << ' ' << out << '\n';
    }
    for(auto value:formats){
        const double number=from_bits(value);
        std::string shortest;
        appendG17(shortest,number);
        std::cout << "F " << hex(value) << ' ' << shortest << ' '
                  << defaultfloat(number,17) << ' ' << defaultfloat(number,15) << '\n';
    }
    for(const auto& input:parses) emitParse(input);
}
