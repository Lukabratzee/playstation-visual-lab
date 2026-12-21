#ifndef PSVL_TVOS_H
#define PSVL_TVOS_H

#include <stdbool.h>
#include <stdint.h>

typedef struct PsvlTvosHandle PsvlTvosHandle;

PsvlTvosHandle *psvl_tvos_create(
    void *metal_layer,
    uint32_t width,
    uint32_t height,
    const char *config_dir,
    const char *plex_token,
    const char *plex_servers);

void psvl_tvos_resize(PsvlTvosHandle *handle, uint32_t width, uint32_t height);
void psvl_tvos_render_frame(PsvlTvosHandle *handle);
bool psvl_tvos_on_action(PsvlTvosHandle *handle, int32_t action);
void psvl_tvos_destroy(PsvlTvosHandle *handle);

#endif
