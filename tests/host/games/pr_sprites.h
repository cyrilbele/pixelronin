#include "pixelronin.h"
static const uint16_t starts[] = {0, 20}, colors[16] = {0};
static const PrGraphic pr_lantern_sky_still = {20, 14, 20,     1,     1,
                                               0,  1,  colors, starts},
                       pr_pass_road_still = {20, 14, 20,     1,     1,
                                             0,  2,  colors, starts},
                       pr_lantern_crawler_drive = {8, 4, 8,      2,     12,
                                                   1, 3, colors, starts};
