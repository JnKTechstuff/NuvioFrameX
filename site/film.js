// The film's own play button, over its poster. Without this script the
// browser's controls show from the start.
const film = document.getElementById("film");
const play = document.getElementById("film-play");
film.controls = false;
play.hidden = false;
play.addEventListener("click", () => {
  film.controls = true;
  play.hidden = true;
  film.focus();
  film.play();
});
// Back to the poster once it ends.
film.addEventListener("ended", () => {
  film.load();
  film.controls = false;
  play.hidden = false;
});
