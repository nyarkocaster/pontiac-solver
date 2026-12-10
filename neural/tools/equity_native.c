// Showdown equity on the turn for every hand of both players, natively. A timing test and a reference for
// spec 3 (the solver side), matching neural/cards.py turn_equity to 15 decimal places. Not used by training.
// Build: gcc -O3 -march=native -o eq equity_native.c     Run: eq IN OUT [repeats]
// IN: int32 R; int32 rivers[R]; int32 strength[R][1326] (-1 = hand dead on this river); double w[2][1326].  OUT: double eq[2][1326]
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#define NH 1326
static int LO[NH], HI[NH];
static int *cur; static int cmp(const void*a,const void*b){int x=cur[*(const short*)a],y=cur[*(const short*)b];return (x>y)-(x<y);}
static double now(){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec+t.tv_nsec*1e-9;}
int main(int argc,char**argv){
  int k=0;for(int a=0;a<52;a++)for(int b=a+1;b<52;b++){LO[k]=a;HI[k]=b;k++;}
  FILE*f=fopen(argv[1],"rb");int R;fread(&R,4,1,f);int*riv=malloc(4*R);fread(riv,4,R,f);
  int*s=malloc(4*R*NH);fread(s,4,R*NH,f);static double w[2][NH];fread(w,8,2*NH,f);fclose(f);
  int reps=argc>3?atoi(argv[3]):200;
  // once per turn card: the hands alive on each river, in order of strength
  short*ord=malloc(2*R*NH);int*cnt=malloc(4*R);
  double t0=now();
  for(int r=0;r<R;r++){int n=0;for(int h=0;h<NH;h++)if(s[r*NH+h]>=0)ord[r*NH+n++]=h;cnt[r]=n;cur=s+r*NH;qsort(ord+r*NH,n,2,cmp);}
  double t_pre=now()-t0;
  static double num[2][NH],den[2][NH],eq[2][NH];
  t0=now();
  for(int rep=0;rep<reps;rep++){
    memset(num,0,sizeof num);memset(den,0,sizeof den);
    for(int r=0;r<R;r++){const short*o=ord+r*NH;const int*sr=s+r*NH;int n=cnt[r];
      for(int p=0;p<2;p++){const double*wo=w[1-p];double T=0,C[52]={0};
        for(int i=0;i<n;i++){int h=o[i];double x=wo[h];T+=x;C[LO[h]]+=x;C[HI[h]]+=x;}
        double below=0,bc[52]={0},gc[52];
        for(int i=0;i<n;){int j=i;double g=0;memset(gc,0,sizeof gc);
          while(j<n&&sr[o[j]]==sr[o[i]]){int h=o[j];double x=wo[h];g+=x;gc[LO[h]]+=x;gc[HI[h]]+=x;j++;}
          for(int q=i;q<j;q++){int h=o[q],a=LO[h],b=HI[h];
            double win=below-bc[a]-bc[b];double tie=g-gc[a]-gc[b]+wo[h];
            num[p][h]+=win+0.5*tie;den[p][h]+=T-C[a]-C[b]+wo[h];}
          below+=g;for(int q=i;q<j;q++){int h=o[q];double x=wo[h];bc[LO[h]]+=x;bc[HI[h]]+=x;}
          i=j;}
      }}
    for(int p=0;p<2;p++)for(int h=0;h<NH;h++)eq[p][h]=den[p][h]>0?num[p][h]/den[p][h]:-1;
  }
  double t_sweep=(now()-t0)/reps;
  f=fopen(argv[2],"wb");fwrite(eq,8,2*NH,f);fclose(f);
  printf("order the hands for %d rivers (once per turn card): %.3f ms; equity of both ranges (every ask): %.4f ms\n",R,t_pre*1e3,t_sweep*1e3);
  return 0;}
