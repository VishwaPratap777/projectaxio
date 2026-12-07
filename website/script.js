(() => {
  "use strict";

  const root = document.documentElement;
  root.classList.add("js");

  const header = document.querySelector("[data-header]");
  const headerLinks = [...header.querySelectorAll("a, button")];
  const themedSections = [...document.querySelectorAll("main > section[data-header-theme], footer[data-header-theme]")];
  const menu = document.querySelector(".menu-toggle");
  const nav = document.querySelector(".main-nav");
  const parallaxItems = [...document.querySelectorAll("[data-parallax]")];
  const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  if (root.classList.contains("intro-active")) playIntro();

  async function playIntro() {
    const curtain = document.querySelector(".intro-curtain");
    const events = new AbortController();
    const finish = () => {
      root.classList.remove("intro-active");
      events.abort();
    };
    const options = { signal: events.signal };
    document.addEventListener("keydown", event => {
      if (event.key === "Tab" || event.key === "Escape") finish();
    }, options);
    reduceMotion.addEventListener("change", finish, options);
    window.addEventListener("pagehide", finish, options);

    let deadline;
    try {
      const hero = document.querySelector(".hero-wallpaper");
      const assets = Promise.allSettled([
        hero.decode(),
        document.fonts.load('600 1em "Mango Grotesque"'),
        document.fonts.load('600 1em Inter')
      ]);
      const waves = curtain.querySelector(".intro-sheen").getAnimations();
      await Promise.all([
        Promise.allSettled(waves.map(wave => wave.finished)),
        Promise.race([assets, new Promise(resolve => { deadline = setTimeout(resolve, 4200); })])
      ]);
      if (!root.classList.contains("intro-active")) return;
      curtain.classList.add("is-lifting");
      await Promise.allSettled(curtain.querySelector(".intro-cloth").getAnimations().map(lift => lift.finished));
    } finally {
      clearTimeout(deadline);
      finish();
    }
  }
  const desktopViewport = window.matchMedia("(min-width: 701px)");
  const headingParallax = [...document.querySelectorAll("[data-parallax-heading]")];

  const finale = document.querySelector(".finale");
  const footerWindow = finale.querySelector(".finale-window");
  if ("IntersectionObserver" in window) {
    const footerObserver = new IntersectionObserver(([entry]) => {
      finale.classList.toggle("offscreen", !entry.isIntersecting);
    });
    footerObserver.observe(finale);
  }

  const updateHeaderTheme = () => {
    const headerBottom = header.getBoundingClientRect().bottom + 1;
    let section;
    for (const item of themedSections) {
      const bounds = item.getBoundingClientRect();
      if (bounds.top <= headerBottom && bounds.bottom > headerBottom) section = item;
    }
    const opening = section === story ? panels[0].getBoundingClientRect() : null;
    const overDark = opening && headerLinks.map(link => {
      const box = link.getBoundingClientRect();
      const x = box.left + box.width / 2;
      const y = box.top + box.height / 2;
      return y < opening.top || y > opening.bottom || x > opening.right;
    });
    header.classList.toggle("is-on-light", section?.dataset.headerTheme === "light" || (section?.id === "evidence" && (reduceMotion.matches || section.classList.contains("is-beige"))));
    headerLinks.forEach((link, index) => link.classList.toggle("over-dark-panel", Boolean(overDark?.[index])));
  };

  // Keep each original text run readable as a phrase for assistive technology.
  function splitLetters(element) {
    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
    const nodes = [];
    while (walker.nextNode()) {
      if (walker.currentNode.nodeValue.trim()) nodes.push(walker.currentNode);
    }

    const letters = [];
    for (const node of nodes) {
      const visual = document.createElement("span");
      visual.setAttribute("aria-hidden", "true");
      for (const token of node.nodeValue.split(/(\s+)/)) {
        if (!token.trim()) {
          visual.append(token);
          continue;
        }
        const word = document.createElement("span");
        word.className = "split-word";
        for (const character of token) {
          const letter = document.createElement("span");
          letter.className = "split-char";
          letter.textContent = character;
          word.append(letter);
          letters.push(letter);
        }
        visual.append(word);
      }
      const original = document.createElement("span");
      original.className = "sr-only";
      original.textContent = node.nodeValue;
      node.replaceWith(original, visual);
    }
    // Longer passages finish in a single sweep while short titles retain a visible stagger.
    const interval = Math.min(26, 620 / Math.max(1, letters.length - 1));
    letters.forEach((letter, index) => letter.style.setProperty("--delay", index * interval + "ms"));
  }

  for (const heading of document.querySelectorAll("[data-split-text]")) {
    heading.setAttribute("aria-label", heading.dataset.splitText);
    splitLetters(heading);
  }

  if ("IntersectionObserver" in window && !reduceMotion.matches) {
    const revealObserver = new IntersectionObserver((entries, observer) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          entry.target.classList.add("is-visible");
          observer.unobserve(entry.target);
        }
      }
    }, { threshold: 0.13, rootMargin: "0px 0px -36px 0px" });
    document.querySelectorAll(".reveal").forEach((item) => revealObserver.observe(item));
  } else {
    document.querySelectorAll(".reveal").forEach((item) => item.classList.add("is-visible"));
  }

  const story = document.querySelector(".story");
  const storyViewport = story.querySelector(".story-viewport");
  const storyTrack = story.querySelector(".story-track");
  const panels = [...story.querySelectorAll(".story-panel")];
  const lines = [...story.querySelectorAll(".story-line")];
  const details = panels.slice(1).map(panel => [...panel.querySelectorAll("h3, .story-copy p, .step-visual")]);
  const toolkitStage = document.querySelector(".toolkit-stage");
  const toolkit = toolkitStage.querySelector(".toolkit");
  const toolkitTitle = toolkit.querySelector("h2");
  const cards = [...toolkit.querySelectorAll(".capability-card")];
  for (const card of cards) {
    let pointerFrame = 0;
    let pointerX, pointerY;
    card.addEventListener("pointermove", event => {
      if (event.pointerType !== "mouse" || reduceMotion.matches) return;
      pointerX = event.clientX;
      pointerY = event.clientY;
      if (pointerFrame) return;
      pointerFrame = requestAnimationFrame(() => {
        pointerFrame = 0;
        const bounds = card.getBoundingClientRect();
        card.style.setProperty("--glow-x", (pointerX - bounds.left) / bounds.width * 100 + "%");
        card.style.setProperty("--glow-y", (pointerY - bounds.top) / bounds.height * 100 + "%");
      });
    }, { passive: true });
  }
  const prepared = new WeakSet();
  function prepareLetters(element) {
    if (prepared.has(element)) return;
    splitLetters(element);
    prepared.add(element);
  }
  const progressFill = story.querySelector(".story-progress i");
  const toolkitFill = toolkitStage.querySelector(".story-progress i");
  const clamp = (value, max) => Math.min(Math.max(value, 0), max);
  let timeline;

  function ease(value) {
    const t = clamp(value, 1);
    return t * t * (3 - 2 * t);
  }

  function updateToolkit(distance) {
    const { riseTravel, cardsStart, cardTravel, height, end, cover, toolkitEnd } = timeline;
    // Zero is the instant the next section naturally reaches the bottom edge.
    if (distance === timeline.lastToolkitDistance) return;
    timeline.lastToolkitDistance = distance;
    const rise = clamp(distance / riseTravel, 1);
    const zoom = ease((rise - .15) / .85);
    const remaining = 1 - zoom;
    if (timeline.lastRise !== rise) {
      timeline.lastRise = rise;
      toolkit.style.setProperty("--surface-scale", .5 + .5 * zoom);
      toolkit.style.setProperty("--surface-opacity", ease(rise / .28));
      toolkit.style.setProperty("--silk-core", 45 + zoom * 60 + "%");
      toolkit.style.setProperty("--feather", remaining * 19 + "%");
      toolkit.style.setProperty("--silk-scale", 1 + remaining * .2);
      toolkit.style.setProperty("--silk-filter", zoom === 1 ? "none" : `blur(${remaining * 20}px)`);
    }
    toolkitFill.style.transform = `scaleX(${(end - cover + distance) / (end - cover + toolkitEnd)})`;

    const cardPosition = (distance - cardsStart) / cardTravel;
    const titleOpacity = ease((zoom - .28) / .65) * ease(-cardPosition / .35);
    if (distance > 0) prepareLetters(toolkitTitle);
    toolkitTitle.parentElement.style.opacity = titleOpacity;
    toolkitTitle.classList.toggle("in-focus", titleOpacity > .01);
    cards.forEach((card, index) => {
      // Slow through the reading position. Project only height and depth so type stays upright.
      const offset = Math.max(-1.2, Math.min(1.2, index + .62 - cardPosition));
      if (Math.abs(index + .62 - cardPosition) < 1.65) prepareLetters(card);
      const opacity = ease((1.19 - Math.abs(offset)) / .59) * ease(cardPosition / .28);
      if (timeline.cardOffsets[index] === offset && timeline.cardOpacities[index] === opacity) return;
      timeline.cardOffsets[index] = offset;
      timeline.cardOpacities[index] = opacity;
      const wheel = offset - .76 * Math.sin(2 * Math.PI * offset) / (2 * Math.PI);
      const angle = wheel * Math.PI / 2.4;
      const depth = Math.cos(angle) ** 2;
      const y = Math.sin(angle) * height * .54;
      card.style.transform = `translate3d(0, ${y}px, 0) scale(${.48 + .52 * depth})`;
      card.style.opacity = opacity;
      card.classList.toggle("offscreen", opacity === 0);
      card.style.zIndex = String(Math.round(depth * 100));
      card.classList.toggle("in-focus", opacity > .06);
      card.classList.toggle("is-current", Math.abs(offset) < .5);
    });
  }

  const updateStory = () => {
    if (!timeline) return;
    const { width, height, cover, opening, travel, end } = timeline;
    const rawDistance = -story.getBoundingClientRect().top;
    // The toolkit immediately follows the story, so one geometry read drives both.
    updateToolkit(clamp(rawDistance - end, timeline.toolkitEnd));
    const distance = Math.max(-height, Math.min(end, rawDistance));
    if (distance === timeline.lastStoryDistance) return;
    timeline.lastStoryDistance = distance;

    // Keep the hero underneath while the beige surface rises over 1.4 viewports.
    const edge = height * (1 - clamp((distance + height) / (height + cover), 1));
    const offset = Math.max(0, edge - Math.max(0, -distance));
    storyViewport.style.transform = `translateY(${offset}px)`;

    lines.forEach((line, index) => {
      prepareLetters(line);
      line.classList.toggle("in-focus", distance > cover + height * (.04 + index * .31));
    });

    // Ease through each panel center with continuous velocity in both directions.
    const travelProgress = clamp((distance - opening) / travel, details.length);
    const position = travelProgress - .70 * Math.sin(2 * Math.PI * travelProgress) / (2 * Math.PI);
    storyTrack.style.transform = `translate3d(${-position * width}px, 0, 0)`;
    details.forEach((blocks, index) => {
      blocks.forEach((block, order) => {
        if (distance > opening + (index - .4) * travel) prepareLetters(block);
        block.classList.toggle("in-focus", position - index > .22 + order * .12);
      });
    });
    progressFill.style.transform = "scaleX(" + clamp(distance - cover, end - cover) / (end - cover + timeline.toolkitEnd) + ")";
  };

  const measureStory = () => {
    // Panels expand naturally with text zoom. Stack them if pinning would clip the copy.
    const height = panels[0].offsetHeight;
    const width = story.clientWidth;
    const fits = height <= window.innerHeight + 1 && panels.every(panel => panel.offsetHeight <= height + 1)
      && cards.every(card => card.offsetHeight + 120 <= height);
    const horizontal = !reduceMotion.matches && fits;
    timeline = null;
    if (horizontal) {
      const cover = height * .40;
      const opening = cover + height * .84;
      const travel = Math.max(width, height * .86);
      const end = opening + details.length * travel;
      const riseTravel = height * 1.16;
      const cardsStart = riseTravel + height * .75;
      const cardTravel = height * .94;
      const toolkitEnd = cardsStart + cards.length * cardTravel;
      timeline = { width, height, cover, opening, travel, end, riseTravel, cardsStart, cardTravel, toolkitEnd, cardOffsets: [], cardOpacities: [] };
      story.style.setProperty("--story-height", height + end + "px");
      story.style.setProperty("--workflow-offset", opening + travel + "px");
      story.style.setProperty("--proof-offset", end + "px");
      toolkitStage.style.setProperty("--toolkit-height", toolkitEnd + "px");
    } else {
      storyViewport.style.removeProperty("transform");
      storyTrack.style.removeProperty("transform");
      toolkitTitle.parentElement.style.removeProperty("opacity");
      for (const card of cards) {
        for (const key of ["transform", "opacity", "z-index"]) card.style.removeProperty(key);
      }
    }
    story.classList.toggle("is-horizontal", horizontal);
    toolkitStage.classList.toggle("is-animated", horizontal);
    updateStory();
  };

  measureStory();
  const loadSilk = () => toolkit.style.setProperty("--silk", 'url("toolkit-silk.webp")');
  if ("IntersectionObserver" in window) {
    const silkObserver = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return;
      loadSilk();
      silkObserver.disconnect();
    }, { rootMargin: "200% 0px" });
    silkObserver.observe(toolkitStage);
  } else {
    loadSilk();
  }
  if ("ResizeObserver" in window) {
    const observer = new ResizeObserver(measureStory);
    [...panels, ...cards].forEach(panel => observer.observe(panel));
  }
  window.addEventListener("resize", measureStory, { passive: true });
  reduceMotion.addEventListener("change", measureStory);

  let scrollQueued = false;
  const evidenceIntro = document.querySelector(".evidence-intro");
  const evidenceWord = evidenceIntro.querySelector(".evidence-word");
  const evidenceContent = document.querySelector(".evidence-content");
  const evidenceHeading = evidenceContent.querySelector(".evidence-heading");
  const evidenceResults = evidenceContent.querySelector(".evidence-results");
  const evidenceArticles = [...evidenceResults.children];
  const evidenceLetters = Array.from(evidenceWord.textContent, character => {
    const glyph = document.createElement("span");
    glyph.textContent = character;
    return glyph;
  });
  evidenceWord.replaceChildren(...evidenceLetters);
  const stem = evidenceLetters[6]; // Zoom into the vertical stroke of the I in EVIDENCE.
  function updateEvidence() {
    if (reduceMotion.matches) return;
    const bounds = evidenceIntro.getBoundingClientRect();
    if (bounds.top > innerHeight) return;
    const contentBounds = evidenceContent.getBoundingClientRect();
    if (contentBounds.bottom < 0) return;
    const height = evidenceIntro.firstElementChild.offsetHeight;
    if (!height) return;
    const contentTop = contentBounds.top;
    const headingEntry = ease((height - contentTop) / (height * .82));
    const resultsTop = evidenceResults.getBoundingClientRect().top;
    const entries = evidenceArticles.map(article => ease((height * .94 - resultsTop - article.offsetTop) / (height * .43)));
    const x = stem.offsetLeft + stem.offsetWidth / 2;
    const y = evidenceWord.offsetHeight * .48;
    const wordWidth = evidenceWord.offsetWidth;
    evidenceHeading.style.setProperty("--heading-entry", (headingEntry - 1) * 110 + "%");
    evidenceArticles.forEach((article, index) => {
      const entry = entries[index];
      article.style.setProperty("--result-opacity", entry);
      article.style.setProperty("--result-offset", (1 - entry) * 32 + "px");
    });
    const progress = clamp(-bounds.top / height, 2.5);
    evidenceLetters.forEach((glyph, index) => {
      glyph.style.opacity = String(ease((progress * 11 - index) / .85));
    });
    const zoom = ease((progress - 1.25) / 1.15);
    evidenceWord.style.transformOrigin = x + "px " + y + "px";
    evidenceWord.style.transform = `translateX(${zoom * (wordWidth / 2 - x)}px) scale(${Math.pow(80, zoom)})`;
    evidenceIntro.parentElement.classList.toggle("is-beige", zoom > .92);
    evidenceIntro.style.setProperty("--ink-cover", ease((zoom - .8) / .2));
  }
  const updateScrollEffects = () => {
    if (!reduceMotion.matches) {
      const bounds = finale.getBoundingClientRect();
      const height = footerWindow.offsetHeight;
      const origin = clamp(height - Math.max(0, bounds.top), height);
      // While Evidence is on screen the arc must fit below the section boundary.
      const pinned = clamp(-bounds.top / Math.max(1, bounds.height - height), 1);
      const fullRadius = Math.hypot(bounds.width / 2, height);
      const radius = .72 * origin * (origin / height) + (fullRadius - .72 * height) * pinned;
      finale.style.setProperty("--footer-radius", radius + "px");
      finale.style.setProperty("--footer-origin", origin + "px");
    }
    updateEvidence();
    updateStory();
    updateHeaderTheme();

    if (!reduceMotion.matches) {
      for (const item of parallaxItems) {
        const speed = Number(item.dataset.parallax) || 0;
        const bounds = item.getBoundingClientRect();
        if (bounds.bottom < -100 || bounds.top > window.innerHeight + 100) continue;
        const offset = (bounds.top + bounds.height / 2 - window.innerHeight / 2) * speed;
        item.style.setProperty("--parallax-y", `${Math.round(offset)}px`);
      }

      if (desktopViewport.matches) {
        for (const heading of headingParallax) {
          const bounds = heading.getBoundingClientRect();
          if (bounds.bottom < -100 || bounds.top > window.innerHeight + 100) continue;
          const distance = bounds.top + bounds.height / 2 - window.innerHeight / 2;
          const offset = Math.max(-36, Math.min(36, distance * -0.035));
          heading.style.setProperty("--heading-parallax", `${Math.round(offset)}px`);
        }
      } else {
        headingParallax.forEach((heading) => heading.style.removeProperty("--heading-parallax"));
      }
    } else {
      headingParallax.forEach((heading) => heading.style.removeProperty("--heading-parallax"));
    }
    scrollQueued = false;
  };
  window.addEventListener("scroll", () => {
    if (scrollQueued) return;
    scrollQueued = true;
    window.requestAnimationFrame(updateScrollEffects);
  }, { passive: true });
  window.addEventListener("resize", updateScrollEffects, { passive: true });

  let lenis = null;
  const syncScrollEngine = () => {
    const shouldUseLenis = desktopViewport.matches && !reduceMotion.matches && typeof window.Lenis === "function";
    if (shouldUseLenis && !lenis) {
      lenis = new window.Lenis({ duration: 0.95, smoothWheel: true, wheelMultiplier: 0.65, anchors: true });
      const animate = (time) => {
        if (!lenis) return;
        lenis.raf(time);
        window.requestAnimationFrame(animate);
      };
      window.requestAnimationFrame(animate);
    } else if (!shouldUseLenis && lenis) {
      lenis.destroy();
      lenis = null;
    }
  };
  window.addEventListener("resize", syncScrollEngine, { passive: true });
  reduceMotion.addEventListener("change", () => {
    syncScrollEngine();
    updateScrollEffects();
  });
  syncScrollEngine();
  updateScrollEffects();

  if (!reduceMotion.matches && window.matchMedia("(pointer: fine)").matches) {
    const hero = document.querySelector(".hero");
    const heroScene = document.querySelector(".hero-scene");
    let targetX = 0;
    let targetY = 0;
    let currentX = 0;
    let currentY = 0;
    let pointerFrame = 0;

    const animatePointer = () => {
      currentX += (targetX - currentX) * 0.1;
      currentY += (targetY - currentY) * 0.1;
      heroScene.style.setProperty("--pointer-x", `${currentX.toFixed(2)}px`);
      heroScene.style.setProperty("--pointer-y", `${currentY.toFixed(2)}px`);

      if (Math.abs(targetX - currentX) < 0.08 && Math.abs(targetY - currentY) < 0.08) {
        currentX = targetX;
        currentY = targetY;
        heroScene.style.setProperty("--pointer-x", `${currentX.toFixed(2)}px`);
        heroScene.style.setProperty("--pointer-y", `${currentY.toFixed(2)}px`);
        pointerFrame = 0;
        return;
      }
      pointerFrame = window.requestAnimationFrame(animatePointer);
    };

    const queuePointerAnimation = () => {
      if (!pointerFrame) pointerFrame = window.requestAnimationFrame(animatePointer);
    };

    hero.addEventListener("pointermove", (event) => {
      const bounds = hero.getBoundingClientRect();
      targetX = ((event.clientX - bounds.left) / bounds.width - 0.5) * -18;
      targetY = ((event.clientY - bounds.top) / bounds.height - 0.5) * -12;
      queuePointerAnimation();
    }, { passive: true });
    hero.addEventListener("pointerleave", () => {
      targetX = 0;
      targetY = 0;
      queuePointerAnimation();
    }, { passive: true });
  }

  const setMenuOpen = (open) => {
    menu.setAttribute("aria-expanded", String(open));
    menu.setAttribute("aria-label", open ? "Close navigation" : "Open navigation");
    nav.classList.toggle("is-open", open);
  };
  menu.addEventListener("click", () => {
    setMenuOpen(menu.getAttribute("aria-expanded") !== "true");
  });
  nav.addEventListener("click", (event) => {
    if (event.target.closest("a")) setMenuOpen(false);
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") setMenuOpen(false);
  });
})();
