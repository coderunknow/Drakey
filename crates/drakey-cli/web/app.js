"use strict";

(function () {
  var keys = document.getElementById("keys");
  var text = document.getElementById("text");
  var message = document.getElementById("message");
  var copy = document.getElementById("copy");
  var reset = document.getElementById("reset");
  var controls = ["method", "tone", "form"].map(function (id) {
    return document.getElementById(id);
  });
  // Each request gets a number; an answer to an older one is dropped.
  var latest = 0;

  function query() {
    return controls
      .map(function (control) {
        return encodeURIComponent(control.id) + "=" + encodeURIComponent(control.value);
      })
      .join("&");
  }

  async function type() {
    var request = ++latest;
    try {
      var response = await fetch("api/type?" + query(), {
        method: "POST",
        headers: {
          "X-Drakey-Request": "1",
          "Content-Type": "text/plain; charset=utf-8"
        },
        body: keys.value
      });
      var reply = await response.text();
      if (request !== latest) {
        return;
      }
      if (!response.ok) {
        message.textContent = "The playground refused the request (" + response.status + ").";
        return;
      }
      text.textContent = reply;
      message.textContent = "";
    } catch (error) {
      message.textContent = "The playground server did not answer.";
    }
  }

  copy.addEventListener("click", function () {
    if (!navigator.clipboard) {
      message.textContent = "This browser does not allow copying here.";
      return;
    }
    navigator.clipboard.writeText(text.textContent).then(
      function () {
        message.textContent = "Copied.";
      },
      function () {
        message.textContent = "The browser did not allow copying.";
      }
    );
  });

  keys.addEventListener("input", type);
  controls.forEach(function (control) {
    control.addEventListener("change", type);
  });
  // Reset clears the input and the rendered text instantly: the engine is
  // stateless per request, so there is nothing to reset on the server.
  reset.addEventListener("click", function () {
    latest += 1; // drop any in-flight answer
    keys.value = "";
    text.textContent = "";
    message.textContent = "";
    type();
  });
  type();
})();
