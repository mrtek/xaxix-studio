import React, { useState } from "react";
import { Check, Copy } from "lucide-react";
import { useI18n } from "../../i18n";

interface AssistantMarkdownProps {
  content: string;
  isStreaming?: boolean;
}

type Block =
  | { type: "code"; lang: string; code: string }
  | { type: "heading"; level: 1 | 2 | 3; text: string }
  | { type: "ul"; items: string[] }
  | { type: "ol"; items: string[] }
  | { type: "paragraph"; text: string };

function parseMarkdownBlocks(raw: string): Block[] {
  const lines = raw.replace(/\r\n/g, "\n").split("\n");
  const blocks: Block[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    // Fenced code block
    if (line.trimStart().startsWith("```")) {
      const fence = line.trimStart();
      const lang = fence.slice(3).trim().split(/\s+/)[0] || "";
      i++;
      const codeLines: string[] = [];
      while (i < lines.length && !lines[i].trimStart().startsWith("```")) {
        codeLines.push(lines[i]);
        i++;
      }
      if (i < lines.length) i++; // consume closing fence
      // Hide raw xaxix-action JSON blocks while streaming (validated buttons render separately)
      if (lang.toLowerCase() === "xaxix-action") {
        continue;
      }
      blocks.push({ type: "code", lang, code: codeLines.join("\n") });
      continue;
    }

    // Blank line
    if (line.trim() === "") {
      i++;
      continue;
    }

    // Horizontal rule
    if (/^\s*([-*_])\1{2,}\s*$/.test(line)) {
      blocks.push({ type: "paragraph", text: "___HR___" });
      i++;
      continue;
    }

    // Headings
    const hMatch = line.match(/^(#{1,3})\s+(.+)$/);
    if (hMatch) {
      const level = Math.min(3, hMatch[1].length) as 1 | 2 | 3;
      blocks.push({ type: "heading", level, text: hMatch[2].trim() });
      i++;
      continue;
    }

    // Unordered list
    if (/^\s*[-*•]\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*[-*•]\s+/.test(lines[i])) {
        items.push(lines[i].replace(/^\s*[-*•]\s+/, ""));
        i++;
      }
      blocks.push({ type: "ul", items });
      continue;
    }

    // Ordered list
    if (/^\s*\d+[.)]\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*\d+[.)]\s+/.test(lines[i])) {
        items.push(lines[i].replace(/^\s*\d+[.)]\s+/, ""));
        i++;
      }
      blocks.push({ type: "ol", items });
      continue;
    }

    // Paragraph (join contiguous non-empty non-block lines)
    const paraLines: string[] = [line];
    i++;
    while (
      i < lines.length &&
      lines[i].trim() !== "" &&
      !lines[i].trimStart().startsWith("```") &&
      !/^#{1,3}\s+/.test(lines[i]) &&
      !/^\s*[-*•]\s+/.test(lines[i]) &&
      !/^\s*\d+[.)]\s+/.test(lines[i])
    ) {
      paraLines.push(lines[i]);
      i++;
    }
    blocks.push({ type: "paragraph", text: paraLines.join("\n") });
  }

  return blocks;
}

function renderInline(text: string): React.ReactNode[] {
  // Split inline code, bold (**...**), and italic (*...*)
  const tokens = text.split(/(`[^`]+`|\*\*[^*]+\*\*|\*[^*\n]+\*)/g);
  return tokens.map((tok, idx) => {
    if (tok.startsWith("`") && tok.endsWith("`") && tok.length >= 2) {
      return (
        <code
          key={idx}
          className="px-1.5 py-0.5 mx-0.5 rounded bg-black/50 border border-brand-border/70 text-[12px] font-mono text-brand-accent"
        >
          {tok.slice(1, -1)}
        </code>
      );
    }
    if (tok.startsWith("**") && tok.endsWith("**") && tok.length >= 4) {
      return (
        <strong key={idx} className="font-semibold text-white">
          {renderInline(tok.slice(2, -2))}
        </strong>
      );
    }
    if (tok.startsWith("*") && tok.endsWith("*") && tok.length >= 2) {
      return (
        <em key={idx} className="italic text-white/90">
          {tok.slice(1, -1)}
        </em>
      );
    }
    return <React.Fragment key={idx}>{tok}</React.Fragment>;
  });
}

const CodeBlock: React.FC<{ lang: string; code: string }> = ({ lang, code }) => {
  const { t } = useI18n();
  const [copied, setCopied] = useState(false);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // ignore clipboard errors
    }
  };

  return (
    <div className="my-2.5 rounded-xl border border-brand-border bg-black/60 overflow-hidden">
      <div className="flex items-center justify-between px-3 py-1.5 bg-brand-input/70 border-b border-brand-border/60">
        <span className="text-[11px] font-mono uppercase tracking-wide text-brand-muted">
          {lang || "text"}
        </span>
        <button
          type="button"
          onClick={handleCopy}
          className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-md text-[11px] font-medium text-brand-muted hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
        >
          {copied ? (
            <>
              <Check className="w-3.5 h-3.5 text-emerald-400" />
              <span className="text-emerald-400">{t("assistant.copiedCode")}</span>
            </>
          ) : (
            <>
              <Copy className="w-3.5 h-3.5" />
              <span>{t("assistant.copyCode")}</span>
            </>
          )}
        </button>
      </div>
      <pre className="p-3 overflow-x-auto text-[12.5px] leading-relaxed font-mono text-white/90 whitespace-pre-wrap break-words">
        {code}
      </pre>
    </div>
  );
};

export const AssistantMarkdown: React.FC<AssistantMarkdownProps> = ({
  content,
  isStreaming = false,
}) => {
  const blocks = parseMarkdownBlocks(content);

  return (
    <div className="space-y-2 text-[13.5px] leading-relaxed text-white/90 break-words">
      {blocks.map((block, idx) => {
        if (block.type === "code") {
          return <CodeBlock key={idx} lang={block.lang} code={block.code} />;
        }
        if (block.type === "heading") {
          if (block.level === 1) {
            return (
              <h2 key={idx} className="text-base font-bold text-white pt-1.5">
                {renderInline(block.text)}
              </h2>
            );
          }
          if (block.level === 2) {
            return (
              <h3 key={idx} className="text-[14.5px] font-bold text-white pt-1">
                {renderInline(block.text)}
              </h3>
            );
          }
          return (
            <h4 key={idx} className="text-[13.5px] font-semibold text-brand-accent pt-0.5">
              {renderInline(block.text)}
            </h4>
          );
        }
        if (block.type === "ul") {
          return (
            <ul key={idx} className="list-disc pl-5 space-y-1">
              {block.items.map((item, ii) => (
                <li key={ii} className="pl-0.5">
                  {renderInline(item)}
                </li>
              ))}
            </ul>
          );
        }
        if (block.type === "ol") {
          return (
            <ol key={idx} className="list-decimal pl-5 space-y-1">
              {block.items.map((item, ii) => (
                <li key={ii} className="pl-0.5">
                  {renderInline(item)}
                </li>
              ))}
            </ol>
          );
        }
        if (block.text === "___HR___") {
          return <hr key={idx} className="my-2.5 border-brand-border/60" />;
        }
        return (
          <p key={idx} className="whitespace-pre-wrap">
            {renderInline(block.text)}
          </p>
        );
      })}
      {isStreaming && (
        <span className="inline-block w-2 h-4 bg-brand-accent align-middle rounded-[2px] animate-pulse ml-0.5" />
      )}
    </div>
  );
};
