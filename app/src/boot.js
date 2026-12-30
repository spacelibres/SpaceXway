// Browser adapter. Timing, data, sky and decoding live in Rust.
import init, { Demo, analyze } from "./observatory.js";
await init();
const now = () => Date.now() / 1000;
const demo = new Demo(now());
const original = globalThis.fetch.bind(globalThis);
let previous;
function frame(path = 'api/frame.png') {
  const type = path.endsWith('.bmp') ? 'image/bmp' : 'image/png';
  if (previous) URL.revokeObjectURL(previous);
  previous = URL.createObjectURL(new Blob([demo.picture(path,now())],{type}));
  return previous;
}
globalThis.observatory = { analyze, demo, frame };
document.addEventListener('click', event => {
  const a = event.target.closest('a');
  if (!a || !/\/api\/frame\.(png|bmp)$/.test(a.pathname)) return;
  event.preventDefault();
  window.open(frame(a.pathname),'_blank','noopener');
});
globalThis.fetch = async (input, options = {}) => {
  const url = new URL(input instanceof Request ? input.url : input, location.href);
  const base = new URL("api/", location.href);
  if (!url.href.startsWith(base.href)) return original(input, options);
  try {
    const value = demo.request(options.method || "GET", "api/" + url.href.slice(base.href.length), options.body || "", now());
    return new Response(value, {headers: {"Content-Type": "application/json"}});
  } catch (error) {
    return Response.json({error: String(error)}, {status: 400});
  }
};
const script = document.createElement("script");
script.src = document.querySelector("#stage") ? "kiosk.js" : "app.js";
document.head.append(script);
