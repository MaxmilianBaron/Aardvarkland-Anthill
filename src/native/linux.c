#include "desktop.h"
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/XKBlib.h>
#include <X11/keysym.h>
#include <alsa/asoundlib.h>
#include <errno.h>
#include <limits.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    Display *display;
    Window window;
    GC gc;
    Atom close;
    Cursor invisible;
    XImage *image;
    int width, height, frame_w, frame_h, visible, captured, last_x, focused, closed;
    int detectable_repeat;
} Desktop;

static const char *failure = "Could not open the game window.";
const char *anthill_error(void) { return failure; }

static int key(KeySym sym) {
    if (sym >= XK_a && sym <= XK_z) return 'A' + (sym - XK_a);
    if (sym >= XK_A && sym <= XK_Z) return (int)sym;
    if (sym >= XK_0 && sym <= XK_9) return (int)sym;
    if (sym >= XK_F1 && sym <= XK_F12) return 112 + (sym - XK_F1);
    if (sym >= XK_KP_0 && sym <= XK_KP_9) return 96 + (sym - XK_KP_0);
    switch (sym) {
    case XK_Tab: return 9;
    case XK_Return: case XK_KP_Enter: return 13;
    case XK_Shift_L: case XK_Shift_R: return 16;
    case XK_Control_L: case XK_Control_R: return 17;
    case XK_Alt_L: case XK_Alt_R: return 18;
    case XK_Escape: return 27;
    case XK_space: return 32;
    case XK_Page_Up: return 33; case XK_Page_Down: return 34;
    case XK_End: return 35; case XK_Home: return 36;
    case XK_Left: return 37; case XK_Up: return 38;
    case XK_Right: return 39; case XK_Down: return 40;
    case XK_Insert: return 45; case XK_Delete: return 46;
    default: return 0;
    }
}

void *anthill_open(int width, int height, int visible) {
    Desktop *d = calloc(1, sizeof *d);
    if (!d) return NULL;
    d->display = XOpenDisplay(NULL);
    if (!d->display) {
        failure = "Anthill needs an X11 or XWayland desktop (DISPLAY is unavailable).";
        free(d);
        return NULL;
    }
    int screen = DefaultScreen(d->display);
    d->width = d->frame_w = width;
    d->height = d->frame_h = height;
    d->visible = visible;
    d->window = XCreateSimpleWindow(d->display, RootWindow(d->display, screen), 0, 0, width, height, 0, 0, 0);
    XStoreName(d->display, d->window, "Aardvarkland: Anthill");
    XClassHint class_hint = {"aardvarkland", "Aardvarkland"};
    XSetClassHint(d->display, d->window, &class_hint);
    XSelectInput(d->display, d->window, StructureNotifyMask | FocusChangeMask | PointerMotionMask |
        KeyPressMask | KeyReleaseMask | ButtonPressMask | ButtonReleaseMask);
    d->close = XInternAtom(d->display, "WM_DELETE_WINDOW", False);
    XSetWMProtocols(d->display, d->window, &d->close, 1);
    Bool supported = False;
    XkbSetDetectableAutoRepeat(d->display, True, &supported);
    d->detectable_repeat = supported;
    d->gc = XCreateGC(d->display, d->window, 0, NULL);
    const char zero = 0;
    Pixmap p = XCreateBitmapFromData(d->display, d->window, &zero, 1, 1);
    XColor color = {0};
    d->invisible = XCreatePixmapCursor(d->display, p, p, &color, &color, 0, 0);
    XFreePixmap(d->display, p);
    if (visible) XMapRaised(d->display, d->window);
    XFlush(d->display);
    return d;
}

static int scale(int pos, int size, int frame) {
    return (pos < 0 || pos >= size) ? -1 : (int)((long long)pos * frame / size);
}

int anthill_capture(void *ctx, int active) {
    Desktop *d = ctx;
    active = active && d->visible && d->focused;
    if (d->captured == active) return active;
    if (active) {
        if (XGrabPointer(d->display, d->window, True, PointerMotionMask | ButtonPressMask | ButtonReleaseMask,
                GrabModeAsync, GrabModeAsync, d->window, d->invisible, CurrentTime) != GrabSuccess) return 0;
        d->last_x = d->width / 2;
        XWarpPointer(d->display, None, d->window, 0, 0, 0, 0, d->last_x, d->height / 2);
    } else {
        XUngrabPointer(d->display, CurrentTime);
    }
    d->captured = active;
    XFlush(d->display);
    return 0;
}

int anthill_poll(void *ctx, AnthillInput *in) {
    Desktop *d = ctx;
    memset(in->tapped, 0, sizeof in->tapped);
    in->click_x = in->click_y = -1;
    in->wheel = in->motion = 0;
    while (XPending(d->display)) {
        XEvent ev;
        XNextEvent(d->display, &ev);
        switch (ev.type) {
        case ClientMessage:
            if ((Atom)ev.xclient.data.l[0] == d->close) d->closed = 1;
            break;
        case DestroyNotify: d->closed = 1; break;
        case ConfigureNotify: d->width = ev.xconfigure.width; d->height = ev.xconfigure.height; break;
        case FocusIn: d->focused = d->visible; break;
        case FocusOut:
            if (ev.xfocus.mode == NotifyGrab || ev.xfocus.mode == NotifyUngrab) break;
            d->focused = 0;
            anthill_capture(d, 0);
            memset(in->held, 0, sizeof in->held);
            memset(in->tapped, 0, sizeof in->tapped);
            break;
        case KeyPress: case KeyRelease: {
            if (!d->focused) break;
            if (!d->detectable_repeat && ev.type == KeyRelease && XPending(d->display)) {
                XEvent next; XPeekEvent(d->display, &next);
                if (next.type == KeyPress && next.xkey.time == ev.xkey.time && next.xkey.keycode == ev.xkey.keycode) break;
            }
            KeySym sym = XLookupKeysym(&ev.xkey, 0);
            if (sym >= XK_KP_Home && sym <= XK_KP_Delete) sym = XLookupKeysym(&ev.xkey, 1);
            key_event(in, key(sym), ev.type == KeyPress);
            break;
        }
        case ButtonPress: case ButtonRelease:
            if (ev.xbutton.button == Button1) {
                int down = ev.type == ButtonPress;
                key_event(in, 1, down);
                if (down) {
                    in->click_x = scale(ev.xbutton.x, d->width, d->frame_w);
                    in->click_y = scale(ev.xbutton.y, d->height, d->frame_h);
                }
            } else if (ev.type == ButtonPress) {
                in->wheel += (ev.xbutton.button == Button4) - (ev.xbutton.button == Button5);
            }
            break;
        case MotionNotify:
            if (d->captured) {
                int at_center = ev.xmotion.x == d->width / 2 && ev.xmotion.y == d->height / 2;
                if (!at_center) in->motion += ev.xmotion.x - d->last_x;
                d->last_x = ev.xmotion.x;
            }
            break;
        }
    }
    Window root, child; int rx, ry, x, y; unsigned int mask;
    in->mouse_x = in->mouse_y = -1;
    if (d->focused && XQueryPointer(d->display, d->window, &root, &child, &rx, &ry, &x, &y, &mask)) {
        in->mouse_x = scale(x, d->width, d->frame_w);
        in->mouse_y = scale(y, d->height, d->frame_h);
        if (d->captured && (x != d->width / 2 || y != d->height / 2))
            XWarpPointer(d->display, None, d->window, 0, 0, 0, 0, d->width / 2, d->height / 2);
    }
    in->focused = d->focused;
    return !d->closed;
}

static unsigned long channel(unsigned value, unsigned long mask) {
    if (!mask) return 0;
    unsigned shift = 0;
    while (!((mask >> shift) & 1)) ++shift;
    return ((value * (mask >> shift) + 127) / 255) << shift;
}

int anthill_present(void *ctx, const uint32_t *pixels, int width, int height) {
    Desktop *d = ctx;
    if (d->closed || d->width < 1 || d->height < 1 || (size_t)d->width * d->height > 33554432) return 0;
    if (!d->image || d->image->width != d->width || d->image->height != d->height) {
        if (d->image) XDestroyImage(d->image);
        int screen = DefaultScreen(d->display);
        d->image = XCreateImage(d->display, DefaultVisual(d->display, screen), DefaultDepth(d->display, screen),
            ZPixmap, 0, NULL, d->width, d->height, 32, 0);
        if (!d->image) return 0;
        d->image->data = calloc(d->image->bytes_per_line, d->height);
        if (!d->image->data) { XDestroyImage(d->image); d->image = NULL; return 0; }
    }
    XImage *im = d->image;
    int direct = im->bits_per_pixel == 32 && im->byte_order == LSBFirst &&
        im->red_mask == 0xff0000 && im->green_mask == 0xff00 && im->blue_mask == 0xff;
    for (int y = 0; y < d->height; ++y) {
        const uint32_t *src = pixels + (size_t)(y * height / d->height) * width;
        uint32_t *row = (uint32_t *)(im->data + (size_t)y * im->bytes_per_line);
        if (direct && d->width == width) { memcpy(row, src, (size_t)width * 4); continue; }
        for (int x = 0; x < d->width; ++x) {
            uint32_t v = src[x * width / d->width];
            if (direct) row[x] = v;
            else XPutPixel(im, x, y, channel((v >> 16) & 255, im->red_mask) |
                channel((v >> 8) & 255, im->green_mask) | channel(v & 255, im->blue_mask));
        }
    }
    XPutImage(d->display, d->window, d->gc, im, 0, 0, 0, 0, d->width, d->height);
    XFlush(d->display);
    return 1;
}

void anthill_close(void *ctx) {
    Desktop *d = ctx;
    anthill_capture(d, 0);
    if (d->image) XDestroyImage(d->image);
    XFreeCursor(d->display, d->invisible);
    XFreeGC(d->display, d->gc);
    XCloseDisplay(d->display);
    free(d);
}

void *anthill_sound_open(int rate, int frames) {
    snd_pcm_t *pcm = NULL;
    if (snd_pcm_open(&pcm, "default", SND_PCM_STREAM_PLAYBACK, SND_PCM_NONBLOCK) < 0) return NULL;
    if (snd_pcm_set_params(pcm, SND_PCM_FORMAT_S16_LE, SND_PCM_ACCESS_RW_INTERLEAVED,
            1, rate, 1, (unsigned)(4LL * frames * 1000000 / rate)) < 0) {
        snd_pcm_close(pcm);
        return NULL;
    }
    return pcm;
}

int anthill_sound_wait(void *device, int slot) {
    (void)slot;
    return snd_pcm_wait(device, 1000) > 0;
}

int anthill_sound_write(void *device, int slot, const int16_t *data, int count) {
    (void)slot;
    while (count > 0) {
        snd_pcm_sframes_t n = snd_pcm_writei(device, data, count);
        if (n == -EAGAIN || n == 0) { if (snd_pcm_wait(device, 1000) <= 0) return 0; }
        else if (n < 0) { if (snd_pcm_recover(device, (int)n, 1) < 0) return 0; }
        else { count -= (int)n; data += n; }
    }
    return 1;
}
void anthill_sound_close(void *device) { snd_pcm_drop(device); snd_pcm_close(device); }
