#ifndef NJ_ASS_H
#define NJ_ASS_H

/* Private, versioned facade over the pinned bundled libass. No upstream struct
 * crosses this ABI; every handle and returned pixel buffer belongs to one worker. */
#include <stddef.h>
#include <stdint.h>

typedef struct PlxAss PlxAss;
typedef struct {
    int x, y, width, height;
    size_t bytes;
    const uint8_t *rgba; /* straight RGBA; valid until the next render or destroy */
} PlxAssBitmap;

#define NJ_ASS_MAX_REGIONS 64
typedef struct {
    size_t count;
    const PlxAssBitmap *regions; /* disjoint bounds; same lifetime as their pixels */
} PlxAssFrame;

unsigned plx_ass_abi_version(void);
PlxAss *plx_ass_create(const char *default_font);
void plx_ass_destroy(PlxAss *ctx);
int plx_ass_add_font(PlxAss *ctx, const char *name, const uint8_t *data, size_t len);
int plx_ass_set_line_spacing(PlxAss *ctx, double spacing);
/* After load: every style names the family of this font, which plx_ass_add_font was given
 * before load. For the captions the app styles itself, never an authored script. */
int plx_ass_set_family(PlxAss *ctx, const uint8_t *data, size_t len);
/* The em height libass sizes this font by, as a multiple of its units per em: what a style's
 * font size is measured in. libass takes it from the OS/2 win metrics (the typo, hhea or bounding
 * box values stand in when a font has none), so it differs from face to face; 0 when the data is
 * not a readable font. Stateless: needs no context. */
double plx_ass_face_em(const uint8_t *data, size_t len);
int plx_ass_load(PlxAss *ctx, const uint8_t *data, size_t len, int script);
int plx_ass_chunk(PlxAss *ctx, const uint8_t *data, size_t len,
                  int64_t start_ms, int64_t duration_ms);
void plx_ass_prune_before(PlxAss *ctx, int64_t deadline_ms);
void plx_ass_flush_events(PlxAss *ctx);
/* -1: refused/failed, 0: identical output (frame unchanged), 1: changed output.
 * A changed frame with count=0 clears the old subtitle. */
int plx_ass_render(PlxAss *ctx, int64_t now_ms, int width, int height,
                   int storage_width, int storage_height,
                   PlxAssFrame *frame);

#endif
