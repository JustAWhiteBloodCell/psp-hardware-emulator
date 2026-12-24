"""The cryptography that KIRK command 1 and command 7 use. It contains no keys."""


def aes_cbc(key, data, encrypt=False):
    return bytes(len(data))


def cmac(key, data):
    return bytes(16)


def multiply(factor, point, p, a):
    return point


def ecdsa_is_correct(curve, data, signature):
    return False
