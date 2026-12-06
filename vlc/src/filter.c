#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
# include <winsock2.h>
int poll(struct pollfd *, unsigned, int);
#else
# include <poll.h>
#endif
#define MODULE_STRING "cinema_glow"
#include <vlc_common.h>
#include <vlc_plugin.h>
#include <vlc_filter.h>
#include <vlc_picture.h>

struct filter_sys_t {
    unsigned width, height, pad_x, pad_y;
    int full_range;
    int initialized;
    unsigned brightness, spread, smoothing;
    float palettes[3][2][8];
};

void cinema_glow_plane(const uint8_t *src, size_t src_pitch,
                       uint8_t *dst, size_t dst_pitch,
                       size_t width, size_t height,
                       size_t pad, int vertical,
                       uint8_t neutral, float palette[2][8], int initialized,
                       unsigned brightness, unsigned spread, unsigned smoothing);

static int Open(vlc_object_t *);
static void Close(vlc_object_t *);
static picture_t *Filter(filter_t *, picture_t *);

vlc_module_begin()
    set_shortname("Cinema Glow")
    set_description("Cinema Glow ambient lighting")
    set_category(CAT_VIDEO)
    set_subcategory(SUBCAT_VIDEO_VFILTER)
    set_capability("video filter", 1)
    set_callbacks(Open, Close)
    add_shortcut("cinema-glow")
vlc_module_end()

/* Bounded decimal parser: no locale-dependent floating-point conversion. */
static unsigned parse_number(const char **p, unsigned max)
{
    unsigned value = 0;
    if (!*p || **p < '0' || **p > '9') return max + 1;
    while (**p >= '0' && **p <= '9') {
        value = value * 10 + (unsigned)(**p - '0');
        ++*p;
        if (value > max) return max + 1;
    }
    return value;
}
static unsigned setting(const char *name, unsigned fallback)
{
    const char *p = getenv(name);
    if (!p) return fallback;
    unsigned value = parse_number(&p, 100);
    return value <= 100 && !*p ? value : fallback;
}
static int Open(vlc_object_t *object)
{
    filter_t *filter = (filter_t *)object;
    const video_format_t *in = &filter->fmt_in.video;
    msg_Dbg(filter, "Cinema Glow input chroma %.4s, canvas change %d", (const char *)&in->i_chroma, filter->b_allow_fmt_out_change);
    if (!filter->b_allow_fmt_out_change ||
        (in->i_chroma != VLC_CODEC_I420 && in->i_chroma != VLC_CODEC_YV12 &&
         in->i_chroma != VLC_CODEC_J420))
        return VLC_EGENERIC;

    const unsigned width = in->i_visible_width, height = in->i_visible_height;
    if (!width || !height || width > 8192 || height > 8192)
        return VLC_EGENERIC;

    const uint64_t sar_num = in->i_sar_num ? in->i_sar_num : 1;
    const uint64_t sar_den = in->i_sar_den ? in->i_sar_den : 1;
#ifdef _WIN32
    const int display_width = GetSystemMetrics(SM_CXSCREEN);
    const int display_height = GetSystemMetrics(SM_CYSCREEN);
    const bool have_display = display_width > 0 && display_height > 0;
    uint64_t canvas_width = have_display ? (unsigned)display_width : 16;
    uint64_t canvas_height = have_display ? (unsigned)display_height : 9;
#else
    uint64_t canvas_width = 16, canvas_height = 9;
#endif
    const char *aspect = getenv("CINEMA_GLOW_VLC_ASPECT");
    if (aspect && *aspect >= '0' && *aspect <= '9') {
        unsigned w = parse_number(&aspect, 8192);
        if (*aspect == ':') {
            ++aspect;
            unsigned h = parse_number(&aspect, 8192);
            if (!*aspect && w && h && w <= 8192 && h <= 8192) {
                canvas_width = w;
                canvas_height = h;
            }
        }
    }
    const uint64_t h_num = (uint64_t)width * sar_num * canvas_height;
    const uint64_t h_den = sar_den * canvas_width;
    const uint64_t w_num = (uint64_t)height * sar_den * canvas_width;
    const uint64_t w_den = sar_num * canvas_height;
    const uint64_t target_h = (h_num + h_den - 1) / h_den;
    const uint64_t target_w = (w_num + w_den - 1) / w_den;
    if (target_h > 8192 || target_w > 8192)
        return VLC_EGENERIC;

    filter_sys_t *sys = calloc(1, sizeof(*sys));
    if (!sys)
        return VLC_ENOMEM;
    sys->brightness = setting("CINEMA_GLOW_VLC_BRIGHTNESS", 60);
    sys->spread = setting("CINEMA_GLOW_VLC_SPREAD", 22);
    sys->smoothing = setting("CINEMA_GLOW_VLC_SMOOTHING", 82);
    sys->width = width;
    sys->height = height;
    sys->full_range = in->i_chroma == VLC_CODEC_J420 || in->b_color_range_full;
    /* Round each margin to an even size so 4:2:0 chroma remains aligned. */
    if (target_h > height)
        sys->pad_y = (unsigned)((target_h - height + 3) / 4) * 2;
    else if (target_w > width)
        sys->pad_x = (unsigned)((target_w - width + 3) / 4) * 2;

    if (width + 2 * sys->pad_x > 8192 || height + 2 * sys->pad_y > 8192) { free(sys); return VLC_EGENERIC; }
    if (sys->pad_x || sys->pad_y) {
        video_format_t *out = &filter->fmt_out.video;
        out->i_width = out->i_visible_width = width + 2 * sys->pad_x;
        out->i_height = out->i_visible_height = height + 2 * sys->pad_y;
        out->i_x_offset = out->i_y_offset = 0;
    }
    filter->p_sys = sys;
    filter->pf_video_filter = Filter;
    msg_Dbg(filter, "Cinema Glow canvas %ux%u, padding %u x %u",
            width, height, sys->pad_x, sys->pad_y);
    msg_Dbg(filter, "Cinema Glow target aspect %u:%u", (unsigned)canvas_width, (unsigned)canvas_height);
    return VLC_SUCCESS;
}

static void Close(vlc_object_t *object)
{
    free(((filter_t *)object)->p_sys);
}

static picture_t *Filter(filter_t *filter, picture_t *input)
{
    filter_sys_t *sys = filter->p_sys;
    if (!input || !(sys->pad_x || sys->pad_y))
        return input;

    picture_t *output = filter_NewPicture(filter);
    if (!output) {
        picture_Release(input);
        return NULL;
    }

    for (unsigned plane = 0; plane < 3; ++plane) {
        const plane_t *from = input->p + plane;
        const plane_t *to = output->p + plane;
        const unsigned shift = plane != 0;
        const unsigned width = (sys->width + shift) >> shift;
        const unsigned height = (sys->height + shift) >> shift;
        const unsigned x = filter->fmt_in.video.i_x_offset >> shift;
        const unsigned y = filter->fmt_in.video.i_y_offset >> shift;
        const unsigned pad_x = sys->pad_x >> shift, pad_y = sys->pad_y >> shift;
        if (input->i_planes < 3 || output->i_planes < 3 ||
            from->i_pitch <= 0 || from->i_lines <= 0 ||
            to->i_pitch <= 0 || to->i_lines <= 0 ||
            x + width > (unsigned)from->i_pitch || y + height > (unsigned)from->i_lines ||
            width + 2 * pad_x > (unsigned)to->i_pitch ||
            height + 2 * pad_y > (unsigned)to->i_lines) {
            picture_Release(output);
            picture_Release(input);
            return NULL;
        }
        const uint8_t *src = from->p_pixels + y * (size_t)from->i_pitch + x;
        uint8_t *dst = to->p_pixels;
        const uint8_t neutral = plane == 0 ? (sys->full_range ? 0 : 16) : 128;
        cinema_glow_plane(src, from->i_pitch, dst, to->i_pitch, width, height,
                          pad_y ? pad_y : pad_x, pad_x != 0,
                          neutral, sys->palettes[plane], sys->initialized,
                          sys->brightness, sys->spread, sys->smoothing);
        dst += pad_y * (size_t)to->i_pitch + pad_x;
        for (unsigned row = 0; row < height; ++row)
            memcpy(dst + row * (size_t)to->i_pitch, src + row * (size_t)from->i_pitch, width);
    }
    sys->initialized = 1;
    picture_CopyProperties(output, input);
    picture_Release(input);
    return output;
}

#ifdef _WIN32
/* The module has no C runtime initialization. */
BOOL WINAPI cinema_glow_dll_entry(HINSTANCE instance, DWORD reason, LPVOID reserved)
{
    (void)instance;
    (void)reason;
    (void)reserved;
    return TRUE;
}
#endif
