import { mount } from "svelte";
import "./styles.css";
import DeckOverlay from "./deck/DeckOverlay.svelte";

mount(DeckOverlay, { target: document.getElementById("app")! });
