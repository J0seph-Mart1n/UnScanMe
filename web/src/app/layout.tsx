import type { Metadata } from "next";
import "./globals.css";

const SITE_URL = "https://unscanme.vercel.app";
const SITE_TITLE = "UnScanMe — Unscan Faster, Edit with Confidence";
const SITE_DESCRIPTION =
  "Turn document photos, crooked scans, and locked PDFs into editable HTML, interactive tables, and searchable vector PDFs — 100% offline with Ollama or faster with your own Gemini, OpenAI, or Claude API keys.";

export const metadata: Metadata = {
  metadataBase: new URL(SITE_URL),
  title: {
    default: SITE_TITLE,
    template: "%s | UnScanMe",
  },
  description: SITE_DESCRIPTION,
  applicationName: "UnScanMe",
  keywords: [
    "UnScanMe",
    "PDF to editable HTML",
    "scan to PDF",
    "image to HTML",
    "vector PDF converter",
    "offline OCR desktop app",
    "Ollama vision PDF",
    "PDF table editor",
    "auto-deskew scan",
    "Gemini PDF converter",
  ],
  authors: [{ name: "UnScanMe", url: SITE_URL }],
  creator: "UnScanMe",
  alternates: {
    canonical: "https://unscanme.vercel.app/",
  },
  verification: {
    google: "AilYlORSaS2fVvu7n0zsTfGhev9M2y8Xmkf4m4C0mAs",
  },
  robots: {
    index: true,
    follow: true,
    googleBot: {
      index: true,
      follow: true,
      "max-image-preview": "large",
      "max-snippet": -1,
      "max-video-preview": -1,
    },
  },
  openGraph: {
    type: "website",
    url: "https://unscanme.vercel.app/",
    siteName: "UnScanMe",
    title: SITE_TITLE,
    description: SITE_DESCRIPTION,
    images: [
      {
        url: "/images/screenshot-table-editor.png",
        width: 1400,
        height: 920,
        alt: "UnScanMe desktop workbench converting scans and PDFs into editable tables and vector PDFs",
      },
    ],
  },
  twitter: {
    card: "summary_large_image",
    title: SITE_TITLE,
    description: SITE_DESCRIPTION,
    images: ["/images/screenshot-table-editor.png"],
  },
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
