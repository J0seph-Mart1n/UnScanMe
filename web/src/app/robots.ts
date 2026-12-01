import type { MetadataRoute } from "next";

export default function robots(): MetadataRoute.Robots {
  return {
    rules: {
      userAgent: "*",
      allow: "/",
    },
    sitemap: "https://unscanme.vercel.app/sitemap.xml",
    host: "https://unscanme.vercel.app",
  };
}
