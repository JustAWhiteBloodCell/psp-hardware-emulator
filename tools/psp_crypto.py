"""The cryptography of the firmware files. It contains no keys."""
import ctypes
import ctypes.util
import functools
import hashlib

NUMBER_SIZE = 21
CURVE_SIZE = 7 * NUMBER_SIZE  # p, a, order, base point, public point


@functools.cache
def load_libcrypto():
    name = ctypes.util.find_library("crypto")
    if not name:
        raise OSError("this tool needs libcrypto from OpenSSL")
    lib = ctypes.CDLL(name)
    lib.EVP_CIPHER_CTX_new.restype = ctypes.c_void_p
    lib.EVP_aes_128_cbc.restype = ctypes.c_void_p
    lib.EVP_des_ede3_cbc.restype = ctypes.c_void_p
    lib.EVP_CIPHER_CTX_free.argtypes = [ctypes.c_void_p]
    lib.EVP_CIPHER_CTX_set_padding.argtypes = [ctypes.c_void_p, ctypes.c_int]
    lib.EVP_CipherInit_ex.argtypes = [ctypes.c_void_p] * 3 + [ctypes.c_char_p] * 2 + [ctypes.c_int]
    lib.EVP_CipherUpdate.argtypes = [
        ctypes.c_void_p, ctypes.c_char_p, ctypes.POINTER(ctypes.c_int), ctypes.c_char_p, ctypes.c_int]
    return lib


def aes_cbc(key, data, encrypt=False):
    """AES-128 in CBC mode, with an IV of zero and no padding. KIRK uses only this form."""
    if len(key) != 16 or len(data) % 16:
        raise ValueError("AES needs a 16-byte key and full blocks")
    return run_cipher(load_libcrypto().EVP_aes_128_cbc(), key, bytes(16), data, encrypt)


def des_cbc(key, start, data, encrypt=False):
    """DES in CBC mode with no padding. OpenSSL 3 has only triple DES in its usual provider.

    With three equal keys, the result is the same.
    """
    if len(key) != 8 or len(start) != 8 or len(data) % 8:
        raise ValueError("DES needs a key and a start value of 8 bytes, and full blocks")
    return run_cipher(load_libcrypto().EVP_des_ede3_cbc(), 3 * key, start, data, encrypt)


def run_cipher(cipher, key, start, data, encrypt):
    lib = load_libcrypto()
    context = lib.EVP_CIPHER_CTX_new()
    try:
        out, size = ctypes.create_string_buffer(len(data) + 16), ctypes.c_int()
        if not (lib.EVP_CipherInit_ex(context, cipher, None, key, start, encrypt)
                and lib.EVP_CIPHER_CTX_set_padding(context, 0)
                and lib.EVP_CipherUpdate(context, out, ctypes.byref(size), data, len(data))
                and size.value == len(data)):
            raise OSError("libcrypto reported an error")
        return out.raw[:len(data)]
    finally:
        lib.EVP_CIPHER_CTX_free(context)


def xor(a, b):
    return bytes(x ^ y for x, y in zip(a, b, strict=True))


def cmac(key, data):
    """AES-CMAC from RFC 4493, for data that has full blocks only."""
    start = int.from_bytes(aes_cbc(key, bytes(16), encrypt=True))
    subkey = (start << 1 ^ (0x87 if start >> 127 else 0)) & (1 << 128) - 1
    last = xor(data[-16:], subkey.to_bytes(16))
    return aes_cbc(key, data[:-16] + last, encrypt=True)[-16:]


def add(left, right, p, a):
    """Add two points of an elliptic curve. None is the point at infinity."""
    if left is None or right is None:
        return left or right
    (x1, y1), (x2, y2) = left, right
    if x1 == x2 and (y1 + y2) % p == 0:
        return None
    if left == right:
        slope = (3 * x1 * x1 + a) * pow(2 * y1, -1, p)
    else:
        slope = (y2 - y1) * pow(x2 - x1, -1, p)
    x = (slope * slope - x1 - x2) % p
    return x, (slope * (x1 - x) - y1) % p


def multiply(factor, point, p, a):
    total = None
    while factor:
        if factor & 1:
            total = add(total, point, p, a)
        point = add(point, point, p, a)
        factor >>= 1
    return total


def ecdsa_is_correct(curve, data, signature):
    """Verify a signature of 40 bytes (r, then s) over the SHA-1 of the data."""
    p, a, order, *points = (int.from_bytes(curve[at:at + NUMBER_SIZE])
                            for at in range(0, CURVE_SIZE, NUMBER_SIZE))
    base, public = tuple(points[:2]), tuple(points[2:])
    r, s = int.from_bytes(signature[:20]), int.from_bytes(signature[20:])
    if not (0 < r < order and 0 < s < order):
        return False
    inverse = pow(s, -1, order)
    digest = int.from_bytes(hashlib.sha1(data).digest())
    point = add(multiply(digest * inverse % order, base, p, a),
                multiply(r * inverse % order, public, p, a), p, a)
    return point is not None and point[0] % order == r
