// Exhaustive single-word extension scan for A(31,14,15) codes (n=31, w=15, max overlap 8 are hard-coded).
// For every weight-15 word not in the code, sums the overlap excess E over the code and histograms E=0..6.
// Build: gcc -O3 -march=native -fopenmp ext_scan.c -o ext_scan ; Run: OMP_NUM_THREADS=8 ./ext_scan code1.hex [code2.hex ...]
// For each code file: histogram of E1 (sum of overlap excess over max_ov) over all weight-w n-bit words not in code, capped at CAP.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#define CAP 6
int main(int argc,char**argv){
  int n=31,w=15,mo=8;
  for(int f=1;f<argc;f++){
    uint32_t c[512];int m=0;char line[256];FILE*fp=fopen(argv[f],"r");
    while(fgets(line,256,fp)){if(line[0]=='$'||line[0]=='\n')continue;c[m++]=strtoul(line,0,16);}
    fclose(fp);
    unsigned long long h[CAP+2]={0}; unsigned long long minc[CAP+2]; for(int i=0;i<CAP+2;i++)minc[i]=999;
    #pragma omp parallel
    { unsigned long long lh[CAP+2]={0}; unsigned long long lmc[CAP+2]; for(int i=0;i<CAP+2;i++)lmc[i]=999;
      #pragma omp for schedule(dynamic,1<<20)
      for(long long x=0;x<(1LL<<n);x++){
        uint32_t u=(uint32_t)x; if(__builtin_popcount(u)!=w)continue;
        int e=0,nc=0,mem=0;
        for(int i=0;i<m;i++){int o=__builtin_popcount(u&c[i]); if(o==w){mem=1;break;} if(o>mo){e+=o-mo;nc++; if(e>CAP)break;}}
        if(mem)continue; if(e>CAP)e=CAP+1; lh[e]++; if(nc<lmc[e])lmc[e]=nc;
      }
      #pragma omp critical
      for(int i=0;i<CAP+2;i++){h[i]+=lh[i]; if(lmc[i]<minc[i])minc[i]=lmc[i];}
    }
    printf("%s M=%d\n",argv[f],m);
    for(int i=0;i<=CAP;i++)printf("  E=%d: %llu (min conflicted words %llu)\n",i,h[i],minc[i]);
    printf("  E>%d: %llu\n",CAP,h[CAP+1]); fflush(stdout);
  }
}
