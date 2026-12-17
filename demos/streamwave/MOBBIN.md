# Streamwave: Mobbin inspiration

Streamwave is an original streaming UI. We used Mobbin to study how several streaming products arrange a home screen, title details, search, and a saved list, then built our own layout, copy, titles, and artwork. The screens below are references for layout and interaction patterns, not sources of assets or content.

## References

### Home

- [Netflix home](https://mobbin.com/screens/651b69e1-68af-49a9-9b27-687559314100)
- [Disney+ home](https://mobbin.com/screens/8d16495f-782c-42d7-857b-9e30e46c02d5)
- [Prime Video home](https://mobbin.com/screens/94dc59ec-65ba-4a24-ac55-1c6cb2d587ef)
- [Paramount+ home](https://mobbin.com/screens/9797b74d-c382-47d0-85b9-30d0b39dc370)
- [HBO Max home](https://mobbin.com/screens/c7eb4ad2-cd9c-4940-8b7f-2a6c11135e4c)

### Title detail

- [Disney+ detail](https://mobbin.com/screens/b92524bf-9bef-4a2d-864f-2078524d3c0c)
- [HBO Max detail](https://mobbin.com/screens/b07d43a8-c9e6-4bf5-8fe2-93f62036b807)
- [Netflix detail](https://mobbin.com/screens/7e9cdc09-ae83-4f37-be26-8728bb5e599c)

### Search

- [Disney+ search](https://mobbin.com/screens/fb4224b3-22ba-4769-ae57-0a00c94aab51)
- [Paramount+ search](https://mobbin.com/screens/f93b3065-0a9b-4fd6-a338-289391d001cb)
- [HBO Max search](https://mobbin.com/screens/70a13eac-3df7-450c-8de1-ecbcee7b5703)
- [Hulu search](https://mobbin.com/screens/3032e178-f309-4344-a3f9-2c73bd9db930)

## Patterns we borrowed

**Hero with scrim and shelves.** Across the home screens, the top of the page gives one featured title a full-width backdrop with a dark gradient so text and buttons stay readable over the art. Below it, the catalog is split into labeled horizontal shelves of portrait cards. Streamwave does the same: `midnight-orbit` is the hero (`hero: true`), a scrim sits over the inline SVG backdrop, and every title carries a `shelf` field that groups rows such as trending and genre collections. The catalog only stores the shelf name; the UI groups titles into rows from it.

**Horizontal card shelves.** Streaming home screens rely on rows that scroll sideways with the next card peeking in, so a large catalog stays browsable without a long vertical page. Streamwave's shelves are horizontal scrollers of original poster art drawn in inline SVG/CSS, with a title and small metadata line under each card. Hovering or focusing a card gives a slight lift and highlight, following the browse-first feel of the reference homes without copying their card art or hover previews.

**Detail overlay with metadata and actions.** The detail screens put poster art beside a compact block of metadata (year, rating, duration, genres, description) and make the primary actions prominent, with secondary actions next to them. Streamwave opens a modal overlay from any card: poster art on one side, title, year, rating, duration, genre chips, and description on the other, with a primary Play button and a My List toggle. Close returns to the screen underneath without losing the route, query, or scroll context. We kept the overlay lightweight rather than reproducing any specific service's full-bleed detail page.

**Search rows and results grid.** The search screens we looked at keep the search field prominent, show results immediately as the query changes, and fall back to suggestions or a grid when the field is empty. Streamwave's Search screen has a single search field bound to the `search(query)` action, filters the catalog as you type, and shows matches in a compact results layout with poster, title, year, genres, and rating, plus a quick way to open detail or play. Empty queries return to a calm empty state rather than a wall of unrelated content.

**My List.** Saved-title lists in streaming apps are a simple grid or shelf of the same cards, with add/remove available from the detail view and immediate feedback when an item is saved. Streamwave adds a My List action in the detail overlay and a dedicated My List screen rendering the saved titles from state. The list is persisted through a junebug effect to the backend KV (`streamwave/my-list`), so it survives a page reload while the demo server is running. Playback state, progress, and profile name are handled the same way.

## Originality

- **Streamwave** is an original brand and visual identity, not affiliated with any streaming service.
- All **titles, descriptions, ratings, and artwork** are original mock content created for this demo. Poster and hero art is inline SVG/CSS generated in the app; there are no external image assets.
- **No Netflix, Disney+, Prime Video, Paramount+, HBO Max, or Hulu assets, logos, UI code, or content were copied.** Mobbin was used only to study common layout and interaction patterns across multiple products so the demo feels like a credible streaming app.
- Some patterns (such as a persistent sidebar or autoplay trailers) appear in individual references but were intentionally left out to keep the demo small and focused.
