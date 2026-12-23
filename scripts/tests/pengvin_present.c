// Requires VK_EXT_headless_surface. Exercises real WSI calls without a display.
#include <vulkan/vulkan_core.h>
#include <stdio.h>
#include <unistd.h>
#define CHECK(expr) do { VkResult r_ = (expr); if (r_ != VK_SUCCESS) { \
    fprintf(stderr, "%s returned %d\n", #expr, r_); return 1; } } while (0)
int main(void) {
    VkInstance instance;
    const char *ext[] = {"VK_KHR_surface","VK_EXT_headless_surface"};
    VkInstanceCreateInfo ic = {.sType=VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,
        .enabledExtensionCount=2, .ppEnabledExtensionNames=ext};
    CHECK(vkCreateInstance(&ic,NULL,&instance));
    VkSurfaceKHR surface;
    VkHeadlessSurfaceCreateInfoEXT hc = {.sType=VK_STRUCTURE_TYPE_HEADLESS_SURFACE_CREATE_INFO_EXT};
    PFN_vkCreateHeadlessSurfaceEXT create = (PFN_vkCreateHeadlessSurfaceEXT)
        vkGetInstanceProcAddr(instance,"vkCreateHeadlessSurfaceEXT");
    if (!create) return 1;
    CHECK(create(instance,&hc,NULL,&surface));
    VkPhysicalDevice gpu;
    uint32_t n = 1;
    CHECK(vkEnumeratePhysicalDevices(instance,&n,&gpu));
    if (!n) return 1;
    VkSurfaceCapabilitiesKHR caps;
    CHECK(vkGetPhysicalDeviceSurfaceCapabilitiesKHR(gpu,surface,&caps));
    VkSurfaceFormatKHR formats[256];
    n = 256;
    CHECK(vkGetPhysicalDeviceSurfaceFormatsKHR(gpu,surface,&n,formats));
    if (!n) return 1;
    float priority = 1;
    VkDeviceQueueCreateInfo qc = {.sType=VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO,
        .queueCount=1,.pQueuePriorities=&priority};
    const char *devext = "VK_KHR_swapchain";
    VkDeviceCreateInfo dc = {.sType=VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO,.queueCreateInfoCount=1,
        .pQueueCreateInfos=&qc,.enabledExtensionCount=1,.ppEnabledExtensionNames=&devext};
    VkDevice device;
    CHECK(vkCreateDevice(gpu,&dc,NULL,&device));
    VkQueue queue;
    vkGetDeviceQueue(device,0,0,&queue);
    VkSwapchainCreateInfoKHR sc = {.sType=VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR,
        .surface=surface,.minImageCount=caps.minImageCount,.imageFormat=formats[0].format,
        .imageColorSpace=formats[0].colorSpace,.imageExtent={128,128},.imageArrayLayers=1,
        .imageUsage=VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT,.preTransform=caps.currentTransform,
        .compositeAlpha=VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR,.presentMode=VK_PRESENT_MODE_FIFO_KHR};
    VkSwapchainKHR chain;
    CHECK(vkCreateSwapchainKHR(device,&sc,NULL,&chain));
    VkImage images[64];
    n = 64;
    CHECK(vkGetSwapchainImagesKHR(device,chain,&n,images));
    VkCommandPool pool;
    VkCommandPoolCreateInfo pc = {.sType=VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO,
        .flags=VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT};
    CHECK(vkCreateCommandPool(device,&pc,NULL,&pool));
    VkCommandBuffer cb;
    VkCommandBufferAllocateInfo ac = {.sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,
        .commandPool=pool,.commandBufferCount=1};
    CHECK(vkAllocateCommandBuffers(device,&ac,&cb));
    VkFence fence;
    VkFenceCreateInfo fc = {.sType=VK_STRUCTURE_TYPE_FENCE_CREATE_INFO};
    CHECK(vkCreateFence(device,&fc,NULL,&fence));
    PFN_vkQueuePresentKHR present = (PFN_vkQueuePresentKHR)vkGetDeviceProcAddr(device,"vkQueuePresentKHR");
    for (unsigned j=0; j<1601; j++) {
        uint32_t index;
        CHECK(vkAcquireNextImageKHR(device,chain,UINT64_MAX,VK_NULL_HANDLE,fence,&index));
        CHECK(vkWaitForFences(device,1,&fence,VK_TRUE,UINT64_MAX));
        CHECK(vkResetFences(device,1,&fence));
        VkCommandBufferBeginInfo begin = {.sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
        CHECK(vkBeginCommandBuffer(cb,&begin));
        VkImageMemoryBarrier barrier = {.sType=VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER,
            .oldLayout=VK_IMAGE_LAYOUT_UNDEFINED,.newLayout=VK_IMAGE_LAYOUT_PRESENT_SRC_KHR,
            .srcQueueFamilyIndex=VK_QUEUE_FAMILY_IGNORED,.dstQueueFamilyIndex=VK_QUEUE_FAMILY_IGNORED,
            .image=images[index],.subresourceRange={VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,1}};
        vkCmdPipelineBarrier(cb,VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT,VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT,
            0,0,NULL,0,NULL,1,&barrier);
        CHECK(vkEndCommandBuffer(cb));
        VkSubmitInfo submit = {.sType=VK_STRUCTURE_TYPE_SUBMIT_INFO,.commandBufferCount=1,.pCommandBuffers=&cb};
        CHECK(vkQueueSubmit(queue,1,&submit,VK_NULL_HANDLE));
        CHECK(vkQueueWaitIdle(queue));
        VkPresentInfoKHR info = {.sType=VK_STRUCTURE_TYPE_PRESENT_INFO_KHR,
            .swapchainCount=1,.pSwapchains=&chain,.pImageIndices=&index};
        CHECK(present(queue,&info));
        usleep(20000);
    }
    CHECK(vkDeviceWaitIdle(device));
    vkDestroyFence(device,fence,NULL);
    vkDestroyCommandPool(device,pool,NULL);
    vkDestroySwapchainKHR(device,chain,NULL);
    vkDestroyDevice(device,NULL);
    vkDestroySurfaceKHR(instance,surface,NULL);
    vkDestroyInstance(instance,NULL);
    return 0;
}
