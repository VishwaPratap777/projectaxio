"use strict";

const storageKey = "axiom-todo-v1";
const form = document.querySelector("#todo-form");
const input = document.querySelector("#task");
const list = document.querySelector("#tasks");
const empty = document.querySelector("#empty");
const summary = document.querySelector("#summary");
const storageMessage = document.querySelector("#storage-message");
const filters = [...document.querySelectorAll("[data-filter]")];

let tasks = readTasks();
const ids = new Set(tasks.map((task) => task.id));
let nextId = 1;
let filter = "all";

function readTasks() {
  try {
    const stored = JSON.parse(localStorage.getItem(storageKey) ?? "[]");
    if (!Array.isArray(stored)) return [];
    const seen = new Set();
    return stored.filter((task) => {
      if (!task || !Number.isSafeInteger(task.id) || task.id < 1 || seen.has(task.id)
        || typeof task.title !== "string" || !task.title.trim() || task.title.length > 160
        || typeof task.done !== "boolean") return false;
      seen.add(task.id);
      return true;
    });
  } catch {
    return [];
  }
}

function saveTasks() {
  try {
    localStorage.setItem(storageKey, JSON.stringify(tasks));
    storageMessage.hidden = true;
  } catch {
    storageMessage.textContent = "Changes are available in this tab. The browser could not save them.";
    storageMessage.hidden = false;
  }
}

function render() {
  const active = tasks.filter((task) => !task.done).length;
  summary.textContent = `${active} active · ${tasks.length - active} completed`;
  const visible = tasks.filter((task) =>
    filter === "all" || task.done === (filter === "completed"));
  empty.hidden = visible.length > 0;
  empty.textContent = filter === "all" ? "No tasks yet." : `No ${filter} tasks.`;
  const rows = document.createDocumentFragment();
  for (const task of visible) rows.append(renderTask(task));
  list.replaceChildren(rows);
}

function renderTask(task) {
  const row = document.createElement("li");
  const label = document.createElement("label");
  const checkbox = document.createElement("input");
  const title = document.createElement("span");
  const remove = document.createElement("button");

  checkbox.type = "checkbox";
  checkbox.checked = task.done;
  title.textContent = task.title;
  label.append(checkbox, title);
  checkbox.addEventListener("change", () => {
    task.done = checkbox.checked;
    saveTasks();
    render();
    const current = list.querySelector(`[data-task="${task.id}"] input`);
    if (current) current.focus();
    else focusFilter();
  });

  remove.type = "button";
  remove.className = "delete";
  remove.textContent = "Delete";
  remove.setAttribute("aria-label", `Delete ${task.title}`);
  remove.addEventListener("click", () => {
    tasks = tasks.filter((item) => item.id !== task.id);
    saveTasks();
    render();
    input.focus();
  });
  row.dataset.task = task.id;
  row.append(label, remove);
  return row;
}

function focusFilter() {
  filters.find((button) => button.dataset.filter === filter)?.focus();
}

form.addEventListener("submit", (event) => {
  event.preventDefault();
  const title = input.value.trim();
  if (!title) {
    input.setCustomValidity("Enter a task.");
    input.reportValidity();
    return;
  }
  while (ids.has(nextId)) nextId++;
  ids.add(nextId);
  tasks.push({ id: nextId++, title, done: false });
  input.value = "";
  if (filter === "completed") setFilter("all");
  saveTasks();
  render();
  input.focus();
});
input.addEventListener("input", () => input.setCustomValidity(""));

function setFilter(next) {
  filter = next;
  for (const button of filters) {
    button.setAttribute("aria-pressed", String(button.dataset.filter === filter));
  }
}

for (const button of filters) {
  button.addEventListener("click", () => {
    setFilter(button.dataset.filter);
    render();
  });
}
render();
