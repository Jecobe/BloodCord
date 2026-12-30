// Runs on Discord's page. Once you are logged in, the page signs its requests
// with your token; this hands that one value to BloodCord.
(function () {
  if (location.origin !== "https://discord.com") return;
  var sent = false;
  function take(name, value) {
    if (!sent && String(name).toLowerCase() === "authorization" && value) {
      sent = true;
      window.ipc.postMessage(String(value));
    }
  }
  var set = XMLHttpRequest.prototype.setRequestHeader;
  XMLHttpRequest.prototype.setRequestHeader = function (name, value) {
    take(name, value);
    return set.apply(this, arguments);
  };
  var fetching = window.fetch;
  window.fetch = function (input, init) {
    var headers = init && init.headers;
    if (headers) new Headers(headers).forEach(function (value, name) { take(name, value); });
    return fetching.apply(this, arguments);
  };
})();
