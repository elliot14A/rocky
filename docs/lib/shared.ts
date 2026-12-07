import { createGetUrl } from 'fumadocs-core/source';

export const appName = 'Rocky';
export const basePath = process.env.NEXT_PUBLIC_BASE_PATH || '';
export const docsRoute = '/';
export const docsImageRoute = '/og/docs';

export const gitConfig = {
  user: 'elliot14A',
  repo: 'rocky',
  branch: 'main',
};

const getImageUrl = createGetUrl(docsImageRoute);

export function getPageImageUrl(page: { slugs: string[]; locale?: string }) {
  const segments = [...page.slugs, 'image.png'];

  return { segments, url: getImageUrl(segments, page.locale) };
}
