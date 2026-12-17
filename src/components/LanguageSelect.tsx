import { SUPPORTED_LANGUAGES, isLanguageCode, type LanguageCode } from "../i18n/languages";

export function LanguageSelect({
  id,
  value,
  label,
  onChange,
  disabled = false,
}: {
  id?: string;
  value: LanguageCode;
  label: string;
  onChange: (language: LanguageCode) => void;
  disabled?: boolean;
}) {
  return (
    <select
      id={id}
      className="input language-select"
      value={value}
      aria-label={label}
      onChange={(event) => {
        if (isLanguageCode(event.target.value)) onChange(event.target.value);
      }}
      disabled={disabled}
    >
      {SUPPORTED_LANGUAGES.map((language) => (
        <option key={language.code} value={language.code}>
          {language.label}
        </option>
      ))}
    </select>
  );
}
