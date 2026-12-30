(() => {
const language = (navigator.language || '').startsWith('ru') ? 'ru' : 'en';
const select = lang => {
  document.documentElement.lang = lang;
  document.querySelectorAll('img[data-src-ru][data-src-en]').forEach(img => {
    const src = lang === 'en' ? img.dataset.srcEn : img.dataset.srcRu;
    if (img.getAttribute('src') !== src) img.setAttribute('src', src);
  });
  document.querySelectorAll('[data-language]').forEach(btn => btn.setAttribute('aria-pressed', String(btn.dataset.language === lang)));
};
select(language);
document.querySelectorAll('[data-language]').forEach(btn => btn.addEventListener('click', () => select(btn.dataset.language)));
const owner = location.hostname.match(/^([a-z0-9-]+)\.github\.io$/i)?.[1];
const repo = location.pathname.split('/').filter(Boolean)[0];
if (owner && repo === 'endinsy-pixel-souls') {
  const base = 'https://github.com/' + owner + '/' + repo;
  for (const [id, path] of [['release','/releases'],['source','']]) {
    const link = document.getElementById(id); link.href = base + path; link.removeAttribute('aria-disabled');
  }
}
})();