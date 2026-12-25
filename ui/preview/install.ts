import { installFakeDesk } from "./fakeDesk";

installFakeDesk();
new EventSource("/esbuild").addEventListener("change", () => location.reload());
