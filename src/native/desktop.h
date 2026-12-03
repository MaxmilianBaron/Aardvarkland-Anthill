#pragma once
#include <stdint.h>
typedef struct {
    uint8_t held[256], tapped[256];
    int focused, mouse_x, mouse_y, click_x, click_y, motion, wheel;
} AnthillInput;
static inline void key_event(AnthillInput *in, int code, int down) {
    if (code <= 0 || code >= 256) return;
    if (down && !in->held[code]) in->tapped[code] = 1;
    in->held[code] = down != 0;
}
void *anthill_open(int width, int height, int visible);
const char *anthill_error(void);
int anthill_poll(void *window, AnthillInput *input);
int anthill_capture(void *window, int active);
int anthill_present(void *window, const uint32_t *pixels, int width, int height);
void anthill_close(void *window);
void *anthill_sound_open(int rate, int frames);
int anthill_sound_wait(void *device, int slot);
int anthill_sound_write(void *device, int slot, const int16_t *data, int count);
void anthill_sound_close(void *device);
