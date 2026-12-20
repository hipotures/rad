#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <mutex>
#include <sstream>
#include <string>
#include <thread>
#include <vector>

static constexpr int MAX_R = 28;
using Row = std::array<int8_t, 9>;

struct Rng {
    uint64_t s;
    explicit Rng(uint64_t seed) : s(seed ? seed : 0x9e3779b97f4a7c15ULL) {}
    inline uint64_t next() {
        uint64_t x = s; x ^= x >> 12; x ^= x << 25; x ^= x >> 27; s = x;
        return x * 0x2545F4914F6CDD1DULL;
    }
    inline int pick(int n) { return (int)(next() % (uint64_t)n); }
};
static inline int row_sign(const Row& r) { for (int i=0;i<9;++i) if (r[i]) return r[i]>0?1:-1; return 0; }
static inline bool is_zero(const Row& r) { for (int i=0;i<9;++i) if (r[i]) return false; return true; }
static inline Row neg_row(const Row& r) { Row o; for (int i=0;i<9;++i) o[i]=-r[i]; return o; }
static inline Row canon_row(const Row& r) { return row_sign(r)<0 ? neg_row(r) : r; }
static inline int prop_sign(const Row& a, const Row& b) {
    int sa=row_sign(a), sb=row_sign(b);
    if (!sa || !sb) return 0;
    if (sa==sb) { for (int i=0;i<9;++i) if (a[i]!=b[i]) return 0; return 1; }
    for (int i=0;i<9;++i) if (a[i]!=-b[i]) return 0; return -1;
}
static inline uint64_t hash_canon(const Row& r) {
    int s=row_sign(r); uint64_t h=1469598103934665603ULL;
    for (int i=0;i<9;++i) { int8_t v=(s<0)?(int8_t)(-r[i]):r[i]; h^=(uint8_t)v; h*=1099511628211ULL; }
    return h;
}
struct State {
    int r=0;
    std::array<std::array<Row, MAX_R>, 3> m{};
    std::array<std::array<uint64_t, MAX_R>, 3> ch{};
    inline void upd(int l, int t) { ch[l][t] = hash_canon(m[l][t]); }
    inline void upd_all() { for (int l=0;l<3;++l) for (int t=0;t<r;++t) upd(l,t); }
    inline void rem(int idx) {
        int last=r-1;
        if (idx!=last) for (int l=0;l<3;++l) { m[l][idx]=m[l][last]; ch[l][idx]=ch[l][last]; }
        --r;
    }
};
static State trivial_27() {
    State st; st.r=27; int t=0;
    for (int i=0;i<3;++i) for (int j=0;j<3;++j) for (int k=0;k<3;++k) {
        st.m[0][t].fill(0); st.m[1][t].fill(0); st.m[2][t].fill(0);
        st.m[0][t][3*i+j]=1; st.m[1][t][3*j+k]=1; st.m[2][t][3*i+k]=1; ++t;
    }
    st.upd_all(); return st;
}
static inline bool add_az(const Row& a, const Row& b, int s, int ma, Row& out, bool& z) {
    bool nz=false;
    for (int i=0;i<9;++i) { int v=(int)a[i]+s*(int)b[i]; if (v>ma||v<-ma) return false; out[i]=(int8_t)v; if (v) nz=true; }
    z=!nz; return true;
}
static int reduce_z(State& st, int ma) {
    int red=0; bool ch=true;
    while (ch) {
        ch=false;
        for (int t=st.r-1;t>=0;--t) if (is_zero(st.m[0][t])||is_zero(st.m[1][t])||is_zero(st.m[2][t])) { st.rem(t); ++red; ch=true; }
        for (int i=0;i<st.r && !ch;++i) for (int j=i+1;j<st.r;++j) {
            int mc=0, ml=-1, sp=1;
            for (int l=0;l<3;++l) {
                if (st.ch[l][i]!=st.ch[l][j]) { ml=l; continue; }
                int sg=prop_sign(st.m[l][i], st.m[l][j]);
                if (sg) { ++mc; sp*=sg; } else ml=l;
            }
            if (mc>=2) {
                int l = (mc==3)?0:ml; Row nr; bool z=false;
                if (add_az(st.m[l][i], st.m[l][j], sp, ma, nr, z)) {
                    st.rem(j);
                    if (z) { st.rem(i); red+=2; } else { st.m[l][i]=nr; st.upd(l,i); ++red; }
                    ch=true; break;
                }
            }
        }
    }
    return red;
}
static int count_pairs(const State& st) {
    int np=0;
    for (int l=0;l<3;++l) for (int i=0;i<st.r;++i) for (int j=i+1;j<st.r;++j)
        if (st.ch[l][i]==st.ch[l][j] && prop_sign(st.m[l][i], st.m[l][j])) ++np;
    return np;
}
int main(int argc, char** argv) {
    int ma = (argc>1)?std::atoi(argv[1]):3;
    int s2 = (argc>2)?std::atoi(argv[2]):10;
    int n_walks = (argc>3)?std::atoi(argv[3]):2000;
    int steps = (argc>4)?std::atoi(argv[4]):2800;
    Rng rng(42 + ma*100 + s2);
    State t27 = trivial_27();
    uint64_t rh[29]{};
    double sum_end_pairs=0, sum_end_nnz=0, sum_end_max=0, sum_end_nonbin=0;
    for (int w=0;w<n_walks;++w) {
        State st=t27; int br=27;
        for (int k=0;k<steps;++k) {
            int bl=-1,bi=-1,bj=-1,bsg=0,np=0;
            for (int l=0;l<3;++l) for (int i=0;i<st.r;++i) for (int j=i+1;j<st.r;++j)
                if (st.ch[l][i]==st.ch[l][j]) {
                    int sg=prop_sign(st.m[l][i], st.m[l][j]);
                    if (sg) { ++np; if (np==1 || (int)(rng.next()%np)==0) { bl=l;bi=i;bj=j;bsg=sg; } }
                }
            if (!np) break;
            int x=bi,y=bj; if (rng.next()&1) std::swap(x,y);
            int a=(bl+1)%3, b=(bl+2)%3;
            int s=((int)(rng.next()%100)<s2)?((rng.next()&1)?2:-2):((rng.next()&1)?1:-1);
            Row na,nb; bool za=false,zb=false;
            if (add_az(st.m[a][x], st.m[a][y], s, ma, na, za) &&
                add_az(st.m[b][y], st.m[b][x], -s*bsg, ma, nb, zb)) {
                st.m[a][x]=na; st.m[b][y]=nb; st.upd(a,x); st.upd(b,y);
                reduce_z(st, ma);
                if (st.r < br) br = st.r;
            }
            if (st.r<=22) break;
        }
        ++rh[br];
        sum_end_pairs += count_pairs(st);
        int nnz=0, mx=0, nb=0;
        for (int l=0;l<3;++l) for (int t=0;t<st.r;++t) for (int i=0;i<9;++i) {
            int av = std::abs((int)st.m[l][t][i]);
            if (av) { ++nnz; if (av>mx) mx=av; if (av>=2) ++nb; }
        }
        sum_end_nnz += nnz; sum_end_max += mx; sum_end_nonbin += nb;
    }
    std::cout << "ma=" << ma << " s2=" << s2 << " walks=" << n_walks << " hist={";
    for (int r=0;r<29;++r) if (rh[r]) std::cout << r << ":" << rh[r] << " ";
    std::cout << "} end_pairs=" << sum_end_pairs/n_walks
              << " end_nnz=" << sum_end_nnz/n_walks
              << " end_max=" << sum_end_max/n_walks
              << " end_nonbin_entries=" << sum_end_nonbin/n_walks << "\n";
}
