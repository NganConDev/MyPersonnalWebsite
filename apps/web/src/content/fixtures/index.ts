/**
 * Fictional test persona (research R9). Never real, never published: every item is
 * `fixture: true`, the loader never reads this module in production, and release images
 * replace it with a stub (apps/web/Dockerfile, CONTENT_RELEASE=1).
 */
import type { ContentSet, Item, Media, Project } from '../schema.ts';

const f = { status: 'verified', approvedOn: '2026-12-01', fixture: true } as const satisfies Item;
const checkedOn = '2026-12-01';
const site = (path: string) => ({
  url: 'https://example.com/' + path,
  label: { en: 'Sample site', vi: 'Trang mẫu' },
  verified: true,
  checkedOn,
});

const screenshot = (file: string, en: string, vi: string): Media => ({
  ...f,
  file: 'fixtures/assets/' + file,
  alt: { en, vi },
  width: 1600,
  height: 1000,
  rights: 'Generated for tests',
  kind: 'screenshot',
});

const detailed: Project[] = [
  {
    ...f,
    slug: 'sample-platform',
    featured: 1,
    title: { en: 'Sample platform', vi: 'Nền tảng mẫu' },
    summary: {
      en: 'A fictional web platform used to exercise the case-study layout end to end.',
      vi: 'Một nền tảng web hư cấu dùng để kiểm thử toàn bộ bố cục nghiên cứu điển hình.',
    },
    role: { en: 'Fictional lead engineer', vi: 'Kỹ sư chính (hư cấu)' },
    period: { start: '2025-03', end: 'present' },
    technologies: ['typescript', 'rust', 'postgresql'],
    links: [site('sample-platform')],
    caseStudy: {
      overview: { team: { en: 'Three fictional engineers', vi: 'Ba kỹ sư hư cấu' } },
      context: [
        {
          en: 'This placeholder describes a problem that never existed, so the page can be tested with realistic lengths.',
          vi: 'Đoạn giữ chỗ này mô tả một vấn đề chưa từng tồn tại, để trang được kiểm thử với độ dài thực tế.',
        },
      ],
      architecture: {
        text: [
          {
            en: 'Requests flow from the browser through a web server to an API and a database.',
            vi: 'Yêu cầu đi từ trình duyệt qua máy chủ web đến API và cơ sở dữ liệu.',
          },
        ],
        diagrams: [
          {
            ...f,
            file: 'fixtures/assets/architecture.svg',
            alt: {
              en: 'Diagram: browser to web server, web server to API, API to database.',
              vi: 'Sơ đồ: trình duyệt đến máy chủ web, máy chủ web đến API, API đến cơ sở dữ liệu.',
            },
            width: 960,
            height: 400,
            rights: 'Generated for tests',
            kind: 'diagram',
          },
        ],
      },
      challenges: [
        {
          challenge: { en: 'A sample challenge.', vi: 'Một thách thức mẫu.' },
          solution: { en: 'A sample solution.', vi: 'Một giải pháp mẫu.' },
        },
      ],
      screenshots: [
        screenshot(
          'screenshot-dashboard.png',
          'Sample dashboard with a navigation column and three panels.',
          'Bảng điều khiển mẫu với cột điều hướng và ba khung.',
        ),
      ],
      results: [
        {
          text: { en: 'A sample verified result.', vi: 'Một kết quả mẫu đã xác minh.' },
          verified: true,
          evidence: 'Fixture: no real evidence exists.',
        },
      ],
    },
  },
  {
    ...f,
    slug: 'sample-reporting-tool',
    featured: 2,
    title: { en: 'Sample reporting tool', vi: 'Công cụ báo cáo mẫu' },
    summary: {
      en: 'A fictional internal tool with a short case study.',
      vi: 'Một công cụ nội bộ hư cấu với nghiên cứu điển hình ngắn.',
    },
    role: { en: 'Fictional developer', vi: 'Lập trình viên (hư cấu)' },
    period: { start: '2024-01', end: '2025-02' },
    technologies: ['typescript', 'react'],
    links: [],
    caseStudy: {
      context: [{ en: 'Placeholder context.', vi: 'Bối cảnh giữ chỗ.' }],
      screenshots: [
        screenshot(
          'screenshot-report.png',
          'Sample report page with a chart area and two tables.',
          'Trang báo cáo mẫu với vùng biểu đồ và hai bảng.',
        ),
      ],
    },
  },
  {
    ...f,
    slug: 'sample-long-vietnamese-title',
    featured: 3,
    title: {
      en: 'Sample project with an intentionally long title to test wrapping',
      vi: 'Dự án mẫu với tiêu đề tiếng Việt cố ý kéo dài để kiểm tra việc xuống dòng trên màn hình hẹp',
    },
    summary: {
      en: 'No case study: the list links nowhere for this one.',
      vi: 'Không có nghiên cứu điển hình: mục này không có liên kết chi tiết, và câu mô tả tiếng Việt này dài hơn bản tiếng Anh.',
    },
    role: { en: 'Fictional contributor', vi: 'Người đóng góp (hư cấu)' },
    period: { start: '2023-06', end: '2023-12' },
    technologies: ['rust'],
    links: [],
  },
];

const minor: Project[] = Array.from({ length: 7 }, (_, i) => ({
  ...f,
  slug: `sample-minor-${i + 1}`,
  title: { en: `Sample minor project ${i + 1}`, vi: `Dự án phụ mẫu ${i + 1}` },
  summary: { en: 'A short fictional summary.', vi: 'Tóm tắt hư cấu ngắn.' },
  role: { en: 'Fictional developer', vi: 'Lập trình viên (hư cấu)' },
  period: { start: `20${String(15 + i).padStart(2, '0')}-0${(i % 9) + 1}` },
  technologies: [i % 2 ? 'typescript' : 'postgresql'],
  links: [],
}));

export const fixtures: ContentSet = {
  profile: {
    ...f,
    name: { en: 'Alex Example', vi: 'Alex Example' },
    nameConfirmed: true,
    role: { en: 'Fictional software engineer', vi: 'Kỹ sư phần mềm (hư cấu)' },
    positioning: {
      en: 'Sample content for development and tests. This person does not exist.',
      vi: 'Nội dung mẫu cho phát triển và kiểm thử. Người này không có thật.',
    },
    bioShort: {
      en: 'Alex Example is a fictional persona that fills every field of the portfolio.',
      vi: 'Alex Example là một nhân vật hư cấu dùng để điền mọi trường của trang hồ sơ.',
    },
    bioLong: [
      {
        en: 'This paragraph stands in for the owner’s biography. It exists only to test layout, language switching and accessibility.',
        vi: 'Đoạn này thay cho tiểu sử của chủ sở hữu. Nó chỉ dùng để kiểm thử bố cục, chuyển ngôn ngữ và khả năng tiếp cận.',
      },
      {
        en: 'A second paragraph checks spacing between paragraphs in the reading column.',
        vi: 'Đoạn thứ hai kiểm tra khoảng cách giữa các đoạn trong cột đọc.',
      },
    ],
    location: { en: 'Nowhere, Example Region', vi: 'Không nơi nào, Vùng Mẫu' },
  },
  experience: [
    {
      ...f,
      organization: { en: 'Example Corp', vi: 'Example Corp' },
      title: { en: 'Fictional senior engineer', vi: 'Kỹ sư cao cấp (hư cấu)' },
      type: 'full-time',
      period: { start: '2025-03', end: 'present' },
      location: { en: 'Example City', vi: 'Thành phố Mẫu' },
      remote: true,
      contributions: [
        { en: 'Sample contribution one.', vi: 'Đóng góp mẫu thứ nhất.' },
        { en: 'Sample contribution two.', vi: 'Đóng góp mẫu thứ hai.' },
      ],
      skills: ['typescript', 'rust', 'postgresql'],
      projects: ['sample-platform'],
    },
    {
      ...f,
      organization: { en: 'Sample Studio', vi: 'Sample Studio' },
      title: { en: 'Fictional developer', vi: 'Lập trình viên (hư cấu)' },
      type: 'contract',
      period: { start: '2023-06', end: '2025-02' },
      contributions: [{ en: 'Sample contribution.', vi: 'Đóng góp mẫu.' }],
      skills: ['typescript', 'react'],
      projects: ['sample-reporting-tool'],
    },
  ],
  education: [
    {
      ...f,
      institution: { en: 'Example University', vi: 'Đại học Mẫu' },
      qualification: { en: 'Fictional degree', vi: 'Bằng cấp hư cấu' },
      field: { en: 'Computer science', vi: 'Khoa học máy tính' },
      period: { start: '2019-09', end: '2023-06' },
    },
  ],
  skills: [
    {
      ...f,
      id: 'languages',
      area: { en: 'Languages', vi: 'Ngôn ngữ' },
      skills: [
        { id: 'typescript', name: 'TypeScript' },
        { id: 'rust', name: 'Rust' },
      ],
    },
    {
      ...f,
      id: 'platform',
      area: { en: 'Platform', vi: 'Nền tảng' },
      skills: [
        { id: 'postgresql', name: 'PostgreSQL' },
        { id: 'react', name: 'React' },
      ],
    },
  ],
  projects: [...detailed, ...minor],
  // D3 fixture: English only, so Vietnamese falls back to the labeled English file.
  resumes: [
    {
      ...f,
      locale: 'en',
      file: 'fixtures/assets/resume-en.pdf',
      updatedOn: '2026-12-01',
      filename: 'Alex-Example-Resume-en.pdf',
      metadataReviewed: true,
    },
  ],
  contact: {
    ...f,
    kind: 'email',
    address: 'alex@example.com',
    responseTime: { en: 'Fictional: usually within a week.', vi: 'Hư cấu: thường trong một tuần.' },
  },
  social: [
    {
      ...f,
      platform: 'github',
      link: { ...site('alex-example'), label: { en: 'GitHub', vi: 'GitHub' } },
    },
  ],
};
