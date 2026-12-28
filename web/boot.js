// Checks that the browser can draw the game and that somebody can play it before
// fetching it, and says so on the page when not, while it comes and when it stops.

export async function boot() {
  if (!hasWebGl2()) {
    notify("This browser can't run S.A.P.I.E.N.: it has no WebGL2.");
    return;
  }
  if (hasOnlyTouch()) await keyboard();
  addEventListener("error", (event) => stopped(event.error ?? event.message));
  addEventListener("unhandledrejection", (event) => stopped(event.reason));
  // Quitting the game starts it again.
  document.addEventListener("plurimus-exit", () => location.reload());
  // Comes along with the game, which would ask for it only once it runs.
  document.fonts.load("16px Unscii").catch(() => {});
  const notice = notify("The colony is being unpacked. It is about 4 MB.");
  try {
    const { default: init } = await import("./pkg/sapien.js");
    await init();
    notice.remove();
  } catch (error) {
    stopped(error);
  }
}

function hasWebGl2() {
  const probe = document.createElement("canvas").getContext("webgl2");
  probe?.getExtension("WEBGL_lose_context")?.loseContext();
  return Boolean(probe);
}

// A phone or a tablet, unless something as exact as a mouse goes with it.
function hasOnlyTouch() {
  const has = (pointer) => matchMedia(`(any-pointer: ${pointer})`).matches;
  return has("coarse") && !has("fine");
}

// Asks for a keyboard, and waits until somebody says that there is one.
async function keyboard() {
  const notice = notify(
    "S.A.P.I.E.N. is played on a keyboard, and this looks like a phone. " +
      "The colony will wait until you are at a desk.",
  );
  const button = document.createElement("button");
  button.textContent = "I have a keyboard";
  button.style.cssText =
    "display: block; margin-top: 1.5rem; padding: 0.75rem 1rem; font: inherit;";
  notice.append(button);
  await new Promise((clicked) => button.addEventListener("click", clicked));
  notice.remove();
}

function stopped(reason) {
  notify(`The game stopped: ${reason?.message ?? reason}`);
}

function notify(text) {
  const notice = document.createElement("p");
  notice.textContent = text;
  notice.style.cssText =
    "max-width: 40rem; margin: 4rem auto; padding: 0 1rem; " +
    "color: #ddd; font: 1rem/1.5 system-ui, sans-serif;";
  document.body.replaceChildren(notice);
  return notice;
}
