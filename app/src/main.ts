import { mount } from "svelte";
import "@fontsource-variable/ibm-plex-sans";
import "@fontsource-variable/jetbrains-mono";
import "@xterm/xterm/css/xterm.css";
import "./design/tokens.css";
import "./app.css";
import App from "./App.svelte";

mount(App, { target: document.getElementById("app")! });
