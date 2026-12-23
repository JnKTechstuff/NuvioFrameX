// Copies a command to the clipboard. The button starts hidden, so without
// scripts there is only the command to select.
for (const button of document.querySelectorAll("button[data-copy]")) {
  const command = document.getElementById(button.dataset.copy);
  const label = button.textContent;
  let reset;
  button.hidden = !navigator.clipboard;
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(command.textContent);
      button.textContent = "Copied";
    } catch {
      // Refused by the browser: select it, ready to copy by hand.
      getSelection().selectAllChildren(command);
      button.textContent = "Selected";
    }
    clearTimeout(reset);
    reset = setTimeout(() => { button.textContent = label; }, 2000);
  });
}
