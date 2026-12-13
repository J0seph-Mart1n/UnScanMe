import React from "react";
import { BentoShowcase } from "../components/BentoShowcase";
import { FaqSection } from "../components/FaqSection";
import GradientASCII from "../components/GradientASCII";
import { HowItWorksSection } from "../components/HowItWorksSection";
import { ArrowDownRightIcon, SparklesIcon } from "../components/Icons";
import { InstallSection } from "../components/InstallSection";
import { Navbar } from "../components/Navbar";
import { StatementReveal } from "../components/StatementReveal";
import { TestimonialsSection } from "../components/TestimonialsSection";
import { ContainerScroll } from "../components/ui/container-scroll-animation";
import { WorkbenchDemo } from "../components/WorkbenchDemo";
import { FAQS, MARQUEE_ITEMS } from "../data/showcase-data";

export default function ShowcasePage() {
  const repeatedMarquee = [...MARQUEE_ITEMS, ...MARQUEE_ITEMS];
  const structuredData = {
    "@context": "https://schema.org",
    "@graph": [
      {
        "@type": "WebSite",
        "@id": "https://unscanme.vercel.app/#website",
        name: "UnScanMe",
        alternateName: ["UnScanMe Desktop", "UnScanMe App"],
        url: "https://unscanme.vercel.app/",
      },
      {
        "@type": "SoftwareApplication",
        name: "UnScanMe",
        applicationCategory: "ProductivityApplication",
        operatingSystem: "Windows 10, Windows 11, macOS, Linux",
        softwareVersion: "0.1.1",
        url: "https://unscanme.vercel.app/",
        isPartOf: { "@id": "https://unscanme.vercel.app/#website" },
        downloadUrl: "https://github.com/J0seph-Mart1n/ImgToPdf-Rust/releases/latest",
        screenshot: "https://unscanme.vercel.app/images/screenshot-table-editor.png",
        description:
          "Desktop workbench that turns document scans and locked PDFs into editable HTML, interactive tables, and searchable vector PDFs — 100% locally with Ollama or faster with your own Gemini, OpenAI, or Claude API keys.",
        offers: {
          "@type": "Offer",
          price: "0",
          priceCurrency: "USD",
        },
        publisher: {
          "@type": "Organization",
          name: "UnScanMe",
          url: "https://unscanme.vercel.app/",
          logo: "https://unscanme.vercel.app/icon.svg",
        },
        author: {
          "@type": "Person",
          name: "Joseph Martin",
        },
      },
      {
        "@type": "FAQPage",
        mainEntity: FAQS.map((item) => ({
          "@type": "Question",
          name: item.q,
          acceptedAnswer: {
            "@type": "Answer",
            text: item.a,
          },
        })),
      },
    ],
  };

  return (
    <div id="top" className="page-frame">
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{
          __html: JSON.stringify(structuredData).replace(/</g, "\\u003c"),
        }}
      />
      <a href="#main-content" className="skip-link">
        Skip to main content
      </a>

      <Navbar />

      <main id="main-content">
        <div className="hero-outer">
          <section className="hero-card" aria-labelledby="hero-heading">
            <div className="hero-ascii-layer" aria-hidden="true">
              <GradientASCII
                colors={["#8cb953ff", "#6ca92c", "#a8d648", "#eef8d6"]}
                shape="horizon"
                cellSize={18}
                density={0.78}
                glyphOpacity={0.42}
                gradientOpacity={0.58}
                glow={0.18}
                softness={0.62}
                speed={1}
                lightMode
                intro
                clickEffect="wave"
                mouseInteraction
              />
            </div>

            <div className="relative z-[2]">
              <ContainerScroll
                titleComponent={
                  <div className="hero-inner">
                    <div className="hero-badge">
                      <span>UnScanMe · v0.1.1</span>
                      <SparklesIcon className="hero-badge-spark" />
                    </div>

                    <h1 id="hero-heading">
                      <span className="hero-brand-line">UnScanMe</span>
                      Unscan Faster,
                      <br />
                      Edit with <span className="hero-serif-accent">Confidence</span>
                    </h1>

                    <p className="hero-lead">
                      UnScanMe is the desktop workbench that turns messy scans and locked PDFs into
                      editable HTML, interactive tables, and crisp vector PDFs — 100% locally with
                      Ollama or faster with your own API keys.
                    </p>

                    <div className="hero-cta-wrap">
                      <a href="#download" className="split-cta split-cta-dark">
                        <span className="split-cta-label">Download Free</span>
                        <span className="split-cta-icon">
                          <ArrowDownRightIcon className="icon-xs" />
                        </span>
                      </a>
                    </div>
                  </div>
                }
              >
                <WorkbenchDemo />
              </ContainerScroll>
            </div>

            <div className="marquee-band" aria-label="Core capabilities marquee">
              <div className="marquee-track">
                {repeatedMarquee.map((label, idx) => (
                  <div key={`${label}-${idx}`} className="marquee-item">
                    <span className="marquee-dot" aria-hidden="true" />
                    <span>{label}</span>
                  </div>
                ))}
              </div>
            </div>
          </section>
        </div>

        <StatementReveal />
        <BentoShowcase />
        <HowItWorksSection />
        <InstallSection />
        <FaqSection />
      </main>
    </div>
  );
}
