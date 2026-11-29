#include "pixelronin.h"
#include <assert.h>
#include <stdio.h>

int main(void) {
    assert(pr_overlap((PrBox){0,0,8,8}, (PrBox){7,7,1,1}));
    assert(!pr_overlap((PrBox){0,0,8,8}, (PrBox){8,7,1,1}));
    assert(!pr_overlap((PrBox){0,0,0,8}, (PrBox){0,0,1,1}));
    assert(pr_overlap((PrBox){32760,-4,16,8}, (PrBox){32767,-4,1,1}));
    assert(pr_score_add(65530,10)==65535 && pr_score_add(1,2)==3);
    PrInput pad=pr_input_edges(PR_A|PR_RIGHT,PR_RIGHT|PR_B);
    assert(pad.held==(PR_RIGHT|PR_B) && pad.pressed==PR_B && pad.released==PR_A);
    PrAnimation a={10,3,2};
    for(uint16_t i=0;i<30;++i) assert(pr_animate(a,i)==10+(i/2)%3);
    assert(pr_animate((PrAnimation){12,0,1},33)==12);
    assert(pr_animate((PrAnimation){12,1,0},33)==12);
    PrSpritePool pool={380,999};
    assert(pr_alloc(&pool)==380 && pr_alloc(&pool)==381 && pr_alloc(&pool)==0);
    assert(pr_alloc(NULL)==0);
    uint16_t seed=0, copy=1;
    for(int i=0;i<1000;++i) assert(pr_random(&seed)==pr_random(&copy) && seed!=0);
    PrScene s;
    pr_scene_enter(&s,3,65534);
    assert(s.id==3 && pr_scene_age(&s,3)==5);
    pr_scene_enter(&s,1,12);
    assert(s.id==1 && pr_scene_age(&s,12)==0);
    puts("PASS SDK C");
    return 0;
}
