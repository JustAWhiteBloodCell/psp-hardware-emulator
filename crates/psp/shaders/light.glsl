// The light on a vertex. See docs/hardware/graphics-engine.md#light
// The keyword "precise" keeps the sequence of the calculation. Thus each GPU gives the same pixels.

const uint DIRECTIONAL = 0;
const uint SPOT = 2;
const uint DIFFUSE_AND_SPECULAR = 1;
const uint POWERED_DIFFUSE = 2;
const int ONE = 127 << 23;
const int LARGEST_NUMBER = INFINITY - 1;

struct Light {
    // A directional light has a direction with the length 1.
    vec3 position;
    uint kind;
    vec3 direction;
    float spot_limit;
    // Constant, linear and quadratic.
    vec3 attenuation;
    float spot_power;
    uint ambient;
    uint diffuse;
    uint specular;
    uint components;
};

// The structure Lighting in geometry/light.rs has the same sequence.
struct Lighting {
    Light lights[4];
    vec3 viewer;
    float power;
    uint emissive;
    uint ambient;
    uint diffuse;
    uint specular;
    // The parts of the material that use the color of the vertex.
    uint vertex_colors;
    uint ambient_light;
    uint count;
    bool is_on;
    bool has_second_color;
};

// The colors of a vertex, from 0 to 255.
struct Colors {
    ivec4 first;
    // The specular light, if the texture must not change it.
    ivec3 second;
};

// The strengths of one light at a vertex.
struct Strengths {
    float diffuse;
    float specular;
    // From the distance and from the spot.
    float distance;
    float spot;
};

float multiply_vectors(vec3 first, vec3 second) {
    precise float sum = first.x * second.x;
    sum += first.y * second.y;
    sum += first.z * second.z;
    return sum;
}

float length_of(vec3 vector) {
    precise float size = sqrt(multiply_vectors(vector, vector));
    return size;
}

// Gives the length 1. A vector with the length 0 does not change.
vec3 to_direction(vec3 vector) {
    precise float size = length_of(vector);
    precise vec3 direction = vector / size;
    return size == 0.0 ? vector : direction;
}

// A vector with the length 0 becomes Z.
vec3 to_direction_or_z(vec3 vector) {
    vec3 direction = to_direction(vector);
    return direction == vec3(0.0) ? vec3(0.0, 0.0, 1.0) : direction;
}

// The bits of a number are its logarithm, with a line between two powers of 2. The power has 5 bits.
float raise(float base, float power) {
    base = shorten(base);
    if (power <= 0.0) {
        return 1.0;
    }
    if (base <= 0.0) {
        return base;
    }
    // The last 8 bits of the logarithm are 0.
    int logarithm = (floatBitsToInt(base) - ONE) / 256;
    int product = abs(logarithm) * int(digits_of(power) >> 11);
    // The GE drops the last 4 bits of the product. The last bit of the power is 2^-4 of its first one.
    int shift = exponent_bits(power) - 127 - 4 + 8 - 4;
    int limit = LARGEST_NUMBER >> 4;
    if (shift < 0) {
        product >>= min(-shift, 31);
    } else {
        product = product > limit >> shift ? limit : product << shift;
    }
    if (logarithm < 0) {
        return intBitsToFloat(max(ONE - product * 16, 0));
    }
    return intBitsToFloat(ONE + min(product * 16, LARGEST_NUMBER - ONE));
}

ivec4 to_channels(uint color) {
    return ivec4(color, color >> 8, color >> 16, color >> 24) & 255;
}

ivec4 multiply_colors(uint material, uint light) {
    return (2 * to_channels(material) + 1) * (2 * to_channels(light) + 1) >> 10;
}

// The strength has 8 bits after the point.
ivec4 scale_color(ivec4 color, float strength) {
    int steps = int(clamp(strength * 256.0, 0.0, 256.0));
    return (2 * color + 1) * (2 * steps + 1) >> 10;
}

// It can be more than 1. A result that is not a number becomes 0.
float distance_strength(vec3 attenuation, float size) {
    precise float square = size * size;
    precise float strength = 1.0 / multiply_vectors(attenuation, vec3(1.0, size, square));
    return strength > 0.0 ? strength : 0.0;
}

float spot_strength(Light light, vec3 direction) {
    float angle = multiply_vectors(light.direction, direction);
    return angle < light.spot_limit ? 0.0 : raise(angle, light.spot_power);
}

Strengths strengths_at(Light light, Lighting lighting, vec3 position, vec3 normal) {
    Strengths result = Strengths(0.0, 0.0, 1.0, 1.0);
    vec3 direction = light.position;
    if (light.kind != DIRECTIONAL) {
        precise vec3 to_light = light.position - position;
        direction = to_direction_or_z(to_light);
        result.distance = distance_strength(light.attenuation, length_of(to_light));
    }
    if (light.kind >= SPOT) {
        result.spot = spot_strength(light, direction);
    }
    result.diffuse = multiply_vectors(normal, direction);
    if (light.components == POWERED_DIFFUSE) {
        result.diffuse = raise(result.diffuse, lighting.power);
    }
    if (light.components == DIFFUSE_AND_SPECULAR && result.diffuse >= 0.0) {
        precise vec3 sum = direction + lighting.viewer;
        vec3 middle = to_direction_or_z(sum);
        result.specular = raise(multiply_vectors(normal, middle), lighting.power);
    }
    return result;
}

ivec4 light_part(uint material, uint light, float strength, Strengths strengths) {
    ivec4 color = scale_color(multiply_colors(material, light), strength);
    return scale_color(scale_color(color, strengths.distance), strengths.spot);
}

// The position and the normal are in world coordinates.
Colors lit_colors(Lighting lighting, uint vertex_color, vec3 position, vec3 normal) {
    uint colors = lighting.vertex_colors;
    uint ambient = (colors & 1) != 0 ? vertex_color : lighting.ambient;
    uint diffuse = (colors & 2) != 0 ? vertex_color : lighting.diffuse;
    uint specular = (colors & 4) != 0 ? vertex_color : lighting.specular;
    ivec4 sum = to_channels(lighting.emissive) + multiply_colors(ambient, lighting.ambient_light);
    ivec4 shine = ivec4(0);
    for (uint index = 0; index < lighting.count; index++) {
        Light light = lighting.lights[index];
        Strengths strengths = strengths_at(light, lighting, position, normal);
        sum += light_part(ambient, light.ambient, 1.0, strengths);
        sum += light_part(diffuse, light.diffuse, strengths.diffuse, strengths);
        shine += light_part(specular, light.specular, strengths.specular, strengths);
    }
    if (lighting.has_second_color) {
        return Colors(min(sum, 255), min(shine.rgb, 255));
    }
    return Colors(min(sum + shine, 255), ivec3(0));
}
