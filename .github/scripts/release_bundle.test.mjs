import assert from "node:assert/strict";
import { test } from "node:test";
import { leakedPaths, minimumSystems, remapping, versionProblems } from "./release_bundle.mjs";

const folders = ["/Users/someone", "/Users/someone/FLOW"];

test("binary còn đường dẫn máy dựng thì bị nêu tên và số lần", () => {
  const files = [
    { name: "flow-desk", bytes: Buffer.from("\0\xff/Users/someone/FLOW/src/main.rs\0/Users/someone/.cargo\0", "latin1") },
    { name: "flow-local", bytes: Buffer.from("/flow/src/main.rs") },
  ];
  assert.deepEqual(leakedPaths(files, folders), ["flow-desk contains /Users/someone 2 times", "flow-desk contains /Users/someone/FLOW 1 times"]);
});

test("gói khai bản macOS thấp hơn binary cần thì không đạt", () => {
  assert.deepEqual(versionProblems("10.13", [{ name: "flow-desk", minos: ["11.0"] }]), ["the bundle declares macOS 10.13 but flow-desk needs 11.0"]);
  assert.deepEqual(versionProblems("11.0", [{ name: "flow-desk", minos: ["11.0"] }]), []);
  assert.deepEqual(versionProblems("12.0", [{ name: "flow-desk", minos: ["11.0"] }, { name: "flow-local", minos: ["12.0.1"] }]), ["the bundle declares macOS 12.0 but flow-local needs 12.0.1"]);
});

test("không đọc được phiên bản thì báo chưa kiểm được, không coi là đạt", () => {
  assert.equal(versionProblems("", [{ name: "flow-desk", minos: ["11.0"] }]).length, 1);
  assert.equal(versionProblems("11.0", [{ name: "flow-desk", minos: [] }]).length, 1);
  assert.deepEqual(minimumSystems("  cmd LC_BUILD_VERSION\n    minos 11.0\n      sdk 27.3\n"), ["11.0"]);
});

test("thư mục trong cùng được đổi tên sau cùng để không bị thư mục nhà che mất", () => {
  const { CARGO_ENCODED_RUSTFLAGS } = remapping({ root: "/Users/a/FLOW", cargo: "/Users/a/.cargo", home: "/Users/a" });
  assert.deepEqual(CARGO_ENCODED_RUSTFLAGS.split("\x1f"), ["--remap-path-prefix=/Users/a=/home", "--remap-path-prefix=/Users/a/.cargo=/cargo", "--remap-path-prefix=/Users/a/FLOW=/flow", "-Clink-arg=-Wl,-S"]);
});
