/* Interface of the plugins of ExoMotion that are loaded as a library (docs/plugins.md). All texts are UTF-8 with a 0 at the end. */
#ifndef EXOMOTION_PLUGIN_H
#define EXOMOTION_PLUGIN_H

#include <stdint.h>

#ifdef _WIN32
#define EXO_EXPORT __declspec(dllexport)
#else
#define EXO_EXPORT __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
extern "C" {
#endif

/* What is open now. */
typedef struct {
    uint32_t size;      /* of this structure: later versions add fields at the end */
    double position;    /* in seconds */
    const char *file;   /* a path or an address; "" if nothing is open */
} ExoMedia;

/* What ExoMotion offers. `context` is the first parameter of every function. */
typedef struct {
    uint32_t size;
    void *context;
    void (*set_text)(void *context, const char *text);      /* a result that is a text */
    void (*open_file)(void *context, const char *file);     /* a result that is to be opened */
    int32_t (*progress)(void *context, float part);         /* 0 to 1; returns 1 when the user wants to stop */
    void (*fail)(void *context, const char *reason);        /* why it did not work; then return 1 */
} ExoHost;

/* The two functions of the plugin. The second one is called on a thread of its own, one action at a time; 0: it worked. */
EXO_EXPORT uint32_t exomotion_plugin_api(void); /* returns 1 */
EXO_EXPORT int32_t exomotion_plugin_run(const char *action, const ExoMedia *media, const ExoHost *host);

#ifdef __cplusplus
}
#endif
#endif
