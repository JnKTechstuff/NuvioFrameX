// Puts the contact address together in the browser: the page holds it only in
// two parts, which keeps it from bots that read pages for addresses.
for (const link of document.querySelectorAll("a[data-mail]")) {
  link.href = `mailto:${link.dataset.mail}@${link.dataset.at}`;
}
