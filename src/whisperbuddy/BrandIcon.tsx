import icon from "../../src-tauri/icons/whisperbuddy/128x128.png";

export function BrandIcon({ className, alt = "" }: { className: string; alt?: string }) {
  return <img className={className} src={icon} alt={alt} draggable={false} />;
}
