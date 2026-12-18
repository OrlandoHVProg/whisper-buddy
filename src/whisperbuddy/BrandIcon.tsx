import icon from "../../src-tauri/icons/whisperbuddy/128x128.png";

export function BrandIcon({ className, alt = "" }: { className: string; alt?: string }) {
  return <img className={className} src={icon} alt={alt} draggable={false} />;
}

export function Brand({ className = "" }: { className?: string }) {
  return <div className="brand"><BrandIcon className={`brand-icon ${className}`} /><span>Whisper<span className="brand-end">Buddy</span></span></div>;
}
