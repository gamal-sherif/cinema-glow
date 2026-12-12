#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
# include <winsock2.h>
int poll(struct pollfd *, unsigned, int);
#else
# include <poll.h>
#endif
#define MODULE_STRING "cinema_glow_embedded"
#include <vlc_common.h>
#include <vlc_plugin.h>
#include <vlc_filter.h>
#include <vlc_picture.h>

/* Matches the Rust detector's C layout. A zeroed instance starts inactive. */
struct bar_detector {
    size_t active, pending;
    int64_t since, last;
    size_t width, height;
};

struct filter_sys_t {
    unsigned width, height, pad_x, pad_y;
    int full_range;
    int initialized;
    unsigned brightness, spread, smoothing, edge_feather;
    float palettes[3][2][2][8];
    float embedded_palettes[3][2][2][8];
    struct bar_detector detector;
    size_t embedded;
    bool detect_black_bars;
    bool blur, adaptive;
    unsigned saturation, warmth, cut_transition;
    bool custom_cut;
    int64_t last_frame, cut_until;
    float scene_luma, adaptive_level;
    bool scene_initialized;
    bool yv12;
};

struct visual_options {
    unsigned blur, saturation;
    int warmth;
    unsigned plane, cut_smoothing;
};
size_t cinema_glow_detect(struct bar_detector *, const uint8_t *, size_t,
                          size_t, size_t, int64_t, uint8_t);
void cinema_glow_plane(const uint8_t *src, size_t src_pitch,
                       uint8_t *dst, size_t dst_pitch,
                       size_t width, size_t height,
                       size_t pad, int vertical,
                       uint8_t neutral, float palette[2][2][8], int initialized,
                       unsigned brightness, unsigned spread, unsigned smoothing,
                       size_t feather);
void cinema_glow_plane_visual(const uint8_t *src, size_t src_pitch,
                       uint8_t *dst, size_t dst_pitch,
                       size_t width, size_t height, size_t pad, int vertical,
                       uint8_t neutral, float palette[2][2][8], int initialized,
                       unsigned brightness, unsigned spread, unsigned smoothing,
                       size_t feather, const struct visual_options *options);

static int Open(vlc_object_t *);
static void Close(vlc_object_t *);
static picture_t *Filter(filter_t *, picture_t *);
static void Flush(filter_t *);

vlc_module_begin()
    set_shortname("Cinema Glow")
    set_description("Cinema Glow ambient lighting")
    set_category(CAT_VIDEO)
    set_subcategory(SUBCAT_VIDEO_VFILTER)
    set_capability("video filter", 1)
    set_callbacks(Open, Close)
    add_shortcut("cinema-glow", "cinema_glow", "cinema-glow-portable")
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
static unsigned setting(const char *name, unsigned fallback, unsigned max)
{
    const char *p = getenv(name);
    if (!p) return fallback;
    unsigned value = parse_number(&p, max);
    return value <= max && !*p ? value : fallback;
}
static int Open(vlc_object_t *object)
{
    filter_t *filter = (filter_t *)object;
    const video_format_t *in = &filter->fmt_in.video;
    msg_Dbg(filter, "Cinema Glow input chroma %.4s, canvas change %d", (const char *)&in->i_chroma, filter->b_allow_fmt_out_change);
    if (in->i_chroma != VLC_CODEC_I420 && in->i_chroma != VLC_CODEC_YV12 &&
        in->i_chroma != VLC_CODEC_J420)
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
    unsigned default_brightness = 60, default_spread = 22, default_feather = 2;
    const char *preset = getenv("CINEMA_GLOW_VLC_PRESET");
    if (preset && !strcmp(preset, "subtle")) {
        default_brightness = 35; default_spread = 12; default_feather = 1;
    } else if (preset && !strcmp(preset, "vivid")) {
        default_brightness = 80; default_spread = 50; default_feather = 3;
    }
    sys->brightness = setting("CINEMA_GLOW_VLC_BRIGHTNESS", default_brightness, 100);
    sys->spread = setting("CINEMA_GLOW_VLC_SPREAD", default_spread, 100);
    sys->smoothing = setting("CINEMA_GLOW_VLC_SMOOTHING", 82, 100);
    sys->edge_feather = setting("CINEMA_GLOW_VLC_EDGE_FEATHER", default_feather, 4);
    const char *mode = getenv("CINEMA_GLOW_VLC_MODE");
    sys->blur = mode && !strcmp(mode, "blurred");
    sys->adaptive = setting("CINEMA_GLOW_VLC_ADAPTIVE_BRIGHTNESS", 0, 1) != 0;
    sys->saturation = setting("CINEMA_GLOW_VLC_SATURATION", 100, 200);
    sys->warmth = setting("CINEMA_GLOW_VLC_WARMTH", 100, 200);
    sys->custom_cut = getenv("CINEMA_GLOW_VLC_CUT_TRANSITION") != NULL;
    sys->cut_transition = setting("CINEMA_GLOW_VLC_CUT_TRANSITION", 0, 2000);
    sys->detect_black_bars = setting("CINEMA_GLOW_VLC_DETECT_BLACK_BARS", 0, 1) != 0;
    if (!filter->b_allow_fmt_out_change && !sys->detect_black_bars) {
        free(sys);
        return VLC_EGENERIC;
    }
    sys->width = width;
    sys->height = height;
    sys->full_range = in->i_chroma == VLC_CODEC_J420 || in->b_color_range_full;
    sys->yv12 = in->i_chroma == VLC_CODEC_YV12;
    /* Round each margin to an even size so 4:2:0 chroma remains aligned. */
    if (filter->b_allow_fmt_out_change) {
        if (target_h > height)
            sys->pad_y = (unsigned)((target_h - height + 3) / 4) * 2;
        else if (target_w > width)
            sys->pad_x = (unsigned)((target_w - width + 3) / 4) * 2;
    }

    if (width + 2 * sys->pad_x > 8192 || height + 2 * sys->pad_y > 8192) { free(sys); return VLC_EGENERIC; }
    if (sys->pad_x || sys->pad_y) {
        video_format_t *out = &filter->fmt_out.video;
        out->i_width = out->i_visible_width = width + 2 * sys->pad_x;
        out->i_height = out->i_visible_height = height + 2 * sys->pad_y;
        out->i_x_offset = out->i_y_offset = 0;
    }
    filter->p_sys = sys;
    filter->pf_video_filter = Filter;
    filter->pf_flush = Flush;
    msg_Dbg(filter, "Cinema Glow canvas %ux%u, padding %u x %u",
            width, height, sys->pad_x, sys->pad_y);
    msg_Dbg(filter, "Cinema Glow target aspect %u:%u", (unsigned)canvas_width, (unsigned)canvas_height);
    return VLC_SUCCESS;
}

static void Close(vlc_object_t *object)
{
    free(((filter_t *)object)->p_sys);
}

static void Flush(filter_t *filter)
{
    filter_sys_t *sys = filter->p_sys;
    memset(&sys->detector, 0, sizeof(sys->detector));
    sys->embedded = 0;
    sys->initialized = 0;
    sys->scene_initialized = false;
    sys->cut_until = 0;
}

static unsigned feather_width(unsigned depth, unsigned pad, unsigned percent)
{
    const unsigned requested = depth * percent / 100;
    return requested < pad / 4 ? requested : pad / 4;
}

static picture_t *Filter(filter_t *filter, picture_t *input)
{
    filter_sys_t *sys = filter->p_sys;
    if (!input)
        return input;

    const bool padded = sys->pad_x || sys->pad_y;
    const unsigned offset_x = filter->fmt_in.video.i_x_offset;
    const unsigned offset_y = filter->fmt_in.video.i_y_offset;
    size_t embedded = 0;
    if (sys->detect_black_bars && sys->brightness && input->i_planes >= 3) {
        const plane_t *luma = input->p;
        if (luma->i_pitch > 0 && luma->i_lines > 0 &&
            offset_x + sys->width <= (unsigned)luma->i_pitch &&
            offset_y + sys->height <= (unsigned)luma->i_lines) {
            embedded = cinema_glow_detect(&sys->detector,
                luma->p_pixels + offset_y * (size_t)luma->i_pitch + offset_x,
                luma->i_pitch, sys->width, sys->height, input->date, sys->full_range ? 0 : 16);
        }
    }
    if (!padded && !embedded) {
        sys->embedded = 0;
        return input;
    }
    unsigned brightness = sys->brightness;
    unsigned cut_smoothing = 100;
    bool cut_active = false;
    if ((sys->adaptive || sys->custom_cut) && input->i_planes >= 3) {
        const plane_t *luma = input->p;
        if (luma->i_pitch > 0 && luma->i_lines > 0 &&
            offset_x + sys->width <= (unsigned)luma->i_pitch &&
            offset_y + sys->height <= (unsigned)luma->i_lines) {
            unsigned sum = 0;
            for (unsigned y = 1; y <= 8; ++y)
                for (unsigned x = 1; x <= 8; ++x)
                    sum += luma->p_pixels[(offset_y + y * sys->height / 9) * (size_t)luma->i_pitch
                                          + offset_x + x * sys->width / 9];
            const float current = sum / 64.0f;
            int64_t elapsed = 0;
            if (sys->scene_initialized && input->date >= sys->last_frame &&
                input->date - sys->last_frame <= 1000000) {
                elapsed = input->date - sys->last_frame;
            } else {
                sys->scene_initialized = false;
            }
            if (!sys->scene_initialized) {
                sys->adaptive_level = 0.55f + current * 0.75f / 255.0f;
                sys->scene_luma = current;
                sys->cut_until = 0;
            } else {
                float difference = current - sys->scene_luma;
                if (difference > 36.0f || difference < -36.0f)
                    sys->cut_until = input->date + (int64_t)sys->cut_transition * 1000;
                if (sys->adaptive) {
                    float target = 0.55f + current * 0.75f / 255.0f;
                    if (target > 1.0f) target = 1.0f;
                    const float weight = (float)elapsed / (2000000.0f + (float)elapsed);
                    sys->adaptive_level += (target - sys->adaptive_level) * weight;
                }
                sys->scene_luma = current;
            }
            if (sys->adaptive) {
                float level = sys->adaptive_level;
                if (level > 1.0f) level = 1.0f;
                brightness = (unsigned)(brightness * level);
            }
            cut_active = sys->custom_cut && sys->cut_transition && input->date < sys->cut_until;
            if (cut_active)
                cut_smoothing = (unsigned)((elapsed > 0 ? elapsed : 0) * 100 /
                    (elapsed + (int64_t)sys->cut_transition * 1000));
            sys->last_frame = input->date;
            sys->scene_initialized = true;
        }
    }
    const unsigned depth = sys->pad_x ? sys->width : sys->height;
    const unsigned pad = sys->pad_x ? sys->pad_x : sys->pad_y;
    const unsigned feather = feather_width(depth, pad, sys->edge_feather);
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
        const unsigned dst_x = padded ? 0 : x, dst_y = padded ? 0 : y;
        const unsigned pad_x = sys->pad_x >> shift, pad_y = sys->pad_y >> shift;
        if (input->i_planes < 3 || output->i_planes < 3 ||
            from->i_pitch <= 0 || from->i_lines <= 0 ||
            to->i_pitch <= 0 || to->i_lines <= 0 ||
            x + width > (unsigned)from->i_pitch || y + height > (unsigned)from->i_lines ||
            dst_x + width + 2 * pad_x > (unsigned)to->i_pitch ||
            dst_y + height + 2 * pad_y > (unsigned)to->i_lines) {
            picture_Release(output);
            picture_Release(input);
            return NULL;
        }
        const uint8_t *src = from->p_pixels + y * (size_t)from->i_pitch + x;
        uint8_t *dst = to->p_pixels + dst_y * (size_t)to->i_pitch + dst_x;
        const uint8_t neutral = plane == 0 ? (sys->full_range ? 0 : 16) : 128;
        const struct visual_options options = {
            sys->blur, sys->saturation, (int)sys->warmth - 100,
            plane == 0 ? 0 : (sys->yv12 ? 3 - plane : plane), cut_smoothing
        };
        const unsigned smoothing = cut_active ? cut_smoothing : sys->smoothing;
        if (padded)
            cinema_glow_plane_visual(src, from->i_pitch, dst, to->i_pitch, width, height,
                          pad_y ? pad_y : pad_x, pad_x != 0,
                          neutral, sys->palettes[plane], sys->initialized,
                          brightness, sys->spread, smoothing,
                          (feather + shift) >> shift, &options);
        if (embedded) {
            const bool vertical = (embedded & 1) != 0;
            const unsigned size = embedded & ~(size_t)1;
            const unsigned inset = size >> shift;
            const unsigned left = vertical ? inset : 0, top = vertical ? 0 : inset;
            const unsigned embedded_depth = (vertical ? sys->width : sys->height) - 2 * size;
            const unsigned across_pad = vertical ? sys->pad_x : sys->pad_y;
            const unsigned blend = feather_width(embedded_depth, size + across_pad, sys->edge_feather);
            cinema_glow_plane_visual(src + top * (size_t)from->i_pitch + left, from->i_pitch,
                dst + (vertical ? pad_y * (size_t)to->i_pitch : pad_x), to->i_pitch,
                width - 2 * left, height - 2 * top, inset + (across_pad >> shift), vertical,
                neutral, sys->embedded_palettes[plane], sys->embedded == embedded,
                brightness, sys->spread, smoothing, (blend + shift) >> shift, &options);
        }
    }
    sys->initialized = 1;
    sys->embedded = embedded;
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
