// Linux only. Observe successful presents, leaving all presentation parameters intact.
#include <vulkan/vk_layer.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

typedef struct Instance {
    void *key;
    VkInstance handle;
    PFN_vkGetInstanceProcAddr get;
    PFN_GetPhysicalDeviceProcAddr physical;
    struct Instance *next;
} Instance;

typedef struct Stream {
    VkSwapchainKHR chain;
    FILE *file;
    uint64_t flushed;
    struct Stream *next;
} Stream;

typedef struct Device {
    void *key;
    PFN_vkGetDeviceProcAddr get;
    PFN_vkQueuePresentKHR present;
    PFN_vkDestroySwapchainKHR destroy_chain;
    Stream *streams;
    struct Device *next;
} Device;

// Dispatchable handles from one dispatch table share its first pointer.
// Never hold the map lock across a call to another layer or driver.
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static Instance *instances;
static Device *devices;
static unsigned sequence;

#define DEFINE_LOOKUP(type, name, head) \
static type *name(void *handle, int remove_node) { \
    if (!handle) return NULL; \
    pthread_mutex_lock(&lock); \
    type **p = &head; \
    while (*p && (*p)->key != *(void **)handle) p = &(*p)->next; \
    type *item = *p; \
    if (item && remove_node) *p = item->next; \
    pthread_mutex_unlock(&lock); \
    return item; \
}
DEFINE_LOOKUP(Instance, instance, instances)
DEFINE_LOOKUP(Device, device, devices)

static VkResult create_instance(const VkInstanceCreateInfo *info, const VkAllocationCallbacks *a, VkInstance *out) {
    VkLayerInstanceCreateInfo *ci = (void *)info->pNext;
    while (ci && (ci->sType != VK_STRUCTURE_TYPE_LOADER_INSTANCE_CREATE_INFO || ci->function != VK_LAYER_LINK_INFO))
        ci = (void *)ci->pNext;
    if (!ci || !ci->u.pLayerInfo) return VK_ERROR_INITIALIZATION_FAILED;
    VkLayerInstanceLink *link = ci->u.pLayerInfo;
    Instance *i = calloc(1, sizeof(*i));
    if (!i) return VK_ERROR_OUT_OF_HOST_MEMORY;
    i->get = link->pfnNextGetInstanceProcAddr;
    i->physical = link->pfnNextGetPhysicalDeviceProcAddr;
    ci->u.pLayerInfo = link->pNext;
    PFN_vkCreateInstance create = (PFN_vkCreateInstance)i->get(NULL, "vkCreateInstance");
    VkResult r = create ? create(info, a, out) : VK_ERROR_INITIALIZATION_FAILED;
    if (r != VK_SUCCESS) { free(i); return r; }
    i->key = *(void **)*out;
    i->handle = *out;
    pthread_mutex_lock(&lock);
    i->next = instances;
    instances = i;
    pthread_mutex_unlock(&lock);
    return r;
}

static void destroy_instance(VkInstance h, const VkAllocationCallbacks *a) {
    Instance *i = instance(h, 1);
    if (!i) return;
    ((PFN_vkDestroyInstance)i->get(h, "vkDestroyInstance"))(h, a);
    free(i);
}

static VkResult create_device(VkPhysicalDevice gpu, const VkDeviceCreateInfo *info, const VkAllocationCallbacks *a, VkDevice *out) {
    Instance *i = instance(gpu, 0);
    VkLayerDeviceCreateInfo *ci = (void *)info->pNext;
    while (ci && (ci->sType != VK_STRUCTURE_TYPE_LOADER_DEVICE_CREATE_INFO || ci->function != VK_LAYER_LINK_INFO))
        ci = (void *)ci->pNext;
    if (!i || !ci || !ci->u.pLayerInfo) return VK_ERROR_INITIALIZATION_FAILED;
    VkLayerDeviceLink *link = ci->u.pLayerInfo;
    Device *d = calloc(1, sizeof(*d));
    if (!d) return VK_ERROR_OUT_OF_HOST_MEMORY;
    d->get = link->pfnNextGetDeviceProcAddr;
    PFN_vkCreateDevice create = (PFN_vkCreateDevice)link->pfnNextGetInstanceProcAddr(i->handle, "vkCreateDevice");
    ci->u.pLayerInfo = link->pNext;
    VkResult r = create ? create(gpu, info, a, out) : VK_ERROR_INITIALIZATION_FAILED;
    if (r != VK_SUCCESS) { free(d); return r; }
    d->key = *(void **)*out;
    d->present = (PFN_vkQueuePresentKHR)d->get(*out, "vkQueuePresentKHR");
    d->destroy_chain = (PFN_vkDestroySwapchainKHR)d->get(*out, "vkDestroySwapchainKHR");
    pthread_mutex_lock(&lock);
    d->next = devices;
    devices = d;
    pthread_mutex_unlock(&lock);
    return r;
}

static void close_stream(Stream **p) {
    Stream *s = *p;
    *p = s->next;
    if (s->file) fclose(s->file);
    free(s);
}

static void destroy_device(VkDevice h, const VkAllocationCallbacks *a) {
    Device *d = device(h, 1);
    if (!d) return;
    while (d->streams) close_stream(&d->streams);
    ((PFN_vkDestroyDevice)d->get(h, "vkDestroyDevice"))(h, a);
    free(d);
}

static void destroy_chain(VkDevice h, VkSwapchainKHR chain, const VkAllocationCallbacks *a) {
    Device *d = device(h, 0);
    pthread_mutex_lock(&lock);
    Stream **p = &d->streams;
    while (*p && (*p)->chain != chain) p = &(*p)->next;
    if (*p) close_stream(p);
    pthread_mutex_unlock(&lock);
    d->destroy_chain(h, chain, a);
}

static void sample(Device *d, VkSwapchainKHR chain, uint64_t ns) {
    Stream *s = d->streams;
    while (s && s->chain != chain) s = s->next;
    if (!s) {
        s = calloc(1, sizeof(*s));
        if (!s) return;
        s->chain = chain;
        s->next = d->streams;
        d->streams = s;
        const char *dir = getenv("RUNNERAUTO_CAPTURE");
        char path[4096];
        if (!dir || dir[0] != '/') return;
        int len = snprintf(path, sizeof(path), "%s/present-%d-%u.csv", dir, getpid(), ++sequence);
        if (len < 0 || (size_t)len >= sizeof(path)) return;
        s->file = fopen(path, "wxe");
        if (s->file) fprintf(s->file, "present_ns\n");
    }
    if (!s->file) return;
    fprintf(s->file, "%llu\n", (unsigned long long)ns);
    if (ns - s->flushed >= 250000000) {
        fflush(s->file);
        s->flushed = ns;
    }
}

static VkResult present(VkQueue q, const VkPresentInfoKHR *info) {
    Device *d = device(q, 0);
    VkResult r = d->present(q, info);
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) return r;
    pthread_mutex_lock(&lock);
    for (uint32_t j = 0; j < info->swapchainCount; ++j) {
        VkResult result = info->pResults ? info->pResults[j] : r;
        if (result == VK_SUCCESS || result == VK_SUBOPTIMAL_KHR)
            sample(d, info->pSwapchains[j], (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec);
    }
    pthread_mutex_unlock(&lock);
    return r;
}

#define ENTRY(api, fn) if (!strcmp(name, #api)) return (PFN_vkVoidFunction)fn
static PFN_vkVoidFunction device_entry(const char *name, PFN_vkVoidFunction next) {
    if (!next) return NULL;
    ENTRY(vkDestroyDevice, destroy_device);
    ENTRY(vkQueuePresentKHR, present);
    ENTRY(vkDestroySwapchainKHR, destroy_chain);
    return next;
}
static PFN_vkVoidFunction gdpa(VkDevice h, const char *name) {
    ENTRY(vkGetDeviceProcAddr, gdpa);
    Device *d = device(h, 0);
    return d ? device_entry(name, d->get(h, name)) : NULL;
}
static PFN_vkVoidFunction gipa(VkInstance h, const char *name) {
    ENTRY(vkGetInstanceProcAddr, gipa);
    ENTRY(vkGetDeviceProcAddr, gdpa);
    ENTRY(vkCreateInstance, create_instance);
    ENTRY(vkCreateDevice, create_device);
    ENTRY(vkDestroyInstance, destroy_instance);
    Instance *i = instance(h, 0);
    return i ? device_entry(name, i->get(h, name)) : NULL;
}
static PFN_vkVoidFunction phys(VkInstance h, const char *name) {
    Instance *i = instance(h, 0);
    return i && i->physical ? i->physical(h, name) : NULL;
}
__attribute__((visibility("default")))
VkResult vkNegotiateLoaderLayerInterfaceVersion(VkNegotiateLayerInterface *v) {
    if (v->loaderLayerInterfaceVersion < 2) return VK_ERROR_INITIALIZATION_FAILED;
    v->loaderLayerInterfaceVersion = 2;
    v->pfnGetInstanceProcAddr = gipa;
    v->pfnGetDeviceProcAddr = gdpa;
    v->pfnGetPhysicalDeviceProcAddr = phys;
    return VK_SUCCESS;
}
