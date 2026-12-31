import React, {type ReactNode} from 'react';
import clsx from 'clsx';
import useDocusaurusContext from '@docusaurus/useDocusaurusContext';
import useBaseUrl from '@docusaurus/useBaseUrl';
import Layout from '@theme/Layout';
import Heading from '@theme/Heading';
import Link from '@docusaurus/Link';
import Translate, {translate} from '@docusaurus/Translate';

import DownloadButton from '@site/src/components/Download';

import styles from './index.module.css';

function HomepageHeader() {
  const {siteConfig, i18n} = useDocusaurusContext();
  const logoUrl = useBaseUrl('/img/zzclawterm.svg');
  const workspace = useBaseUrl(`/img/home/workspace-${i18n.currentLocale === 'en' ? 'en' : 'zh'}.webp`);

  const protocols = [
    translate({message: 'SSH'}),
    translate({message: 'Local Shell'}),
    translate({message: 'Telnet / Serial'}),
    translate({message: 'RDP / VNC'}),
    translate({message: 'SFTP'}),
    translate({message: 'Android'}),
  ];

  return (
    <header className={styles.heroBanner}>
      <div className="container">
        <div className={styles.heroInner}>
          <div className={styles.heroCopy}>
            <p className={styles.heroBrandRow}>
              <img src={logoUrl} alt="" className={styles.heroLogo} />
              <span className={styles.heroBrandName}>{siteConfig.title}</span>
            </p>

            <Heading as="h1" className={styles.heroTitle}>
              <span>
                <Translate id="home.hero.titleLead">本地终端与远程连接</Translate>
              </span>{' '}
              <span>
                <Translate id="home.hero.titleTail">共用一个工作区</Translate>
              </span>
            </Heading>
            <p className={styles.heroDescription}>
              <Translate>
                并排查看代码和运行结果，连接 SSH 主机，编辑远程文件。支持 Windows、macOS 和 Linux。
              </Translate>
            </p>

            <div className={styles.heroButtons}>
              <DownloadButton />
              <Link
                className={clsx('button button--lg', styles.secondaryButton)}
                to="/docs/getting-started/quick-start">
                <Translate>快速开始</Translate>
              </Link>
            </div>
            <ul className={styles.heroProtocols}>
              {protocols.map((protocol) => (
                <li key={protocol}>{protocol}</li>
              ))}
            </ul>
          </div>

          <a className={styles.heroPreview} href={workspace} target="_blank" rel="noopener noreferrer">
            <img
              src={workspace}
              alt={translate({message: 'ZzClawTerm 左右分屏：左侧查看示例代码，右侧查看运行结果。点击查看原图。'})}
              width={1420}
              height={864}
            />
          </a>
        </div>
      </div>
    </header>
  );
}

const capabilityIcons = {
  monitor: <path d="M3 12h4l3-7 4 14 3-7h4" />,
  desktop: (
    <>
      <rect x="3" y="4" width="18" height="12" rx="2" />
      <path d="M8 20h8M12 16v4" />
    </>
  ),
  assistant: (
    <>
      <path d="M11 4l1.9 5.1L18 11l-5.1 1.9L11 18l-1.9-5.1L4 11l5.1-1.9z" />
      <path d="M19 16v4M17 18h4" />
    </>
  ),
  command: <path d="M13 3L5 13h6l-1 8 8-10h-6z" />,
  script: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="M7 9l3 3-3 3M13 15h4" />
    </>
  ),
  translate: (
    <>
      <path d="M4 6h9M8.5 4v2M11 6c-.6 3.2-2.8 5.8-6 7.5M6.5 9.5c1 1.8 2.6 3.2 4.5 4" />
      <path d="M13 20l4-9 4 9M14.5 17h5" />
    </>
  ),
  import: (
    <>
      <path d="M12 3v11M8 10l4 4 4-4" />
      <path d="M4 16v3a1 1 0 001 1h14a1 1 0 001-1v-3" />
    </>
  ),
  plugin: (
    <>
      <rect x="4" y="4" width="6" height="6" rx="1" />
      <rect x="4" y="14" width="6" height="6" rx="1" />
      <rect x="14" y="14" width="6" height="6" rx="1" />
      <path d="M17 4v6M14 7h6" />
    </>
  ),
};

type Capability = {
  icon: keyof typeof capabilityIcons;
  title: string;
  description: string;
  to: string;
};

function CapabilityText({capability}: {capability: Capability}) {
  return (
    <>
      <span className={styles.capabilityIcon}>
        <svg viewBox="0 0 24 24" aria-hidden="true">
          {capabilityIcons[capability.icon]}
        </svg>
      </span>
      <Heading as="h3" className={styles.capabilityTitle}>
        {capability.title}
      </Heading>
      <p className={styles.capabilityDescription}>{capability.description}</p>
    </>
  );
}

function CapabilitySection() {
  const capabilities: Capability[] = [
    {
      icon: 'monitor',
      title: translate({message: '远程主机监控'}),
      description: translate({message: '在 SSH 会话旁查看资源、NVIDIA GPU、Ascend NPU、进程和容器。'}),
      to: '/docs/guide/remote-monitoring',
    },
    {
      icon: 'desktop',
      title: translate({message: '远程桌面'}),
      description: translate({message: '按主机类型选择 RDP、VNC 或 SPICE，在标签页中操作远程桌面。'}),
      to: '/docs/guide/session-types',
    },
    {
      icon: 'assistant',
      title: translate({message: 'AI 助手'}),
      description: translate({message: '从终端上下文、选中文本或文件操作发起请求，提供 Ask 和 Agent 两种模式。'}),
      to: '/docs/guide/ai-assistant',
    },
    {
      icon: 'command',
      title: translate({message: '快捷命令'}),
      description: translate({message: '把常用命令保存成可复用动作，快速发送到当前终端。'}),
      to: '/docs/guide/quick-commands',
    },
    {
      icon: 'script',
      title: translate({message: '终端自动化'}),
      description: translate({message: '用 ZzClawScript 调用连接、终端和凭据，运行交互式任务。'}),
      to: '/docs/guide/zzclawscript',
    },
    {
      icon: 'translate',
      title: translate({message: '终端内翻译'}),
      description: translate({message: '选中日志、报错或命令说明，用内置的多个翻译引擎直接翻译。'}),
      to: '/docs/guide/translation',
    },
    {
      icon: 'import',
      title: translate({message: '会话导入'}),
      description: translate({message: '从 Xshell、MobaXterm、WindTerm、SecureCRT、FinalShell 和 Termius 导入已有会话。'}),
      to: '/docs/guide/ssh-connection',
    },
    {
      icon: 'plugin',
      title: translate({message: '插件与组件'}),
      description: translate({message: '按需安装远程桌面、Android、X11 等原生组件，并支持 WASM 扩展。'}),
      to: '/plugins',
    },
  ];

  return (
    <section className={styles.section}>
      <div className="container">
        <div className={styles.sectionHeading}>
          <Heading as="h2" id="features" className={styles.sectionTitle}>
            <Translate>功能指南</Translate>
          </Heading>
          <p className={styles.sectionDescription}>
            <Translate>选择一项任务，查看操作步骤和所需组件。</Translate>
          </p>
        </div>

        <div className={styles.capabilityGrid}>
          {capabilities.map((capability) => (
            <Link key={capability.to} className={styles.capabilityCard} to={capability.to}>
              <CapabilityText capability={capability} />
            </Link>
          ))}
        </div>
      </div>
    </section>
  );
}

type FaqItem = {
  question: string;
  answer: ReactNode;
  link: {to: string; label: string};
};

function FaqSection() {
  const items: FaqItem[] = [
    {
      question: translate({message: '不同会话类型的功能有什么区别？'}),
      answer: (
        <Translate>
          要执行命令并浏览文件，选择 SSH；只需要传输文件时，可直接新建 SFTP 或 FTP 连接。图形桌面可选择 RDP、VNC 或 SPICE。
        </Translate>
      ),
      link: {to: '/docs/guide/session-types', label: translate({message: '会话类型说明'})},
    },
    {
      question: translate({message: 'RDP、VNC 这些功能需要另外安装吗？'}),
      answer: (
        <Translate>
          Windows 原生 RDP 使用系统组件。RDP Builtin、VNC 和 SPICE 可在「插件」中安装，也支持导入离线 ZIP。
        </Translate>
      ),
      link: {to: '/plugins', label: translate({message: '查看插件与组件'})},
    },
    {
      question: translate({message: '配置数据保存在哪里？'}),
      answer: (
        <Translate>普通安装默认使用用户主目录下的 .zzclawterm，Windows 便携版使用程序旁的 data 目录。更改过数据目录或使用 Linux 兼容版时，以设置中显示的路径为准。</Translate>
      ),
      link: {to: '/docs/guide/sync-and-backup', label: translate({message: '同步与备份说明'})},
    },
    {
      question: translate({message: '忘记主密码怎么办？'}),
      answer: (
        <Translate>
          目前没有内建的找回主密码流程。无法提供正确密码时，受主密码保护的敏感配置将无法按原方式继续使用，锁屏解锁、云同步和 .zz 配置导入导出也会受影响。
        </Translate>
      ),
      link: {to: '/docs/guide/security', label: translate({message: '安全说明'})},
    },
  ];

  return (
    <section className={clsx(styles.section, styles.sectionTinted)}>
      <div className="container">
        <div className={styles.sectionHeading}>
          <Heading as="h2" className={styles.sectionTitle}>
            <Translate>常见问题</Translate>
          </Heading>
        </div>

        <div className={styles.faqList}>
          {items.map((item) => (
            <details key={item.question} className={styles.faqItem}>
              <summary>{item.question}</summary>
              <p>{item.answer}</p>
              <Link className={styles.inlineLink} to={item.link.to}>
                {item.link.label}
              </Link>
            </details>
          ))}
        </div>

        <p className={styles.faqMore}>
          <Link className={styles.inlineLink} to="/docs/faq">
            <Translate>查看全部常见问题</Translate>
          </Link>
        </p>
      </div>
    </section>
  );
}

export default function Home(): React.ReactElement {
  return (
    <Layout
      title={translate({message: '首页'})}
      description={translate({message: '支持 SSH、RDP、VNC、串口、本地 shell、SFTP 和加密配置同步的原生桌面终端客户端'})}>
      <HomepageHeader />
      <main>
        <CapabilitySection />
        <FaqSection />
      </main>
    </Layout>
  );
}
