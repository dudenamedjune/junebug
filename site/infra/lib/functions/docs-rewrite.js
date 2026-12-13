function handler(event) {
  const request = event.request;
  const uri = request.uri;
  const docsIndex = uri === "/docs" || uri === "/docs/";
  request.uri = docsIndex ? "/index.html" : uri;
  return request;
}
