/* Replay Lambda pointer commands against the nested provider's SDL queue.
 * Input: width height command x y (local logical pixels). Output: x y in
 * provider thousandths. 7 = left down, 8 = move, 9 = left up, 10 = cancel. */
#include "nildisplay.h"
#include <SDL.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static unsigned row;
static nd_handle session, output;
static SDL_Window *window;

static void fail(const char *what, const char *why) {
    fprintf(stderr, "capture row %u: %s: %s\n", row, what, why);
    exit(1);
}

#define check_nd(call) do { if ((call) != ND_OK) fail(#call, nd_last_error()); } while (0)

static int64_t field(nd_handle event, const char *key) {
    int64_t value;
    check_nd(nd_event_field(event, key, &value));
    return value;
}

static void set_extent(int w, int h) {
    int width, height;
    SDL_GetWindowSize(window, &width, &height);
    if (width != w || height != h) {
        SDL_SetWindowSize(window, w, h);
        SDL_GetWindowSize(window, &width, &height);
    }
    int64_t pixels_x, pixels_y, scale;
    check_nd(nd_output_field(output, "width", &pixels_x));
    check_nd(nd_output_field(output, "height", &pixels_y));
    check_nd(nd_output_field(output, "scale_thousandths", &scale));
    if (width != w || height != h || pixels_x != w || pixels_y != h || scale != 1000)
        fail("window", "requested extent unavailable at 1:1 scale");

    /* Drain initial window and resize notifications before delivering input. */
    nd_handle queued;
    for (;;) {
        check_nd(nd_poll(session, &queued));
        if (!queued) break;
        check_nd(nd_release_event(queued));
    }
}

static void capture(int command, int x, int y) {
    SDL_Event event = {0};
    int expected;
    if (command == 8) {
        event.motion.type = SDL_MOUSEMOTION;
        event.motion.windowID = SDL_GetWindowID(window);
        event.motion.x = x;
        event.motion.y = y;
        expected = ND_POINTER_MOVED;
    } else {
        event.button.type = command == 7 ? SDL_MOUSEBUTTONDOWN : SDL_MOUSEBUTTONUP;
        event.button.windowID = SDL_GetWindowID(window);
        event.button.button = SDL_BUTTON_LEFT;
        event.button.state = command == 7 ? SDL_PRESSED : SDL_RELEASED;
        event.button.x = x;
        event.button.y = y;
        expected = command == 7 ? ND_POINTER_PRESSED : ND_POINTER_RELEASED;
    }
    if (SDL_PushEvent(&event) != 1) fail("SDL_PushEvent", SDL_GetError());
    nd_handle snapshot;
    /* SDL can put a poll-cycle sentinel ahead of the injected event. Use
     * the provider's bounded wait, as in its own nested input test. */
    for (;;) {
        check_nd(nd_wait(session, 100, &snapshot));
        if (!snapshot || field(snapshot, "output") != output)
            fail("input", "missing provider event for the selected output");
        if (field(snapshot, "kind") != ND_OUTPUT_CHANGED) break;
        check_nd(nd_release_event(snapshot));
    }
    if (field(snapshot, "kind") != expected ||
        (command != 8 && field(snapshot, "button") != ND_BUTTON_LEFT))
        fail("input", "expected matching provider pointer event");
    int64_t px = field(snapshot, "x_thousandths");
    int64_t py = field(snapshot, "y_thousandths");
    check_nd(nd_release_event(snapshot));
    printf("%" PRId64 " %" PRId64 "\n", px, py);
}

/* Paint the Clock, a separately colored grip and both sides of the
 * Clock/Geometry dock boundary. Check every pixel of the presented SDL surface. */
static void check_fill(int width, int height) {
    set_extent(width, height);
    for (int role = ND_ROLE_FIELD; role <= ND_ROLE_ACCENT; ++role)
        check_nd(nd_set_role(output, role, role * 32, 0, 0, 255));
    nd_handle frame;
    check_nd(nd_begin_frame(output, &frame));
    check_nd(nd_push_fill(frame, 0, 0, 1000, 1000, ND_ROLE_FIELD));
    check_nd(nd_push_fill(frame, 15, 0, 130, 80, ND_ROLE_INK));
    check_nd(nd_push_fill(frame, 145, 0, 130, 80, ND_ROLE_DISPLAY));
    check_nd(nd_push_fill(frame, 65, 180, 415, 640, ND_ROLE_LINE));
    check_nd(nd_push_fill(frame, 444, 770, 36, 50, ND_ROLE_ACCENT));
    check_nd(nd_submit_frame(frame));
    SDL_Surface *front = SDL_GetWindowSurface(window);
    if (!front) fail("screen", SDL_GetError());
    SDL_Surface *rgb = SDL_ConvertSurfaceFormat(front, SDL_PIXELFORMAT_RGB24, 0);
    if (!rgb || rgb->w != width || rgb->h != height) fail("format", SDL_GetError());
    int differences = 0;
    for (int y = 0; y < height; ++y) {
        const unsigned char *line = (const unsigned char *)rgb->pixels + y * rgb->pitch;
        for (int x = 0; x < width; ++x) {
            int role = ND_ROLE_FIELD;
            if (y < height * 80 / 1000 && x >= width * 15 / 1000 && x < width * 275 / 1000)
                role = x < width * 145 / 1000 ? ND_ROLE_INK : ND_ROLE_DISPLAY;
            if (x >= width * 65 / 1000 && x < width * 480 / 1000 &&
                y >= height * 180 / 1000 && y < height * 820 / 1000)
                role = x >= width * 444 / 1000 && y >= height * 770 / 1000 ? ND_ROLE_ACCENT : ND_ROLE_LINE;
            if (line[3*x] != role * 32 || line[3*x+1] || line[3*x+2]) differences++;
        }
    }
    SDL_FreeSurface(rgb);
    printf("%d %d %d\n", width, height, differences);
}

int main(int argc, char **argv) {
    SDL_setenv("ND_CAPTURE_PNG", "", 1);
    if (SDL_setenv("SDL_VIDEODRIVER", "dummy", 1) != 0)
        fail("SDL_setenv", "cannot select dummy driver");
    int32_t version;
    check_nd(nd_abi_version(&version));
    if (version != ND_ABI_VERSION) fail("display", "ABI mismatch");
    check_nd(nd_open_session(&session));
    check_nd(nd_output_at(session, 0, &output));
    /* This process owns just the provider's first and only SDL window. */
    window = SDL_GetWindowFromID(1);
    if (!window || strcmp(SDL_GetCurrentVideoDriver(), "dummy"))
        fail("display", "expected one dummy window");
    if (argc == 2 && !strcmp(argv[1], "--paint")) {
        check_fill(1000, 1000);
        check_fill(1280, 800);
        check_fill(1365, 769);
        check_nd(nd_close_session(session));
        return 0;
    }
    if (argc != 1) fail("usage", "capture [--paint]");
    char line[256], extra;
    while (fgets(line, sizeof line, stdin)) {
        ++row;
        int w, h, command, x, y;
        if ((!strchr(line, '\n') && !feof(stdin)) ||
            sscanf(line, "%d %d %d %d %d %c", &w, &h, &command, &x, &y, &extra) != 5 ||
            w <= 0 || h <= 0 || command < 7 || command > 10)
            fail("input", "expected width height command(7..10) x y");
        if (command == 10) {
            puts("0 0");
        } else {
            set_extent(w, h);
            capture(command, x, y);
        }
        if (fflush(stdout)) fail("output", "write error");
    }
    if (ferror(stdin)) fail("input", "read error");
    check_nd(nd_close_session(session));
    return 0;
}
