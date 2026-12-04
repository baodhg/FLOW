const CUBE_FACES = [
  [0, 3, 2, 1],
  [4, 5, 6, 7],
  [0, 1, 5, 4],
  [2, 3, 7, 6],
  [1, 2, 6, 5],
  [0, 4, 7, 3],
];

export function box([cx, cy, cz], [sx, sy, sz], { flipAll = false, flipOne = false } = {}) {
  const corners = [];
  for (const [x, y, z] of [[-1, -1, -1], [1, -1, -1], [1, 1, -1], [-1, 1, -1], [-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]]) {
    corners.push([cx + (x * sx) / 2, cy + (y * sy) / 2, cz + (z * sz) / 2]);
  }
  const positions = [];
  const uvs = [];
  CUBE_FACES.forEach((quad, face) => {
    let tris = [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]];
    if (flipAll || (flipOne && face === 0)) tris = tris.map(([a, b, c]) => [a, c, b]);
    for (const tri of tris) for (const corner of tri) {
      positions.push(corners[corner]);
      uvs.push([0.5, 0.5]);
    }
  });
  return { positions, uvs };
}

export function glb(parts) {
  const chunks = [];
  const bufferViews = [];
  const accessors = [];
  let offset = 0;
  const add = (values, type, quantised = false) => {
    const flat = values.flat();
    const bytes = Buffer.alloc(flat.length * 4);
    flat.forEach((value, i) => (quantised ? bytes.writeUInt16LE(Math.round(value * 65535), i * 2) : bytes.writeFloatLE(value, i * 4)));
    bufferViews.push({ buffer: 0, byteOffset: offset, byteLength: bytes.length });
    accessors.push({ bufferView: bufferViews.length - 1, componentType: quantised ? 5123 : 5126, count: values.length, type, ...(quantised ? { normalized: true } : {}) });
    chunks.push(bytes);
    offset += bytes.length;
    return accessors.length - 1;
  };
  const meshes = [];
  const nodes = [];
  for (const part of parts) {
    const attributes = { POSITION: add(part.positions, 'VEC3') };
    if (part.uvs) attributes.TEXCOORD_0 = add(part.uvs, 'VEC2', part.quantised);
    meshes.push({ name: part.name, primitives: [{ attributes }] });
    nodes.push({ name: part.name, mesh: meshes.length - 1, ...(part.node ?? {}) });
  }
  parts.forEach((part, i) => {
    if (!part.parent) return;
    const owner = nodes.find((node) => node.name === part.parent);
    owner.children = [...(owner.children ?? []), i];
  });
  const roots = parts.map((part, i) => (part.parent ? -1 : i)).filter((i) => i >= 0);
  const bin = Buffer.concat(chunks);
  const json = {
    asset: { version: '2.0' },
    scene: 0,
    scenes: [{ nodes: roots }],
    nodes,
    meshes,
    accessors,
    bufferViews,
    buffers: [{ byteLength: bin.length }],
  };
  const pad = (buffer, fill) => Buffer.concat([buffer, Buffer.alloc((4 - (buffer.length % 4)) % 4, fill)]);
  const jsonChunk = pad(Buffer.from(JSON.stringify(json)), 0x20);
  const binChunk = pad(bin, 0);
  const header = Buffer.alloc(12);
  header.writeUInt32LE(0x46546c67, 0);
  header.writeUInt32LE(2, 4);
  header.writeUInt32LE(12 + 8 + jsonChunk.length + 8 + binChunk.length, 8);
  const chunkHeader = (length, type) => {
    const b = Buffer.alloc(8);
    b.writeUInt32LE(length, 0);
    b.writeUInt32LE(type, 4);
    return b;
  };
  return Buffer.concat([header, chunkHeader(jsonChunk.length, 0x4e4f534a), jsonChunk, chunkHeader(binChunk.length, 0x004e4942), binChunk]);
}
