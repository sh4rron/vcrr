import type { Page } from '../views'
import { tx } from '../render'
// @ts-expect-error ported plain-JS module from vcrr/apps/launcher
import { initVcrrCommunity } from './vcrr-community.js'
import './community.css'

let mountedOnce = false

function renderCommunity(): string {
  return `<section class="page wide" id="pg-community">
    <header class="cm-head">
      <div class="seg" id="cm-tabs">
        <button type="button" data-cm-tab="chat" class="on"><span>${tx('Chat')}</span></button>
        <button type="button" data-cm-tab="threads"><span>${tx('Threads')}</span></button>
        <button type="button" data-cm-tab="mod" class="hidden" id="cm-tab-mod"><span>${tx('Mod')}</span></button>
      </div>
      <div class="cm-me" id="cm-me"></div>
    </header>
    <div class="cm-note hidden" id="cm-note"></div>

    <div class="cm-pane on" id="cm-chat">
      <aside class="cm-rooms" id="cm-rooms"></aside>
      <div class="cm-room">
        <div class="cm-room-head"><b id="cm-room-name"></b><span class="cm-topic" id="cm-topic"></span><span class="sub cm-online" id="cm-online"></span></div>
        <div class="cm-msgs" id="cm-msgs"></div>
        <div class="cm-replying hidden" id="cm-replying"><span id="cm-replying-t"></span><button class="link" id="cm-replying-x">&times;</button></div>
        <div class="cm-attach hidden" id="cm-attach"></div>
        <div class="cm-mentions hidden" id="cm-mentions" role="listbox"></div>
        <div class="cm-compose" id="cm-compose">
          <button class="cm-icon" id="cm-pic" title="Attach image">Img</button>
          <button class="cm-icon cm-gif-b" id="cm-gif-b">GIF</button>
          <button class="cm-icon" id="cm-log" title="Attach latest log">Log</button>
          <textarea class="field cm-text" id="cm-text" rows="1" maxlength="2000"></textarea>
          <button class="btn primary small" id="cm-send">Send</button>
        </div>
        <div class="cm-gifs hidden" id="cm-gifs"><input class="field" id="cm-gif-q" placeholder="Search GIFs..."><div class="cm-gif-grid" id="cm-gif-grid"></div></div>
      </div>
    </div>

    <div class="cm-pane" id="cm-threads">
      <div class="cm-bar">
        <input class="field cm-search" id="cm-q" placeholder="Search threads...">
        <select class="select" id="cm-tag"></select>
        <button class="btn primary small" id="cm-new">${tx('New thread')}</button>
      </div>
      <div id="cm-list"></div>
      <div class="hidden" id="cm-thread"></div>
      <div class="card hidden cm-form" id="cm-form">
        <input class="field" id="cm-f-title" maxlength="140" placeholder="Thread title">
        <select class="select" id="cm-f-tag"></select>
        <textarea class="field area" id="cm-f-body" rows="7" placeholder="Describe your question or showcase..."></textarea>
        <div class="cm-attach" id="cm-f-attach"></div>
        <div class="actions left"><button class="btn primary small" id="cm-f-post">${tx('Post thread')}</button><button class="btn plain small" id="cm-f-pic">Img</button><button class="btn plain small" id="cm-f-log">Log</button><button class="link" id="cm-f-cancel">${tx('Cancel')}</button></div>
      </div>
    </div>

    <div class="cm-pane" id="cm-mod"></div>
    <input type="file" id="cm-file" accept="image/png,image/jpeg,image/webp,image/gif" class="hidden">
  </section>`
}

export const communityPage: Page = {
  render: renderCommunity,
  mounted() {
    initVcrrCommunity()
  },
}
