#ifndef CONTEXTA_COMPAT_ATLSTR_H_
#define CONTEXTA_COMPAT_ATLSTR_H_

// Minimal compatibility header for ATL string conversion helpers (CA2W / CW2A)
// used by flutter_secure_storage_windows when MSVC ATL headers are absent.
// Included only by CMake when the system <atlstr.h> is not available.

#include <windows.h>
#include <vector>

class CA2W {
 public:
  explicit CA2W(LPCSTR psz, UINT code_page = CP_ACP) : m_psz(nullptr) {
    if (psz == nullptr) {
      return;
    }
    const int required = MultiByteToWideChar(code_page, 0, psz, -1, nullptr, 0);
    if (required > 0) {
      buffer_.resize(static_cast<size_t>(required));
      MultiByteToWideChar(code_page, 0, psz, -1, buffer_.data(), required);
      m_psz = buffer_.data();
    } else {
      buffer_.push_back(L'\0');
      m_psz = buffer_.data();
    }
  }

  CA2W(const CA2W&) = delete;
  CA2W& operator=(const CA2W&) = delete;

  operator LPWSTR() const noexcept { return m_psz; }

  LPWSTR m_psz;

 private:
  std::vector<wchar_t> buffer_;
};

class CW2A {
 public:
  explicit CW2A(LPCWSTR psz, UINT code_page = CP_ACP) : m_psz(nullptr) {
    if (psz == nullptr) {
      return;
    }
    const int required = WideCharToMultiByte(
        code_page, 0, psz, -1, nullptr, 0, nullptr, nullptr);
    if (required > 0) {
      buffer_.resize(static_cast<size_t>(required));
      WideCharToMultiByte(
          code_page, 0, psz, -1, buffer_.data(), required, nullptr, nullptr);
      m_psz = buffer_.data();
    } else {
      buffer_.push_back('\0');
      m_psz = buffer_.data();
    }
  }

  CW2A(const CW2A&) = delete;
  CW2A& operator=(const CW2A&) = delete;

  operator LPSTR() const noexcept { return m_psz; }

  LPSTR m_psz;

 private:
  std::vector<char> buffer_;
};

#endif  // CONTEXTA_COMPAT_ATLSTR_H_
