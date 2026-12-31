import React, {type ReactNode} from 'react';
import clsx from 'clsx';
import Layout from '@theme/Layout';
import Heading from '@theme/Heading';
import Link from '@docusaurus/Link';
import Translate, {translate} from '@docusaurus/Translate';
import useBaseUrl from '@docusaurus/useBaseUrl';
import useIsBrowser from '@docusaurus/useIsBrowser';

import PageHero from '@site/src/components/PageHero';
import {
  getPackageLabel,
  latestReleaseUrl,
  releasesUrl,
  useDetectedPlatform,
  useLatestRelease,
  type LatestRelease,
  type LinuxPackageKey,
  type PackageKey,
  type Remote,
} from '@site/src/components/Download/release';

import styles from './download.module.css';

type PackageRow = {
  key: PackageKey | LinuxPackageKey;
  extension: string;
  kind: string;
  arch: string;
};

type Platform = {
  name: string;
  icon: string;
  keyPrefix?: string;
  rows: PackageRow[];
  notes: ReactNode[];
};

function HeroActions({release}: {release: Remote<LatestRelease>}) {
  const platformKey = useDetectedPlatform();
  const data = release.status === 'ready' ? release.data : undefined;

  return (
    <>
      <a
        className={clsx('button button--lg', styles.downloadButton)}
        href={data?.packages[platformKey] ?? latestReleaseUrl}>
        <Translate values={{platform: getPackageLabel(platformKey)}}>{'下载 {platform}'}</Translate>
      </a>

      <p className={styles.meta}>
        {data && <strong>v{data.version}</strong>}
        {data?.date && <span>{data.date}</span>}
        {data && <Link to={data.checksumsUrl}>SHA256SUMS</Link>}
        <Link to={releasesUrl}>
          <Translate>历史版本</Translate>
        </Link>
      </p>

      {release.status === 'failed' && (
        <p className={styles.notice}>
          <Translate>暂时无法读取最新版本，本页的下载链接会打开 GitHub Releases。</Translate>
        </p>
      )}
    </>
  );
}

function PlatformCard({
  platform,
  release,
  current,
}: {
  platform: Platform;
  release: Remote<LatestRelease>;
  current: boolean;
}) {
  const packages = release.status === 'ready' ? release.data.packages : undefined;
  const rows = packages ? platform.rows.filter((row) => packages[row.key]) : platform.rows;
  const icon = useBaseUrl(platform.icon);
  if (!rows.length) return null;

  return (
    <article className={clsx(styles.card, current && styles.cardCurrent)}>
      <header className={styles.cardHead}>
        <span className={styles.osIcon}>
          <img src={icon} alt="" width={22} height={22} />
        </span>
        <Heading as="h2" className={styles.cardTitle}>
          {platform.name}
        </Heading>
        {current && (
          <span className={styles.currentBadge}>
            <Translate>当前系统</Translate>
          </span>
        )}
      </header>

      <ul className={styles.rows}>
        {rows.map((row) => (
          <li key={row.key}>
            <a className={styles.row} href={packages?.[row.key] ?? latestReleaseUrl}>
              <code className={styles.extension}>{row.extension}</code>
              <span className={styles.kind}>{row.kind}</span>
              <span className={styles.arch}>{row.arch}</span>
            </a>
          </li>
        ))}
      </ul>

      <ul className={styles.notes}>
        {platform.notes.map((note, index) => (
          <li key={index}>{note}</li>
        ))}
      </ul>

    </article>
  );
}

export default function Download(): React.ReactElement {
  const release = useLatestRelease();
  const detectedKey = useDetectedPlatform();
  // The detected platform is only known in the browser; the server render marks none.
  const platformKey = useIsBrowser() ? detectedKey : undefined;

  const installer = translate({message: '安装程序'});
  const msi = translate({message: 'MSI 安装包'});
  const portable = translate({message: '便携版'});
  const diskImage = translate({message: '磁盘映像'});
  const deb = translate({message: 'Debian 包'});
  const rpm = translate({message: 'RPM 包'});

  const platforms: Platform[] = [
    {
      name: 'Windows',
      icon: '/img/os/windows.svg',
      keyPrefix: 'windows',
      rows: [
        {key: 'windows-x86_64', extension: '.exe', kind: installer, arch: 'x64'},
        {key: 'windows-aarch64', extension: '.exe', kind: installer, arch: 'ARM64'},
        {key: 'windows-x86_64-msi', extension: '.msi', kind: msi, arch: 'x64'},
        {key: 'windows-aarch64-msi', extension: '.msi', kind: msi, arch: 'ARM64'},
        {key: 'windows-x86_64-portable', extension: '.zip', kind: portable, arch: 'x64'},
        {key: 'windows-aarch64-portable', extension: '.zip', kind: portable, arch: 'ARM64'},
      ],
      notes: [
        <Translate key="portable" values={{data: <code>data/</code>}}>
          {'Windows 10 / 11。便携版的数据保存在程序旁的 {data} 目录。'}
        </Translate>,
        <Translate key="setup">日常使用选安装程序，批量部署可选正式版 MSI。</Translate>,
      ],
    },
    {
      name: 'macOS',
      icon: '/img/os/apple.svg',
      keyPrefix: 'darwin',
      rows: [
        {key: 'darwin-aarch64', extension: '.dmg', kind: diskImage, arch: 'Apple Silicon'},
        {key: 'darwin-x86_64', extension: '.dmg', kind: diskImage, arch: 'Intel'},
      ],
      notes: [
        <Translate key="macos">macOS 12 及以上。Apple 芯片选 Apple Silicon，英特尔处理器选 Intel。</Translate>,
        <Translate key="install">打开 DMG，将 ZzClawTerm 拖入「应用程序」。无法打开时先核对来源和校验值。</Translate>,
      ],
    },
    {
      name: 'Linux',
      icon: '/img/os/linux.svg',
      keyPrefix: 'linux',
      rows: [
        {key: 'linux-x86_64', extension: '.AppImage', kind: 'AppImage', arch: 'x64'},
        {key: 'linux-aarch64', extension: '.AppImage', kind: 'AppImage', arch: 'ARM64'},
        {key: 'linux-x86_64-deb', extension: '.deb', kind: deb, arch: 'x64'},
        {key: 'linux-aarch64-deb', extension: '.deb', kind: deb, arch: 'ARM64'},
        {key: 'linux-x86_64-rpm', extension: '.rpm', kind: rpm, arch: 'x64'},
        {key: 'linux-aarch64-rpm', extension: '.rpm', kind: rpm, arch: 'ARM64'},
      ],
      notes: [
        <Translate key="requirements">需要 glibc 2.35 及以上、可用的 Vulkan 驱动，以及 X11 或 Wayland 会话。</Translate>,
        <Translate key="appimage">AppImage 无需安装，赋予执行权限后即可启动。</Translate>,
      ],
    },
    {
      name: translate({message: 'Linux 兼容版'}),
      icon: '/img/os/linux.svg',
      rows: [
        {key: 'linux-x86_64-glibc231-deb', extension: '.deb', kind: deb, arch: 'x64'},
        {key: 'linux-aarch64-glibc231-deb', extension: '.deb', kind: deb, arch: 'ARM64'},
        {key: 'linux-x86_64-glibc231-tar', extension: '.tar.gz', kind: portable, arch: 'x64'},
        {key: 'linux-aarch64-glibc231-tar', extension: '.tar.gz', kind: portable, arch: 'ARM64'},
      ],
      notes: [
        <Translate key="compat">适用于 Ubuntu 20.04 等 glibc 2.31 环境。文件名含 glibc231，配置与普通版分开。</Translate>,
        <Translate key="tar" values={{script: <code>./start-zzclawterm.sh</code>}}>
          {'解压 tar.gz 后运行 {script}。'}
        </Translate>,
      ],
    },
  ];

  return (
    <Layout
      title={translate({message: '下载'})}
      description={translate({message: '下载适用于 Windows、macOS 和 Linux 的 ZzClawTerm 安装包'})}>
      <PageHero
        title={<Translate>下载 ZzClawTerm</Translate>}
        actions={<HeroActions release={release} />}>
        <Translate>适用于 Windows、macOS 和 Linux。</Translate>
      </PageHero>

      <main className={clsx('container', styles.page)}>
        <div className={styles.grid}>
          {platforms.map((platform) => (
            <PlatformCard
              key={platform.name}
              platform={platform}
              release={release}
              current={!!platform.keyPrefix && !!platformKey?.startsWith(platform.keyPrefix)}
            />
          ))}
        </div>

        <p className={styles.footnote}>
          <Translate
            values={{
              guide: (
                <Link to="/docs/getting-started/installation">
                  <Translate>安装指南</Translate>
                </Link>
              ),
              upgrade: (
                <Link to="/docs/getting-started/upgrade">
                  <Translate>升级与恢复</Translate>
                </Link>
              ),
              plugins: (
                <Link to="/plugins">
                  <Translate>插件与组件</Translate>
                </Link>
              ),
            }}>
            {'第一次安装请看{guide}，已有配置请先阅读{upgrade}。远程桌面、投屏等功能可按需安装{plugins}。'}
          </Translate>
        </p>
      </main>
    </Layout>
  );
}
