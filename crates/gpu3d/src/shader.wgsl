// The world as the card draws it. Places are in world units: x east, y up,
// z north. The depth is reversed: 1 at the near plane, 0 at no end.

struct View {
  axes: mat4x4f,
  // The eye, and the seconds of the smoke's clock.
  eye: vec4f,
  // Of x and of y, the near plane, and where the haze begins.
  lens: vec4f,
  // Toward the sun, and the seconds of the sea's clock.
  sun: vec4f,
  // The map's sides, whether it has a picture, and whether its rivers are laid
  // over the ground as streams.
  map: vec4f,
  // The sun's own picture of the country round the middle: its axes, across, up
  // and away from it, its middle, and how far it reaches across and in depth.
  shade: mat4x4f,
  shade_at: vec4f,
  shade_reach: vec4f,
  // The sky at its foot, and the ground's share of its light at noon.
  horizon: vec4f,
  // The sky overhead, and how dark shadows are.
  zenith: vec4f,
  // The same share for trees, water and track; for models; how much of the stars shows; and
  // how far the lamps are lit.
  lights: vec4f,
  // How much of the sun comes through the clouds, how hard it rains, and whether the world is
  // drawn plainly: 1 with grey land, 2 with a map's colours.
  weather: vec4f,
};
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var smooth_: sampler;
@group(0) @binding(2) var edged: sampler;
@group(0) @binding(3) var shades: texture_depth_2d;
@group(0) @binding(4) var shaded: sampler_comparison;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var grain: texture_2d<f32>;
@group(1) @binding(2) var wet: texture_2d<f32>;
@group(1) @binding(3) var ripple: texture_2d<f32>;
@group(1) @binding(4) var mirrored: texture_2d<f32>;

// The water's own, at noon: the sea's measured, the river's as in raster3d. So much of the
// sea's bed is seen through it, which each map has painted its own way.
const SEA = vec3f(0.02, 0.345, 0.53);
const CLEAR = 0.3;
const RIVER = vec3f(0.278, 0.373, 0.282);
// Trees are this much lighter than their pictures; by eye beside the original.
const TREE_LIGHT = 1.28;
// The paint's flags, as in lib.rs.
const BAKED = 1u;
const SIEVE = 2u;

struct Seen {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) normal: vec3f,
  @location(2) uv: vec2f,
  @location(3) @interpolate(flat) paint: u32,
  // Of a thing in a plain world: a bit that there is one, and seven for each part.
  @location(4) @interpolate(flat) tint: u32,
};

// The land, the sea and a river as the original's overviews have them, and how dark what has
// no colour there is (measured, docs/evidence/overviews-v1.md).
const PLAIN_LAND = vec3f(125.0, 126.0, 120.0) / 255.0;
const PLAIN_SEA = vec3f(119.0, 122.0, 127.0) / 255.0;
const PLAIN_RIVER = vec3f(88.0, 95.0, 88.0) / 255.0;
const PLAIN_THINGS = 0.5;

fn on_lens(p: vec3f, nearer: f32) -> vec4f {
  let q = view.axes * vec4f(p - view.eye.xyz, 0.0);
  var depth = view.lens.z;
  if (q.z > 2.0 * nearer + view.lens.z) { depth = depth * q.z / (q.z - nearer); }
  return vec4f(q.x * view.lens.x, q.y * view.lens.y, depth, q.z);
}

// A model's own place or direction, turned so that what was north goes along `way`.
fn turned(own: vec3f, way: vec2f) -> vec3f {
  return vec3f(own.x * way.y + own.z * way.x, own.y, own.z * way.y - own.x * way.x);
}

// A corner of a model on its foot.
fn stood(
  place: vec3f, normal: vec3f, uv: vec2f, paint: u32, foot: vec3f, stands: vec3f,
) -> Seen {
  var out: Seen;
  out.world = turned(place, stands.xy) + foot;
  out.clip = on_lens(out.world, 0.0);
  out.normal = turned(normal, stands.xy);
  out.uv = uv;
  let how = u32(stands.z);
  out.paint = paint | ((how & 1u) * SIEVE) << 24u;
  out.tint = how >> 1u;
  return out;
}

@vertex fn thing(
  @location(0) place: vec3f, @location(1) normal: vec3f, @location(2) uv: vec2f,
  @location(3) paint: u32, @location(4) foot: vec3f, @location(5) stands: vec3f,
) -> Seen {
  return stood(place, normal, uv, paint, foot, stands);
}

// How a part of a building is turned about its hub and has gone, with the height second.
struct Pose {
  @location(6) hub: vec3f,
  @location(7) turn: vec3f,
  @location(8) shift: vec3f,
};

fn quarter(p: vec2f, by: f32) -> vec2f {
  return vec2f(p.x * cos(by) - p.y * sin(by), p.x * sin(by) + p.y * cos(by));
}

fn spun(own: vec3f, turn: vec3f) -> vec3f {
  var p = own;
  p = vec3f(p.x, quarter(p.yz, turn.x));
  let level = quarter(p.zx, turn.y);
  p = vec3f(level.y, p.y, level.x);
  return vec3f(quarter(p.xy, turn.z), p.z);
}

@vertex fn part(
  @location(0) place: vec3f, @location(1) normal: vec3f, @location(2) uv: vec2f,
  @location(3) paint: u32, @location(4) foot: vec3f, @location(5) stands: vec3f, how: Pose,
) -> Seen {
  let own = spun(place - how.hub, how.turn) + how.hub + how.shift;
  return stood(own, spun(normal, how.turn), uv, paint, foot, stands);
}

@vertex fn part_shade(
  @location(0) place: vec3f, @location(2) uv: vec2f, @location(4) foot: vec3f,
  @location(5) stands: vec3f, how: Pose,
) -> Shade {
  let own = spun(place - how.hub, how.turn) + how.hub + how.shift;
  var out: Shade;
  out.clip = vec4f(in_the_sun(turned(own, stands.xy) + foot), 1.0);
  out.uv = uv;
  return out;
}

fn in_the_sun(p: vec3f) -> vec3f {
  let q = (view.shade * vec4f(p - view.shade_at.xyz, 0.0)).xyz;
  let to = q / view.shade_reach.xxy;
  return vec3f(to.xy, 0.5 - 0.5 * to.z);
}

struct Shade { @builtin(position) clip: vec4f, @location(0) uv: vec2f };

@vertex fn shade_of(
  @location(0) place: vec3f, @location(2) uv: vec2f, @location(4) foot: vec3f,
  @location(5) stands: vec3f,
) -> Shade {
  var out: Shade;
  out.clip = vec4f(in_the_sun(turned(place, stands.xy) + foot), 1.0);
  out.uv = uv;
  return out;
}

@fragment fn shade_cut(in: Shade) {
  if (textureSample(tex, smooth_, in.uv).a < 0.45) { discard; }
}

// How much of the sun comes to a place: 1 all of it. Off the sun's picture it
// all does, and near its edge the shadows grow faint.
fn sun_at(world: vec3f, normal: vec3f) -> f32 {
  // At night, under clouds and on a side away from the sun nobody asks.
  if (view.zenith.w * view.weather.x == 0.0 || dot(normal, view.sun.xyz) <= 0.0) { return 1.0; }
  let texel = view.shade_reach.z;
  // Away from its own face, that a face does not lie in its own shadow.
  let to = in_the_sun(world + normalize(normal) * texel * 1.5);
  let edge = max(abs(to.x), abs(to.y));
  if (edge >= 0.98) { return 1.0; }
  let uv = vec2f(to.x, -to.y) * 0.5 + 0.5;
  let near = to.z + 0.5 * texel / view.shade_reach.y;
  let step = view.shade_reach.w;
  var lit = 0.0;
  for (var x = -1; x <= 1; x++) {
    for (var y = -1; y <= 1; y++) {
      lit += textureSampleCompareLevel(shades, shaded, uv + vec2f(f32(x), f32(y)) * step, near);
    }
  }
  let light = mix(lit / 9.0, 1.0, smoothstep(0.8, 0.98, edge));
  return mix(1.0, light, view.zenith.w);
}

fn hazy(colour: vec3f, world: vec3f) -> vec3f {
  if (view.weather.z > 0.0) { return colour; }
  let far = distance(world, view.eye.xyz) - view.lens.w;
  return mix(colour, view.horizon.rgb, clamp(far / 60000.0, 0.0, 0.55));
}

// The light on the ground as raster3d has it: 1 on level ground at the
// original's noon, half of it without a direction.
fn slope(world: vec3f, normal: vec3f) -> f32 {
  let toward = max(dot(normalize(normal), view.sun.xyz), 0.0) * sun_at(world, normal) * view.weather.x;
  return (0.5 + 0.5 * toward) / (0.5 + 0.5 * view.sun.y * view.weather.x);
}

// The ground's grain, laid by the map's plane, and on a steep slope by the
// upright plane it is nearest to, where the map's would draw it out in streaks.
fn grain_at(world: vec3f, normal: vec3f, much: f32) -> vec3f {
  let to = pow(abs(normalize(normal)), vec3f(4.0));
  let share = to / (to.x + to.y + to.z);
  let p = world / 184.0;
  let x = dpdx(p);
  let y = dpdy(p);
  // Where none of it shows, or hardly any of one side, there is no look at it.
  var seen = vec3f(0.5);
  if (much > 0.0) {
    seen = textureSampleGrad(grain, smooth_, p.xz, x.xz, y.xz).rgb * share.y;
    let level = vec3f(0.5) * (share.x + share.z);
    if (share.x + share.z < 0.01) { return seen + level; }
    seen += textureSampleGrad(grain, smooth_, p.zy, x.zy, y.zy).rgb * share.x
      + textureSampleGrad(grain, smooth_, p.xy, x.xy, y.xy).rgb * share.z;
  }
  return seen;
}

// The sky's colour one way up, with the clouds there.
fn clouds_at(way: vec3f) -> vec2f { return way.xz / (max(way.y, 0.0) + 0.12) * 0.22; }
fn cloud_share(way: vec3f, cloud: vec4f) -> f32 { return cloud.a * smoothstep(0.02, 0.2, way.y) * mix(0.95, 0.7, view.weather.x); }
fn sky_at(way: vec3f, cloud: vec4f) -> vec3f {
  let blue = mix(view.horizon.rgb, view.zenith.rgb, smoothstep(0.02, 0.55, way.y));
  // Clouds have some of the sky's colour, and at night little light.
  let foot = view.horizon.rgb;
  let light = view.horizon.w;
  let own = foot / max(max(foot.r, max(foot.g, foot.b)), 0.01);
  let tone = mix(vec3f(1.0), own, 0.5 * smoothstep(0.3, 0.6, light));
  let clouds = cloud.rgb * 0.92 * tone * mix(0.36, 1.0, smoothstep(0.25, 0.7, light));
  // What the sun does not light is grey, and darker where the cloud is thick.
  let grey = mix(vec3f(0.36, 0.40, 0.40), vec3f(0.52, 0.55, 0.54), cloud.r * cloud.a) * min(light / 0.595, 1.0);
  return mix(blue, mix(grey, clouds, view.weather.x), cloud_share(way, cloud));
}

@fragment fn ground(in: Seen) -> @location(0) vec4f {
  let picture = textureSample(tex, edged, in.uv);
  let water = textureSample(wet, edged, in.world.xz / view.map.xy).rg * vec2f(1.0, 1.0 - view.map.w);
  if (view.weather.z == 1.0) {
    let land = mix(PLAIN_LAND, PLAIN_RIVER, smoothstep(0.4, 0.7, water.g));
    return vec4f(mix(land, PLAIN_SEA, smoothstep(0.3, 0.7, water.r)), 1.0);
  }
  let far = distance(in.world, view.eye.xyz);
  // Less at the feet, where a spot of it is many pixels wide.
  let near = mix(0.6, 1.6, smoothstep(50.0, 700.0, far)) * (1.0 - smoothstep(1500.0, 6000.0, far));
  let much = (1.0 - picture.a) * near * view.map.z;
  let fine = grain_at(in.world, in.normal, much) * 2.0 - 1.0;
  let painted = picture.rgb + fine * much;
  let land = (painted * 0.949 + 0.039) * slope(in.world, in.normal) * view.horizon.w;
  let depth = water.r + water.g;
  // The sea begins slowly, far out in its first cell, and its bed shows through;
  // a river, which may be a cell wide, has a firmer edge.
  let river = water.g / max(depth, 0.001);
  let cover = smoothstep(mix(0.5, 0.42, river), mix(1.0, 0.72, river), depth);
  let here = in.world.xz / 130.0;
  let x = dpdx(here);
  let y = dpdy(here);
  // Dry land asks nothing of the water.
  if (cover == 0.0) { return vec4f(hazy(land, in.world), 1.0); }
  // Two pictures of unrest that go over each other.
  let clock = view.sun.w;
  let unrest = textureSampleGrad(ripple, smooth_, here + vec2f(clock / 60.0, clock / 90.0), x, y).r
    + textureSampleGrad(ripple, smooth_, here * 1.7 - vec2f(clock / 72.0, clock / 40.0), x * 1.7, y * 1.7).r - 0.9;
  // It mirrors the sky, as the original's does at its highest detail.
  let way = normalize(in.world - view.eye.xyz);
  let up = normalize(vec3f(way.x, abs(way.y), way.z) + vec3f(unrest, 0.0, unrest) * 0.04);
  let cloud = textureSampleLevel(mirrored, smooth_, clouds_at(up), 1.0);
  let sky = sky_at(up, vec4f(cloud.rgb, cloud.a * 0.5));
  // The more so the flatter it is seen; and clouds from above too, but faintly.
  let mirrors = mix(0.6, 0.15, smoothstep(0.03, 0.9, up.y)) + 0.25 * cloud_share(up, cloud) * up.y;
  var wave = mix(mix(SEA * view.lights.x, land, CLEAR), sky, mirrors);
  wave = mix(wave, RIVER * view.lights.x, step(water.r, water.g));
  wave += unrest * 0.035 * view.lights.x * (1.0 - smoothstep(1000.0, 5000.0, far)) * step(water.g, water.r);
  let colour = mix(land, wave, cover * mix(0.96, 0.9, river));
  return vec4f(hazy(colour, in.world), 1.0);
}

fn gone(in: Seen) -> bool {
  let at = vec2u(in.clip.xy);
  return ((in.paint >> 24u) & SIEVE) != 0u && ((at.x ^ at.y) & 1u) == 1u;
}

// A cut edge, as smooth as the samples of a pixel allow.
fn cut(alpha: f32, wide: f32) -> f32 {
  return clamp((alpha - 0.45) / max(wide, 0.0001) + 0.5, 0.0, 1.0);
}

// How much of a pane there is: of one texel, for between a wall and a hole the smoothing
// makes half clear ones that are none. Farther off it looks at the sheet's second or third
// picture.
fn pane(uv: vec2f, wide: f32, smoothed: f32) -> f32 {
  if (view.lights.w == 0.0) { return 0.0; }
  // Near by it is smooth where all about it is a pane, or its wall.
  let four = textureGather(3, tex, smooth_, uv);
  if (min(min(four.x, four.y), min(four.z, four.w)) > 0.5 && wide * f32(textureDimensions(tex, 0).x) < 1.0) {
    return 1.0 - smoothed;
  }
  let level = clamp(i32(log2(max(wide * f32(textureDimensions(tex, 0).x), 1.0)) + 0.5), 0, min(2, i32(textureNumLevels(tex)) - 1));
  let side = vec2i(textureDimensions(tex, level));
  let alpha = textureLoad(tex, min(vec2i(fract(uv) * vec2f(side)), side - 1), level).a;
  return select(0.0, 1.0 - alpha, alpha > 0.5);
}

@fragment fn model(in: Seen) -> @location(0) vec4f {
  let texel_wide = max(length(dpdx(in.uv)), length(dpdy(in.uv)));
  let texel = textureSample(tex, smooth_, in.uv);
  let alpha = cut(texel.a, fwidth(texel.a));
  if (alpha < 0.1 || gone(in)) { discard; }
  if (view.weather.z > 0.0) {
    var tint = vec3f(PLAIN_THINGS);
    if ((in.tint & 1u) != 0u) {
      tint = vec3f(vec3u(in.tint >> 1u, in.tint >> 8u, in.tint >> 15u) & vec3u(127u)) / 127.0;
    }
    return vec4f(texel.rgb * unpack4x8unorm(in.paint).rgb * tint, alpha);
  }
  var light = 1.0;
  if (((in.paint >> 24u) & BAKED) == 0u) {
    let toward = max(dot(normalize(in.normal), view.sun.xyz), 0.0);
    // Under clouds what lies level keeps its light, and what stood in the sun has the sky's.
    let sky = 0.5625 + 0.4375 * max(normalize(in.normal).y, 0.0) * (1.0 - view.weather.x);
    light = min(sky + 0.5 * toward * sun_at(in.world, in.normal) * view.weather.x, 1.0);
  }
  // What is not quite whole of a texture is a window, and says how bright it is at night.
  let window = pane(in.uv, texel_wide, texel.a) * 2.2 * view.lights.w;
  let day = texel.rgb * unpack4x8unorm(in.paint).rgb * light * view.lights.y;
  let colour = mix(day, vec3f(0.93, 0.92, 0.66), clamp(window, 0.0, 1.0));
  return vec4f(hazy(colour, in.world), alpha);
}

@fragment fn tree(in: Seen) -> @location(0) vec4f {
  let texel = textureSample(tex, smooth_, in.uv);
  let alpha = cut(texel.a, fwidth(texel.a));
  if (alpha < 0.1) { discard; }
  return vec4f(hazy(min(texel.rgb * TREE_LIGHT, vec3f(1.0)) * view.lights.x, in.world), alpha);
}

// Track, from the original's sheet: gravel in its lower right quarter, and strips of
// sleepers and of rails one over the other at its upper left. Each piece begins again where
// it ends, which the card cannot do by itself on a part of a sheet.
@fragment fn track(in: Seen) -> @location(0) vec4f {
  let layer = in.paint & 3u;
  var piece = vec2f(0.5, 0.5);
  if (layer == 1u) { piece = vec2f(0.25, 0.25); }
  if (layer == 2u) { piece = vec2f(0.0, 0.25); }
  if (layer == 3u) { piece = vec2f(0.0, 0.5); }
  let dx = dpdx(in.uv) * vec2f(1.0, piece.y);
  let dy = dpdy(in.uv) * vec2f(1.0, piece.y);
  let room = clamp(0.5 * max(abs(dx.y), abs(dy.y)) + 0.001, 0.001, 0.5 * piece.y);
  let along = piece.x + clamp(fract(in.uv.y) * piece.y, room, piece.y - room);
  let texel = textureSampleGrad(tex, smooth_, vec2f(in.uv.x, along), dx, dy);
  // What is clear hides nothing.
  if (texel.a < 0.02) { discard; }
  // The original multiplies by a tint, and leaves the light out.
  if ((in.paint & 4u) != 0u) {
    let parts = vec3u(in.paint >> 3u, in.paint >> 10u, in.paint >> 17u) & vec3u(127u);
    let tint = vec3f(parts) / 127.0;
    return vec4f(hazy(texel.rgb * tint * view.lights.x, in.world), texel.a);
  }
  if (view.weather.z > 0.0) { return vec4f(texel.rgb * PLAIN_THINGS, texel.a); }
  let toward = max(dot(normalize(in.normal), view.sun.xyz), 0.0);
  let light = min(0.5625 + 0.5 * toward * sun_at(in.world, in.normal), 1.0);
  return vec4f(hazy(texel.rgb * light * view.lights.x, in.world), texel.a);
}

struct Line { @builtin(position) clip: vec4f, @location(0) colour: vec4f };

// A line on the ground may lie a little under what is drawn there.
@vertex fn line_at(@location(0) place: vec3f, @location(1) colour: vec4f) -> Line {
  var out: Line;
  out.clip = on_lens(place, 30.0);
  out.colour = colour;
  return out;
}
@fragment fn line(in: Line) -> @location(0) vec4f { return in.colour; }

struct Wave {
  @builtin(position) clip: vec4f,
  @location(0) uv: vec2f,
  // How far on it is, how much of it shows, and how much of the haze is before it.
  @location(1) state: vec3f,
};

@vertex fn wave_at(@location(0) place: vec3f, @location(1) how: vec4f) -> Wave {
  var out: Wave;
  out.clip = on_lens(place, 6.0);
  out.uv = how.xy;
  out.state = vec3f(how.zw, clamp((distance(place, view.eye.xyz) - view.lens.w) / 60000.0, 0.0, 0.55));
  return out;
}

// One of the 64 pictures of a wave, and how much a pixel moves on it.
fn wave_picture(nth: f32, uv: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
  let cell = vec2f(nth % 8.0, floor(nth / 8.0));
  return textureSampleGrad(tex, smooth_, (cell + clamp(uv, vec2f(0.02), vec2f(0.98))) / 8.0, dx, dy);
}

@fragment fn wave(in: Wave) -> @location(0) vec4f {
  let nth = fract(view.sun.w / 9.0 + in.state.x) * 64.0;
  let dx = dpdx(in.uv) / 8.0;
  let dy = dpdy(in.uv) / 8.0;
  let now = wave_picture(floor(nth), in.uv, dx, dy);
  let then = wave_picture((floor(nth) + 1.0) % 64.0, in.uv, dx, dy);
  let foam = mix(now, then, fract(nth));
  return vec4f(mix(foam.rgb * view.lights.x, view.horizon.rgb, in.state.z), foam.a * in.state.y);
}

@fragment fn stream(in: Wave) -> @location(0) vec4f {
  let nth = floor(fract(view.sun.w / 0.8) * 8.0);
  let across = (nth + clamp(in.uv.x, 0.02, 0.98)) / 8.0;
  let dx = dpdx(in.uv) * vec2f(0.125, 1.0);
  let dy = dpdy(in.uv) * vec2f(0.125, 1.0);
  let water = textureSampleGrad(tex, smooth_, vec2f(across, in.uv.y), dx, dy);
  if (view.weather.z > 0.0) {
    return vec4f(PLAIN_RIVER * (0.85 + 0.5 * water.g), min(water.a * 2.5, 1.0) * in.state.y);
  }
  return vec4f(mix(water.rgb * view.lights.x, view.horizon.rgb, in.state.z), water.a * in.state.y);
}

// Smoke, and what falls and spouts: puffs that come one after another, all made here by the
// original's own law (0x00555780, 0x00565f40). How light smoke is is by eye beside it.
const SMOKE_LIGHT = 1.35;

struct Puff {
  @builtin(position) clip: vec4f,
  @location(0) uv: vec2f,
  @location(1) colour: vec4f,
};

struct Lets {
  // Where, and how many seconds a puff is there.
  @location(0) at: vec4f,
  // How it goes, and what pulls it down; more or less of that by chance, and how far about.
  @location(1) speed: vec4f,
  @location(2) spread: vec4f,
  // How it goes at last, and from when on.
  @location(3) later: vec4f,
  // Its size at first and at last, how much of it shows, and in what part at its end it
  // fades; or -1 for one that comes, and -2 for one that comes and goes.
  @location(4) how: vec4f,
  // Its piece of the sheet, and for how many seconds a spark flashes.
  @location(5) piece: vec4f,
  // Its colours, whether it gathers its speed, and how many there are with its own share.
  @location(6) first: vec4f,
  @location(7) last: vec4f,
  // How far what lets it out has gone on, and whether it is smoke, which leans with the wind.
  @location(8) goes: vec4f,
};

fn by_chance(seed: vec4f) -> vec4f { return fract(sin(seed) * 4375.85); }

// A spark, so far into its flash: 0 to 1 while it is there.
fn spark(corner: vec2f, lets: Lets, on: f32) -> Puff {
  var out: Puff;
  out.clip = on_lens(lets.at.xyz, 8.0);
  out.clip += vec4f(corner * mix(lets.how.x, lets.how.y, on) * view.lens.xy, 0.0, 0.0);
  if (on < 0.0 || on > 1.0) { out.clip = vec4f(0.0, 0.0, -1.0, 1.0); }
  out.uv = (corner * vec2f(0.5, -0.5) + 0.5) * lets.piece.z + lets.piece.xy;
  out.colour = vec4f(mix(lets.first.rgb, lets.last.rgb, on), lets.how.z);
  return out;
}

// How far a puff is after such a share of its life, in seconds of its first speed and of its
// last one. One that gathers its speed goes by the square of it.
fn gone_by(age: f32, turns: f32, gathers: f32) -> vec2f {
  let whole = mix(age, age * age * 0.5, gathers);
  if (age <= turns) { return vec2f(whole, 0.0); }
  let a = min(age, 1.0);
  let part = mix(a - turns - (a * a - turns * turns) * 0.5,
    (a * a - turns * turns) * 0.5 - (a * a * a - turns * turns * turns) / 3.0, gathers) / (1.0 - turns);
  return vec2f(whole - part, part);
}

@vertex fn puff_at(@builtin(vertex_index) index: u32, lets: Lets) -> Puff {
  var corners = array<vec2f, 6>(
    vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
    vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
  let corner = corners[index % 6u];
  let nth = f32(index / 6u);
  let puffs = floor(lets.last.w);
  let own = fract(lets.last.w);
  let life = lets.at.w;
  let clock = view.eye.w / life + own;
  let age = fract(clock + nth / puffs);
  let round = floor(clock + nth / puffs);
  let seed = nth * 12.9898 + round * 78.233 + own * 37.7;
  let chance = by_chance(vec4f(1.0, 2.0, 3.0, 5.0) * seed);
  if (lets.piece.w > 0.0) {
    let on = (age - chance.x * max(1.0 - lets.piece.w / life, 0.0)) * life / lets.piece.w;
    return spark(corner, lets, select(on, -1.0, nth >= puffs));
  }
  let begins = (by_chance(vec4f(7.0, 11.0, 13.0, 17.0) * seed).xy - 0.5) * 2.0 * lets.spread.w;
  let speed = lets.speed.xyz + (chance.yzw - 0.5) * 2.0 * lets.spread.xyz;
  let way = gone_by(age, lets.later.w, lets.first.w) * life;
  var at = lets.at.xyz + vec3f(begins.x, 0.0, begins.y) + speed * way.x + lets.later.xyz * way.y;
  at.y -= 0.5 * lets.speed.w * age * age * life * life;
  // Smoke leans a little with the wind, the more the higher.
  let lean = vec2f(0.12, 0.05) * age * age * max(speed.y, 0.0) * life * lets.goes.z;
  at += vec3f(lean.x + lets.goes.x * age, 0.0, lean.y + lets.goes.y * age);
  let half = mix(lets.how.x, lets.how.y, age);
  // A puff has its own turn on its middle.
  let money = lets.piece.z < 0.1;
  let turn = select(chance.x * 6.283, 0.0, money);
  let spun = vec2f(
    corner.x * cos(turn) - corner.y * sin(turn), corner.x * sin(turn) + corner.y * cos(turn));
  var out: Puff;
  out.clip = on_lens(at, 0.0);
  out.clip += vec4f(spun * half * view.lens.xy, 0.0, 0.0);
  // No more than there are.
  if (nth >= puffs) { out.clip = vec4f(0.0, 0.0, -1.0, 1.0); }
  var piece = lets.piece.xy;
  if (money) {
    // Its sixty-four pictures lie eight in a row, thirty-five in a second.
    let shown = floor(fract(view.eye.w * 35.0 / 64.0 + chance.x) * 64.0);
    piece += vec2f(shown % 8.0, floor(shown / 8.0)) * lets.piece.z;
  }
  out.uv = (corner * vec2f(0.5, -0.5) + 0.5) * lets.piece.z + piece;
  var shows = clamp((1.0 - age) / max(lets.how.w, 0.01), 0.0, 1.0);
  if (lets.how.w == -1.0) { shows = age; }
  if (lets.how.w == -2.0) { shows = 1.0 - abs(2.0 * age - 1.0); }
  shows *= lets.how.z;
  // Grey smoke alone is lighter.
  let own_colour = lets.first.rgb - vec3f(min(lets.first.r, min(lets.first.g, lets.first.b)));
  let grey = 1.0 - clamp(4.0 * max(own_colour.r, max(own_colour.g, own_colour.b)) - 0.4, 0.0, 1.0);
  let light = mix(1.0, SMOKE_LIGHT, step(0.2, lets.piece.z) * grey);
  out.colour = vec4f(hazy(min(mix(lets.first.rgb, lets.last.rgb, age) * light, vec3f(1.0)) * view.lights.y, at), shows);
  return out;
}

@fragment fn puff(in: Puff) -> @location(0) vec4f {
  let texel = textureSample(tex, smooth_, in.uv);
  return vec4f(texel.rgb * in.colour.rgb, texel.a * in.colour.a);
}

// A lamp's glow, or its cone of light: a flat thing that turns to the eye. How large and
// how bright is by eye beside the original.
struct Lit {
  @builtin(position) clip: vec4f,
  // Along the cone and across it; or both ways from the glow's middle.
  @location(0) at: vec2f,
  @location(1) colour: vec3f,
  @location(2) @interpolate(flat) cone: f32,
};

@vertex fn lamp_at(
  @builtin(vertex_index) index: u32, @location(0) place: vec4f, @location(1) goes: vec4f,
  @location(2) colour: vec4f,
) -> Lit {
  var corners = array<vec2f, 6>(
    vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
    vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
  let corner = corners[index];
  var out: Lit;
  out.cone = step(0.001, goes.w);
  let away = distance(place.xyz, view.eye.xyz);
  let bright = place.w * view.lights.w;
  if (out.cone > 0.5) {
    let along = corner.y * 0.5 + 0.5;
    let side = cross(goes.xyz, place.xyz + goes.xyz * 0.5 - view.eye.xyz);
    let out_of = side / max(length(side), 0.001);
    let at = place.xyz + goes.xyz * along + out_of * corner.x * goes.w * 0.5 * max(along, 0.03);
    out.clip = on_lens(at, 3.0);
    out.at = vec2f(corner.x, along);
    out.colour = colour.rgb * bright * 0.65;
  } else {
    // Never less than a few pixels, and fainter where that is more than it is.
    let own = 4.6 * (0.5 + 0.5 * place.w);
    let least = away * 0.0045;
    let half = max(own, least);
    out.clip = on_lens(place.xyz, 8.0);
    out.clip += vec4f(corner * half * view.lens.xy, 0.0, 0.0);
    out.at = corner;
    out.colour = colour.rgb * bright * mix(1.0, own / half, 0.7);
  }
  return out;
}

@fragment fn lamp(in: Lit) -> @location(0) vec4f {
  var much = 0.0;
  if (in.cone > 0.5) {
    much = (1.0 - in.at.x * in.at.x) * pow(1.0 - in.at.y, 1.4);
  } else {
    let off = length(in.at);
    much = 1.0 - smoothstep(0.1, 0.35, off) + 0.45 * pow(max(1.0 - off, 0.0), 2.0);
  }
  return vec4f(in.colour * much, 1.0);
}

// Rain: streaks in a box about the eye, which stand in the world while it goes through them.
const RAIN_BOX = vec3f(1200.0, 900.0, 1200.0);
const RAIN_LONG = 22.0;

fn thrown(seed: u32) -> f32 {
  var h = seed * 747796405u + 2891336453u;
  h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
  return f32((h >> 22u) ^ h) / 4294967295.0;
}

struct Drop { @builtin(position) clip: vec4f, @location(0) at: vec2f, @location(1) much: f32 };

@vertex fn rain_at(
  @builtin(vertex_index) index: u32, @builtin(instance_index) nth: u32,
) -> Drop {
  // It falls over a box in a second and drifts a little: whole boxes in the clock's round.
  let falls = vec3f(0.15, -1.2, 0.05) * RAIN_BOX;
  let own = vec3f(thrown(nth * 3u), thrown(nth * 3u + 1u), thrown(nth * 3u + 2u));
  let here = fract(own + (falls * view.sun.w - view.eye.xyz) / RAIN_BOX) - 0.5;
  let head = view.eye.xyz + here * RAIN_BOX;
  let way = normalize(falls);
  let away = distance(head, view.eye.xyz);
  let side = normalize(cross(way, head - view.eye.xyz) + vec3f(0.0001, 0.0, 0.0));
  // A pixel wide at the least.
  let wide = max(0.07, away * 0.0009);
  let across = f32(index == 1u || index == 2u || index == 4u);
  let tail = f32(index >= 2u && index != 3u);
  let place = head - way * RAIN_LONG * tail + side * wide * (across * 2.0 - 1.0);
  var out: Drop;
  out.clip = on_lens(place, 0.0);
  out.at = vec2f(across, tail);
  out.much = smoothstep(8.0, 40.0, away) * (1.0 - smoothstep(250.0, 600.0, away));
  return out;
}

@fragment fn rain(in: Drop) -> @location(0) vec4f {
  let light = mix(0.35, 1.0, smoothstep(0.25, 0.55, view.horizon.w));
  return vec4f(vec3f(0.66, 0.70, 0.70) * light, in.much * 0.6);
}

// A flash of lightning: a crooked line from the clouds to the ground, before the eye.
struct Bolt { @builtin(position) clip: vec4f, @location(0) across: f32 };

@vertex fn bolt_at(@builtin(vertex_index) index: u32, @builtin(instance_index) nth: u32) -> Bolt {
  let ahead = vec3f(view.axes[0].z, view.axes[1].z, view.axes[2].z);
  let turn = atan2(ahead.x, ahead.z) + (thrown(nth) - 0.5) * 1.3;
  let away = 9000.0 + 9000.0 * thrown(nth + 7919u);
  let foot = vec3f(view.eye.x, 0.0, view.eye.z) + vec3f(sin(turn), 0.0, cos(turn)) * away;
  let step = index / 6u;
  let corner = index % 6u;
  let at = step + u32(corner == 2u || corner == 4u || corner == 5u);
  let side = f32(corner == 1u || corner == 2u || corner == 4u) * 2.0 - 1.0;
  let share = f32(at) / BOLT_STEPS;
  let off = (thrown(nth * 64u + at) - 0.5) * 0.045 + (thrown(nth * 64u + at / 5u + 32u) - 0.5) * 0.05;
  var out: Bolt;
  out.clip = on_lens(foot + vec3f(0.0, away * 0.62 * share, 0.0), 0.0);
  out.clip += vec4f(off * share + side * 0.013, 0.0, 0.0, 0.0) * away;
  out.across = side;
  return out;
}
const BOLT_STEPS = 30.0;

@fragment fn bolt(in: Bolt) -> @location(0) vec4f {
  let off = abs(in.across);
  let glow = vec3f(0.42, 0.36, 0.62) * pow(1.0 - off, 1.6);
  return vec4f(glow + vec3f(1.0) * (1.0 - smoothstep(0.12, 0.3, off)), 1.0);
}

struct Sky { @builtin(position) clip: vec4f, @location(0) at: vec2f };

@vertex fn all_over(@builtin(vertex_index) index: u32) -> Sky {
  let at = vec2f(f32(i32(index & 1u) * 4 - 1), f32(i32(index >> 1u) * 4 - 1));
  var out: Sky;
  out.clip = vec4f(at, 0.0, 1.0);
  out.at = at;
  return out;
}

// Few and small, anywhere but at the sky's foot: a place in some of the squares of a grid
// over it. Where they stand is not the original's.
fn star(way: vec3f) -> vec3f {
  // About a pixel, as large as that is here.
  let wide = max(length(fwidth(way.xz)) * 38.0, 0.02);
  if (view.lights.z == 0.0 || way.y < 0.05) { return vec3f(0.0); }
  let at = way.xz / (way.y + 0.35) * 38.0;
  let own = fract(sin(vec2f(dot(floor(at), vec2f(12.99, 78.23)), dot(floor(at), vec2f(39.35, 11.14)))) * 43758.5);
  let off = distance(fract(at), 0.2 + 0.6 * own);
  let bright = step(0.955, fract(own.x * 7.3 + own.y * 3.1)) * (0.4 + 0.6 * own.y);
  return vec3f(bright * view.lights.z * (1.0 - smoothstep(0.4 * wide, wide, off)));
}

@fragment fn sky(in: Sky) -> @location(0) vec4f {
  if (view.weather.z > 0.0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
  let ray = vec4f(in.at.x / view.lens.x, in.at.y / view.lens.y, 1.0, 0.0);
  let way = normalize((transpose(view.axes) * ray).xyz);
  let cloud = textureSampleLevel(tex, smooth_, clouds_at(way), 0.0);
  let stars = star(way) * (1.0 - cloud_share(way, cloud));
  return vec4f(sky_at(way, cloud) + stars, 1.0);
}
