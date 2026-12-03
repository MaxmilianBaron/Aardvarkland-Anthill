#import <Cocoa/Cocoa.h>
#import <AudioToolbox/AudioToolbox.h>
#import <CoreGraphics/CoreGraphics.h>
#import <QuartzCore/QuartzCore.h>
#include <dispatch/dispatch.h>
#include "desktop.h"
#include <math.h>
#include <stdlib.h>
#include <string.h>

@interface AnthillWindow : NSWindow <NSWindowDelegate>
@property BOOL done;
@end
@implementation AnthillWindow
- (BOOL)windowShouldClose:(id)sender { self.done = YES; return YES; }
@end

typedef struct {
    AnthillWindow *window;
    CGColorSpaceRef color;
    int frame_w, frame_h, visible, captured;
    double horizontal, scroll;
} Desktop;

const char *anthill_error(void) { return "Could not create the macOS game window."; }

static int event_key(NSEvent *ev) {
    switch (ev.keyCode) {
    case 36: case 76: return 13;
    case 48: return 9; case 49: return 32; case 53: return 27;
    case 115: return 36; case 119: return 35; case 116: return 33; case 121: return 34;
    case 114: return 45; case 117: return 46;
    case 123: return 37; case 126: return 38; case 124: return 39; case 125: return 40;
    }
    NSString *s = ev.charactersIgnoringModifiers.uppercaseString;
    if (s.length != 1) return 0;
    unichar ch = [s characterAtIndex:0];
    if (ch >= NSF1FunctionKey && ch <= NSF12FunctionKey) return 112 + ch - NSF1FunctionKey;
    if (ch >= 'A' && ch <= 'Z') return ch;
    if (ch >= '0' && ch <= '9') return (ev.modifierFlags & NSEventModifierFlagNumericPad) ? 96 + ch - '0' : ch;
    return 0;
}

void *anthill_open(int width, int height, int visible) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        NSMenu *bar = [[[NSMenu alloc] init] autorelease];
        NSMenuItem *item = [[[NSMenuItem alloc] init] autorelease];
        [bar addItem:item];
        NSMenu *appMenu = [[[NSMenu alloc] init] autorelease];
        [appMenu addItemWithTitle:@"Quit Aardvarkland: Anthill" action:@selector(terminate:) keyEquivalent:@"q"];
        [item setSubmenu:appMenu];
        [NSApp setMainMenu:bar];
        [NSApp finishLaunching];
        Desktop *d = calloc(1, sizeof *d);
        if (!d) return NULL;
        NSRect rect = NSMakeRect(0, 0, width, height);
        d->window = [[AnthillWindow alloc] initWithContentRect:rect
            styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable
            backing:NSBackingStoreBuffered defer:NO];
        if (!d->window) { free(d); return NULL; }
        d->color = CGColorSpaceCreateDeviceRGB();
        d->frame_w = width; d->frame_h = height; d->visible = visible;
        [d->window setReleasedWhenClosed:NO];
        [d->window setDelegate:d->window];
        [d->window setTitle:@"Aardvarkland: Anthill"];
        [d->window setContentAspectRatio:NSMakeSize(width, height)];
        [d->window setAcceptsMouseMovedEvents:YES];
        NSView *view = [d->window contentView];
        [view setWantsLayer:YES];
        [view.layer setMagnificationFilter:kCAFilterNearest];
        [view.layer setMinificationFilter:kCAFilterNearest];
        [view.layer setContentsGravity:kCAGravityResize];
        if (visible) {
            [d->window center];
            [d->window makeKeyAndOrderFront:nil];
            [NSApp activateIgnoringOtherApps:YES];
        }
        return d;
    }
}

static void point(Desktop *d, NSPoint windowPoint, int *x, int *y) {
    NSView *v = d->window.contentView;
    NSPoint p = [v convertPoint:windowPoint fromView:nil];
    NSSize size = v.bounds.size;
    if (size.width <= 0 || size.height <= 0 || !NSPointInRect(p, v.bounds)) { *x = *y = -1; return; }
    *x = (int)(p.x * d->frame_w / size.width);
    *y = d->frame_h - 1 - (int)(p.y * d->frame_h / size.height);
}

int anthill_capture(void *ctx, int active) {
    Desktop *d = ctx;
    active = active && d->visible && [d->window isKeyWindow];
    if (active == d->captured) return active;
    if (active) {
        if (CGAssociateMouseAndMouseCursorPosition(false) != kCGErrorSuccess) return 0;
        [NSCursor hide];
    } else {
        CGAssociateMouseAndMouseCursorPosition(true);
        [NSCursor unhide];
    }
    d->captured = active;
    d->horizontal = 0;
    return 0;
}

int anthill_poll(void *ctx, AnthillInput *in) {
    @autoreleasepool {
        Desktop *d = ctx;
        memset(in->tapped, 0, sizeof in->tapped);
        in->click_x = in->click_y = -1;
        in->wheel = in->motion = 0;
        NSEvent *ev;
        while ((ev = [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:[NSDate distantPast]
            inMode:NSDefaultRunLoopMode dequeue:YES])) {
            if ([ev window] == d->window) {
                switch (ev.type) {
                case NSEventTypeKeyDown: case NSEventTypeKeyUp:
                    if (ev.type == NSEventTypeKeyUp || !ev.isARepeat) key_event(in, event_key(ev), ev.type == NSEventTypeKeyDown);
                    break;
                case NSEventTypeLeftMouseDown:
                    point(d, ev.locationInWindow, &in->click_x, &in->click_y);
                    if (in->click_x >= 0) key_event(in, 1, 1);
                    break;
                case NSEventTypeLeftMouseUp: key_event(in, 1, 0); break;
                case NSEventTypeFlagsChanged:
                    key_event(in, 16, !!(ev.modifierFlags & NSEventModifierFlagShift));
                    key_event(in, 17, !!(ev.modifierFlags & NSEventModifierFlagControl));
                    key_event(in, 18, !!(ev.modifierFlags & NSEventModifierFlagOption));
                    break;
                case NSEventTypeScrollWheel:
                    d->scroll += ev.scrollingDeltaY / (ev.hasPreciseScrollingDeltas ? 12.0 : 1.0);
                    break;
                case NSEventTypeMouseMoved: case NSEventTypeLeftMouseDragged: case NSEventTypeRightMouseDragged:
                    if (d->captured) d->horizontal += ev.deltaX;
                    break;
                default: break;
                }
            }
            [NSApp sendEvent:ev];
        }
        [NSApp updateWindows];
        in->focused = d->visible && [d->window isKeyWindow] && [NSApp isActive];
        if (!in->focused) {
            anthill_capture(d, 0);
            memset(in->held, 0, sizeof in->held);
            memset(in->tapped, 0, sizeof in->tapped);
            d->scroll = 0;
        }
        in->motion = (int)d->horizontal; d->horizontal -= in->motion;
        in->wheel = (int)d->scroll; d->scroll -= in->wheel;
        point(d, [d->window mouseLocationOutsideOfEventStream], &in->mouse_x, &in->mouse_y);
        return !d->window.done;
    }
}

int anthill_present(void *ctx, const uint32_t *pixels, int width, int height) {
    @autoreleasepool {
        Desktop *d = ctx;
        CFDataRef bytes = CFDataCreate(NULL, (const UInt8 *)pixels, (CFIndex)width * height * 4);
        if (!bytes) return 0;
        CGDataProviderRef data = CGDataProviderCreateWithCFData(bytes);
        CFRelease(bytes);
        if (!data) return 0;
        CGImageRef image = CGImageCreate(width, height, 8, 32, width * 4, d->color,
            kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst, data, NULL, false, kCGRenderingIntentDefault);
        CGDataProviderRelease(data);
        if (!image) return 0;
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        [d->window.contentView.layer setContents:(id)image];
        [CATransaction commit];
        [CATransaction flush];
        CGImageRelease(image);
        return 1;
    }
}

void anthill_close(void *ctx) {
    @autoreleasepool {
        Desktop *d = ctx;
        anthill_capture(d, 0);
        [d->window setDelegate:nil];
        [d->window close];
        [d->window release];
        CGColorSpaceRelease(d->color);
        free(d);
    }
}

enum { Slots = 4 };
typedef struct {
    AudioQueueRef queue;
    AudioQueueBufferRef buffers[Slots];
    dispatch_semaphore_t ready[Slots];
    int started;
} Sound;
static void returned(void *ctx, AudioQueueRef queue, AudioQueueBufferRef buffer) {
    (void)queue;
    Sound *s = ctx;
    for (int i = 0; i < Slots; ++i) {
        if (buffer == s->buffers[i]) { dispatch_semaphore_signal(s->ready[i]); break; }
    }
}
void anthill_sound_close(void *ctx) {
    Sound *s = ctx;
    if (s->queue) { AudioQueueStop(s->queue, true); AudioQueueDispose(s->queue, true); }
    for (int i = 0; i < Slots; ++i) if (s->ready[i]) dispatch_release(s->ready[i]);
    free(s);
}
void *anthill_sound_open(int rate, int frames) {
    Sound *s = calloc(1, sizeof *s);
    if (!s) return NULL;
    AudioStreamBasicDescription format = {0};
    format.mSampleRate = rate;
    format.mFormatID = kAudioFormatLinearPCM;
    format.mFormatFlags = kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked;
    format.mFramesPerPacket = 1; format.mBytesPerPacket = format.mBytesPerFrame = 2;
    format.mChannelsPerFrame = 1; format.mBitsPerChannel = 16;
    if (AudioQueueNewOutput(&format, returned, s, NULL, NULL, 0, &s->queue) != noErr) goto fail;
    for (int i = 0; i < Slots; ++i) {
        s->ready[i] = dispatch_semaphore_create(0);
        if (!s->ready[i] || AudioQueueAllocateBuffer(s->queue, frames * 2, &s->buffers[i]) != noErr) goto fail;
    }
    return s;
fail:
    anthill_sound_close(s);
    return NULL;
}
int anthill_sound_wait(void *ctx, int slot) {
    Sound *s = ctx;
    return dispatch_semaphore_wait(s->ready[slot], dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC)) == 0;
}
int anthill_sound_write(void *ctx, int slot, const int16_t *data, int count) {
    Sound *s = ctx;
    AudioQueueBufferRef b = s->buffers[slot];
    memcpy(b->mAudioData, data, count * 2);
    b->mAudioDataByteSize = count * 2;
    if (AudioQueueEnqueueBuffer(s->queue, b, 0, NULL) != noErr) return 0;
    if (!s->started) {
        if (AudioQueueStart(s->queue, NULL) != noErr) return 0;
        s->started = 1;
    }
    return 1;
}
