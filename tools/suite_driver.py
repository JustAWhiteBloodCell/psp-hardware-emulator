#!/usr/bin/env python3
"""Select the software Vulkan driver of Mesa, and tell which driver the loader gives.

A child process asks the loader, because the loader reads the driver from its environment.
"""
import ctypes
import subprocess
import sys
from pathlib import Path

DRIVERS = Path("/usr/share/vulkan/icd.d")
# Numbers from the Vulkan headers.
VULKAN_1_2 = 1 << 22 | 2 << 12
DRIVER_LLVMPIPE = 13
APPLICATION, INSTANCE, PROPERTIES, DRIVER = 0, 1, 1000059001, 1000196000
LOADER = "libvulkan.so.1"


class DriverError(Exception):
    pass


class Application(ctypes.Structure):
    _fields_ = [("kind", ctypes.c_uint32), ("next", ctypes.c_void_p), ("name", ctypes.c_char_p),
                ("version", ctypes.c_uint32), ("engine", ctypes.c_char_p),
                ("engine_version", ctypes.c_uint32), ("api", ctypes.c_uint32)]


class Instance(ctypes.Structure):
    _fields_ = [("kind", ctypes.c_uint32), ("next", ctypes.c_void_p), ("flags", ctypes.c_uint32),
                ("application", ctypes.POINTER(Application)), ("layers", ctypes.c_uint32),
                ("layer_names", ctypes.c_void_p), ("extensions", ctypes.c_uint32),
                ("extension_names", ctypes.c_void_p)]


class Driver(ctypes.Structure):
    _fields_ = [("kind", ctypes.c_uint32), ("next", ctypes.c_void_p), ("id", ctypes.c_uint32),
                ("name", ctypes.c_char * 256), ("info", ctypes.c_char * 256),
                ("conformance", ctypes.c_uint8 * 4)]


class Properties(ctypes.Structure):
    """The start of VkPhysicalDeviceProperties2. The driver writes less than 4 KiB after it."""
    _fields_ = [("kind", ctypes.c_uint32), ("next", ctypes.POINTER(Driver)),
                ("numbers", ctypes.c_uint32 * 5), ("name", ctypes.c_char * 256),
                ("others", ctypes.c_uint8 * 4096)]


def environment():
    """Give an environment with only the software driver, no display and no files of the host."""
    # The name of the file is different in each Linux distribution.
    files = sorted(DRIVERS.glob("lvp_icd*"))
    if not files:
        raise DriverError(f"install the software Vulkan driver of Mesa: no lvp_icd* in {DRIVERS}")
    # An old loader knows only the second name.
    return {"VK_DRIVER_FILES": str(files[0]), "VK_ICD_FILENAMES": str(files[0]),
            "MESA_SHADER_CACHE_DISABLE": "true", "SDL_VIDEODRIVER": "offscreen", "LC_ALL": "C"}


def software_driver(variables):
    """Give the name and the version of the driver. Refuse a driver for a real GPU."""
    run = subprocess.run([sys.executable, "-I", __file__], env=variables, capture_output=True,
                         text=True)
    if run.returncode:
        raise DriverError(run.stderr.strip() or "the question to the Vulkan loader failed")
    return run.stdout.strip()


def call(function, *arguments):
    if result := function(*arguments):
        raise DriverError(f"{function.__name__} gives {result}")


def devices():
    """Give the driver and the name of each GPU."""
    vulkan = ctypes.CDLL(LOADER)
    application = Application(kind=APPLICATION, api=VULKAN_1_2)
    info = Instance(kind=INSTANCE, application=ctypes.pointer(application))
    instance, count = ctypes.c_void_p(), ctypes.c_uint32()
    call(vulkan.vkCreateInstance, ctypes.byref(info), None, ctypes.byref(instance))
    call(vulkan.vkEnumeratePhysicalDevices, instance, ctypes.byref(count), None)
    handles = (ctypes.c_void_p * count.value)()
    call(vulkan.vkEnumeratePhysicalDevices, instance, ctypes.byref(count), handles)
    for handle in handles:
        driver = Driver(kind=DRIVER)
        properties = Properties(kind=PROPERTIES, next=ctypes.pointer(driver))
        vulkan.vkGetPhysicalDeviceProperties2(ctypes.c_void_p(handle), ctypes.byref(properties))
        yield driver, properties.name.decode()


def describe(found):
    if len(found) != 1 or found[0][0].id != DRIVER_LLVMPIPE:
        names = ", ".join(name for _, name in found) or "no GPU"
        raise DriverError(f"this is not the software driver: {names}")
    driver, name = found[0]
    return f"{driver.info.decode()}, {name}"


def main():
    try:
        print(describe(list(devices())))
    except (DriverError, OSError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
