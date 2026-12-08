// Lists every weight-15 31-bit word compatible (overlap <= 8) with all words of the given A(31,14,15) code.
// Build: gcc -O3 -march=native free_words.c -o free_words ; Run: ./free_words code.hex > free.txt
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
int main(int argc,char**argv){ uint32_t c[512];int m=0;char line[256];FILE*fp=fopen(argv[1],"r");
  while(fgets(line,256,fp)){if(line[0]=='$'||line[0]=='\n')continue;c[m++]=strtoul(line,0,16);} fclose(fp);
  for(long long x=0;x<(1LL<<31);x++){uint32_t u=x; if(__builtin_popcount(u)!=15)continue; int ok=1;
    for(int i=0;i<m;i++){int o=__builtin_popcount(u&c[i]); if(o>8){ok=0;break;}} if(ok)printf("%08X\n",u);} }
