import {useEffect, useState} from 'react';
import {translate} from '@docusaurus/Translate';

export type PackageKey =
  | 'windows-x86_64'
  | 'windows-aarch64'
  | 'windows-x86_64-msi'
  | 'windows-aarch64-msi'
  | 'windows-x86_64-portable'
  | 'windows-aarch64-portable'
  | 'darwin-aarch64'
  | 'darwin-x86_64'
  | 'linux-x86_64'
  | 'linux-aarch64';

export type LinuxPackageKey = `linux-${'x86_64' | 'aarch64'}-${'deb' | 'rpm' | 'glibc231-deb' | 'glibc231-tar'}`;

export type LatestRelease = {
  version: string;
  date?: string;
  checksumsUrl: string;
  packages: Partial<Record<PackageKey | LinuxPackageKey, string>>;
};

export type Remote<T> = {status: 'loading'} | {status: 'failed'} | {status: 'ready'; data: T};

export const releasesUrl = 'https://github.com/jackfahdin/ZzClawTerm/releases';
export const latestReleaseUrl = `${releasesUrl}/latest`;

export const packageKeys: PackageKey[] = [
  'windows-x86_64',
  'windows-aarch64',
  'windows-x86_64-msi',
  'windows-aarch64-msi',
  'windows-x86_64-portable',
  'windows-aarch64-portable',
  'darwin-aarch64',
  'darwin-x86_64',
  'linux-x86_64',
  'linux-aarch64',
];

const latestReleaseApi = 'https://api.github.com/repos/jackfahdin/ZzClawTerm/releases/latest';

const packageFiles: Record<PackageKey | LinuxPackageKey, string> = {
  'windows-x86_64': 'windows_x64-setup.exe',
  'windows-aarch64': 'windows_arm64-setup.exe',
  'windows-x86_64-msi': 'windows_x64.msi',
  'windows-aarch64-msi': 'windows_arm64.msi',
  'windows-x86_64-portable': 'windows_x64_portable.zip',
  'windows-aarch64-portable': 'windows_arm64_portable.zip',
  'darwin-x86_64': 'macos_x64.dmg',
  'darwin-aarch64': 'macos_arm64.dmg',
  'linux-x86_64': 'linux_x64.AppImage',
  'linux-aarch64': 'linux_arm64.AppImage',
  'linux-x86_64-deb': 'linux_x64.deb',
  'linux-aarch64-deb': 'linux_arm64.deb',
  'linux-x86_64-rpm': 'linux_x64.rpm',
  'linux-aarch64-rpm': 'linux_arm64.rpm',
  'linux-x86_64-glibc231-deb': 'linux_x64_glibc231.deb',
  'linux-aarch64-glibc231-deb': 'linux_arm64_glibc231.deb',
  'linux-x86_64-glibc231-tar': 'linux_x64_glibc231.tar.gz',
  'linux-aarch64-glibc231-tar': 'linux_arm64_glibc231.tar.gz',
};

function parseRelease(document: unknown): LatestRelease {
  const {tag_name: tag, published_at: date, assets} = (document ?? {}) as Record<string, unknown>;
  if (typeof tag !== 'string' || !/^v\d+\.\d+\.\d+$/.test(tag) || !Array.isArray(assets)) {
    throw new Error('Invalid GitHub release');
  }

  const version = tag.slice(1);
  const directory = `${releasesUrl}/download/${tag}`;
  const names = new Set(assets.map((asset) => asset?.name));
  const packages: LatestRelease['packages'] = {};
  for (const [key, file] of Object.entries(packageFiles)) {
    const name = `ZzClawTerm_${version}_${file}`;
    if (names.has(name)) {
      packages[key as PackageKey | LinuxPackageKey] = `${directory}/${name}`;
    }
  }

  return {
    version,
    date: typeof date === 'string' && /^\d{4}-\d{2}-\d{2}/.test(date) ? date.slice(0, 10) : undefined,
    checksumsUrl: `${directory}/SHA256SUMS`,
    packages,
  };
}

export function useLatestRelease(): Remote<LatestRelease> {
  const [release, setRelease] = useState<Remote<LatestRelease>>({status: 'loading'});

  useEffect(() => {
    const controller = new AbortController();

    fetch(latestReleaseApi, {signal: controller.signal})
      .then((response) => {
        if (!response.ok) {
          throw new Error(`Failed to fetch latest GitHub release: ${response.status}`);
        }

        return response.json() as Promise<unknown>;
      })
      .then((document) => {
        setRelease({status: 'ready', data: parseRelease(document)});
      })
      .catch((error: unknown) => {
        if (error instanceof DOMException && error.name === 'AbortError') {
          return;
        }

        console.warn('Failed to load latest GitHub release.', error);
        setRelease({status: 'failed'});
      });

    return () => controller.abort();
  }, []);

  return release;
}

function packageFor(os: string, arch: string): PackageKey | undefined {
  const suffix = /^(arm|arm64|aarch64)$/.test(arch) ? 'aarch64'
    : /^(x86|x86_64|x64|amd64)$/.test(arch) ? 'x86_64' : undefined;
  if (!suffix) return;
  if (os === 'windows') return `windows-${suffix}`;
  if (os === 'macos') return `darwin-${suffix}`;
  if (os === 'linux') return `linux-${suffix}`;
}

export function useDetectedPlatform(): PackageKey | undefined {
  const [platformKey, setPlatformKey] = useState<PackageKey>();

  useEffect(() => {
    const hints = (navigator as Navigator & {
      userAgentData?: {
        mobile?: boolean;
        platform?: string;
        getHighEntropyValues?: (keys: string[]) => Promise<{
          architecture?: string; bitness?: string; platform?: string;
        }>;
      };
    }).userAgentData;
    const ua = navigator.userAgent.toLowerCase();
    if (hints?.mobile || /android|iphone|ipad|ipod|cros|mobile/.test(ua)) return;
    if (hints?.platform && !/^(windows|macos|linux)$/i.test(hints.platform)) return;

    // Safari reports Intel even on Apple Silicon. Avoid guessing from MacIntel or Win32.
    const fallback = () => {
      const os = ua.includes('windows nt') ? 'windows' : ua.includes('linux') ? 'linux' : '';
      const arch = ua.match(/arm64|aarch64|x86_64|amd64|x64/)?.[0];
      if (arch) setPlatformKey(packageFor(os, arch));
    };
    if (!hints?.getHighEntropyValues) {
      fallback();
      return;
    }
    hints.getHighEntropyValues(['architecture', 'bitness', 'platform'])
      .then(({architecture, bitness, platform}) => {
        if (bitness === '32') return;
        if (!architecture) {
          fallback();
          return;
        }
        const arch = architecture.toLowerCase();
        if ((arch === 'arm' || arch === 'x86') && bitness !== '64') return;
        const os = (platform || hints.platform || '').toLowerCase();
        setPlatformKey(packageFor(os, arch));
      })
      .catch(fallback);
  }, []);

  return platformKey;
}

export function getPackageLabel(key: PackageKey): string {
  switch (key) {
    case 'windows-x86_64':
      return translate({message: 'Windows x86_64'});
    case 'windows-aarch64':
      return translate({message: 'Windows ARM64'});
    case 'windows-x86_64-msi':
      return translate({message: 'Windows x86_64 MSI'});
    case 'windows-aarch64-msi':
      return translate({message: 'Windows ARM64 MSI'});
    case 'windows-x86_64-portable':
      return translate({message: 'Windows x86_64 便携版'});
    case 'windows-aarch64-portable':
      return translate({message: 'Windows ARM64 便携版'});
    case 'linux-x86_64':
      return translate({message: 'Linux x86_64'});
    case 'linux-aarch64':
      return translate({message: 'Linux ARM64'});
    case 'darwin-x86_64':
      return translate({message: 'macOS Intel'});
    case 'darwin-aarch64':
      return translate({message: 'macOS Apple Silicon'});
  }
}
