#if defined(_WIN32) && !defined(NOMINMAX)
#define NOMINMAX
#endif

// Parse the CRT before FOX/platform headers can introduce min/max macros.
#include <cstdlib>
#include <cstdio>
#include <cstring>
#include <fx.h>
#include <fx3d.h>
#include <FXGradientBar.h>
#include <FXColorList.h>
// Keep any FOX/platform macros from leaking into the C++ bridge.
#ifdef min
#undef min
#endif
#ifdef max
#undef max
#endif
#include "foxtk.h"
#include "registry.h"
#include <type_traits>
#include <utility>
#include <new>
#ifdef _WIN32
#include <windows.h>
#else
#include <cerrno>
#include <fcntl.h>
#include <unistd.h>
#endif

// ============================================================================
// ERROR HANDLING MACROS
// ============================================================================

/// Validates that a pointer is not null, logs error and returns nullptr if null
#define VALIDATE_POINTER(ptr, name)                                            \
  if (!(ptr)) {                                                                \
    fprintf(stderr,                                                            \
            "%s: %s is null at %s:%d\n",                                       \
            __func__,                                                          \
            name,                                                              \
            __FILE__,                                                          \
            __LINE__);                                                         \
    return nullptr;                                                            \
  }

/// Validates parent pointer for widget construction
#define VALIDATE_PARENT(ptr) VALIDATE_POINTER(ptr, "parent")

/// Validates self pointer for widget methods
#define VALIDATE_SELF(ptr) VALIDATE_POINTER(ptr, "self")

namespace {

// ============================================================================
// INTERNAL STRING UTILITIES
// ============================================================================

// Returns a pointer into a single thread_local buffer that is overwritten
// on every call. Safe for the common "call, use immediately" pattern, but
// a caller holding two of these pointers at once (e.g. from two calls
// before consuming either) will find the first one's contents changed
// underneath it. Callers that need to keep a value around — including any
// FFI binding — should copy it out (e.g. to an owned std::string/CString)
// before making another call on the same thread.
inline const char*
string_result(const FXString& value)
{
  static thread_local FXString buffer;
  buffer = value;
  return buffer.text();
}

// ============================================================================
// INTERNAL WIDGET CONSTRUCTION TEMPLATES
// ============================================================================

template<typename T, typename... Args>
inline T*
make_tracked(FXObject* owner, Args&&... args)
{
  auto* object = new T(std::forward<Args>(args)...);
  if constexpr (std::is_base_of<FXObject, T>::value) {
    foxtk_registry::register_new(object, owner);
  }
  return object;
}

/// Generic widget construction helper used only inside this translation unit.
/// Returns a new widget instance or nullptr when the parent is null.
template<typename Widget, typename Parent, typename... Args>
inline Widget*
make_widget(FXObject* parent, Args&&... args)
{
  VALIDATE_PARENT(parent);
  return make_tracked<Widget>(parent, static_cast<Parent*>(parent), std::forward<Args>(args)...);
}

template<typename T, typename U>
inline T*
as_raw(U* ptr)
{
  return static_cast<T*>(ptr);
}

template<typename T, typename U>
inline const T*
as_raw(const U* ptr)
{
  return static_cast<const T*>(ptr);
}

// ============================================================================
// INTERNAL EXTENSION HELPERS (SFINAE-safe)
// ============================================================================
// Detection helpers for member functions used in wrappers. These prevent
// hard template instantiation errors when a FOX widget type only has a
// forward declaration in the headers.
template<typename, typename = void>
struct has_getText : std::false_type
{};
template<typename T>
struct has_getText<T,
                   std::void_t<decltype(std::declval<const T*>()->getText())>>
  : std::true_type
{};

template<typename, typename = void>
struct has_setText : std::false_type
{};
template<typename T>
struct has_setText<T,
                   std::void_t<decltype(std::declval<T*>()->setText(
                     std::declval<const char*>()))>> : std::true_type
{};

template<typename, typename = void>
struct has_setTextColor : std::false_type
{};
template<typename T>
struct has_setTextColor<T,
                        std::void_t<decltype(std::declval<T*>()->setTextColor(
                          std::declval<unsigned>()))>> : std::true_type
{};

template<typename, typename = void>
struct has_getFont : std::false_type
{};
template<typename T>
struct has_getFont<T, std::void_t<decltype(std::declval<T*>()->getFont())>>
  : std::true_type
{};

template<typename, typename = void>
struct has_setFont : std::false_type
{};
template<typename T>
struct has_setFont<
  T,
  std::void_t<decltype(std::declval<T*>()->setFont(std::declval<FXFont*>()))>>
  : std::true_type
{};

template<typename, typename = void>
struct has_getHelpText : std::false_type
{};
template<typename T>
struct has_getHelpText<
  T,
  std::void_t<decltype(std::declval<const T*>()->getHelpText())>>
  : std::true_type
{};

template<typename, typename = void>
struct has_getTipText : std::false_type
{};
template<typename T>
struct has_getTipText<
  T,
  std::void_t<decltype(std::declval<const T*>()->getTipText())>>
  : std::true_type
{};

template<typename, typename = void>
struct has_setHelpText : std::false_type
{};
template<typename T>
struct has_setHelpText<T,
                       std::void_t<decltype(std::declval<T*>()->setHelpText(
                         std::declval<const char*>()))>> : std::true_type
{};

template<typename, typename = void>
struct has_getValue : std::false_type
{};
template<typename T>
struct has_getValue<T,
                    std::void_t<decltype(std::declval<const T*>()->getValue())>>
  : std::true_type
{};

template<typename, typename = void>
struct has_getRange : std::false_type
{};
template<typename T>
struct has_getRange<T,
                    std::void_t<decltype(std::declval<const T*>()->getRange(
                      std::declval<FXint&>(),
                      std::declval<FXint&>()))>> : std::true_type
{};

template<typename, typename = void>
struct has_setValue : std::false_type
{};
template<typename T>
struct has_setValue<
  T,
  std::void_t<decltype(std::declval<T*>()->setValue(std::declval<int>()))>>
  : std::true_type
{};

template<typename, typename = void>
struct has_appendItem : std::false_type
{};
template<typename T>
struct has_appendItem<T,
                      std::void_t<decltype(std::declval<T*>()->appendItem(
                        std::declval<const char*>()))>> : std::true_type
{};

template<typename, typename = void>
struct has_clearItems : std::false_type
{};
template<typename T>
struct has_clearItems<T,
                      std::void_t<decltype(std::declval<T*>()->clearItems())>>
  : std::true_type
{};

template<typename, typename = void>
struct has_setCurrentItem : std::false_type
{};
template<typename T>
struct has_setCurrentItem<
  T,
  std::void_t<decltype(std::declval<T*>()->setCurrentItem(
    std::declval<int>()))>> : std::true_type
{};

template<typename, typename = void>
struct has_setNumVisible : std::false_type
{};
template<typename T>
struct has_setNumVisible<
  T,
  std::void_t<decltype(std::declval<T*>()->setNumVisible(std::declval<int>()))>>
  : std::true_type
{};

template<typename, typename = void>
struct has_getItemText : std::false_type
{};
template<typename T>
struct has_getItemText<
  T,
  std::void_t<decltype(std::declval<const T*>()->getItemText(
    std::declval<int>()))>> : std::true_type
{};

template<typename, typename = void>
struct has_getCurrentItem : std::false_type
{};
template<typename T>
struct has_getCurrentItem<
  T,
  std::void_t<decltype(std::declval<const T*>()->getCurrentItem())>>
  : std::true_type
{};

template<typename, typename = void>
struct has_getNumItems : std::false_type
{};
template<typename T>
struct has_getNumItems<
  T,
  std::void_t<decltype(std::declval<const T*>()->getNumItems())>>
  : std::true_type
{};

template<typename W>
inline const char*
ext_get_text(const W* self)
{
  if constexpr (has_getText<W>::value) {
    return string_result(self->getText());
  }
  return nullptr;
}

template<typename W>
inline void
ext_set_text(W* self, const char* text)
{
  if constexpr (has_setText<W>::value) {
    self->setText(text);
  }
}

template<typename W>
inline void
ext_set_text_color(W* self, unsigned color)
{
  if constexpr (has_setTextColor<W>::value) {
    self->setTextColor(color);
  }
}

template<typename W>
inline void
ext_set_font(W* self, const char* family, int size)
{
  if constexpr (has_getFont<W>::value && has_setFont<W>::value) {
    auto old_font = self->getFont();
    auto new_font = new FXFont(self->getApp(), family, size, 0, 0);
    new_font->create();
    self->setFont(new_font);
    if (old_font && old_font != self->getApp()->getNormalFont()) {
      delete old_font;
    }
  }
}

// OPAQUE HANDLE TYPES used only by internal implementation.
// CbWidget itself comes from foxtk.h — the sender FOX hands to handle()
// is a bare FXObject*, but every widget constructible through this API is
// an FXWindow, so the public callback type takes FXWindow* and callBack()
// below casts accordingly instead of keeping a second, mismatched alias.
typedef long (*CbTimer)(FXApp* app, void* c);

// Common tag base for internal target objects this wrapper attaches to a
// widget via setTarget() (CTarget, CMouseTarget below). FXWindow does not
// own or free its target — plain FOX leaves that to the caller — so
// FXObject_delete uses this base to find and free a wrapper-owned target
// before destroying the widget it's attached to. See FXObject_delete.
class CWrapperTarget : public FXObject
{
private:
  void* context = nullptr;
  CbDrop drop = nullptr;

public:
  CWrapperTarget(const CWrapperTarget&) = delete;
  CWrapperTarget& operator=(const CWrapperTarget&) = delete;
  CWrapperTarget(CWrapperTarget&&) = delete;
  CWrapperTarget& operator=(CWrapperTarget&&) = delete;
  ~CWrapperTarget() override
  {
    if (drop)
      drop(context);
  }

protected:
  CWrapperTarget() = default;
  CWrapperTarget(void* ctx, CbDrop drop_fn)
    : context(ctx)
    , drop(drop_fn)
  {
  }
};

void clear_wrapper_target(FXWindow* window)
{
  if (window) {
    if (auto target = dynamic_cast<CWrapperTarget*>(window->getTarget())) {
      window->setTarget(nullptr);
      delete target;
    }
  }
}

class CTarget : public CWrapperTarget
{
  // FXDECLARE generates friend operator<</operator>> for FXStream
  // (de)serialization on every class that uses it -- required for FOX's
  // message-dispatch metaclass system to work (FXMAPFUNC/handle()), but
  // these three internal target classes are pure runtime objects that
  // are never saved/loaded via FXStream, so the generated operators are
  // always unused. Suppressed narrowly (just this line) rather than
  // dropping FXDECLARE, which would break message dispatch.
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
  FXDECLARE(CTarget)
#pragma GCC diagnostic pop
protected:
  CTarget() {}

private:
  CbWidget callback = nullptr;
  void* context = nullptr;

public:
  enum
  {
    SEL_COMMAND,
    SEL_CHANGED
  };
  CTarget(CbWidget cb, void* ctx, CbDrop drop)
    : CWrapperTarget(ctx, drop)
    , callback(cb)
    , context(ctx)
  {
  }
  long callBack(FXObject* wgt, FXSelector, void*)
  {
    foxtk_registry::CallbackScope scope;
    long result = 0;
    if (this->callback)
      result = this->callback(as_raw<FXWindow>(wgt), this->context);
    return result;
  }
};

FXDEFMAP(CTarget)
CTargetMap[] = {
  FXMAPFUNC(SEL_COMMAND, CTarget::SEL_COMMAND, CTarget::callBack),
  FXMAPFUNC(SEL_CHANGED, CTarget::SEL_CHANGED, CTarget::callBack),
  // Id 0 is the widget's default message. A table uses these to open and
  // commit its cell editor. Buttons do not forward either message.
  FXMAPFUNC(SEL_DOUBLECLICKED, 0, CTarget::callBack),
  FXMAPFUNC(SEL_REPLACED, 0, CTarget::callBack),
};
FXIMPLEMENT(CTarget, FXObject, CTargetMap, ARRAYNUMBER(CTargetMap))

class CCloseTarget : public CWrapperTarget
{
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
  FXDECLARE(CCloseTarget)
#pragma GCC diagnostic pop
protected:
  CCloseTarget() {}

private:
  CbWidget callback = nullptr;
  void* context = nullptr;

public:
  CCloseTarget(CbWidget cb, void* ctx, CbDrop drop)
    : CWrapperTarget(ctx, drop)
    , callback(cb)
    , context(ctx)
  {
  }
  long onClose(FXObject* wgt, FXSelector, void*)
  {
    auto* window = as_raw<FXWindow>(wgt);
    auto generation = foxtk_registry::begin_close(window);
    if (!generation)
      return 0;
    long result = 0;
    {
      foxtk_registry::CallbackScope scope;
      if (callback)
        result = callback(window, context);
    }
    const bool requested =
      foxtk_registry::take_close_requested(window, generation);
    foxtk_registry::end_close(window, generation);
    if (requested || result == 0) {
      foxtk_registry::invalidate_subtree(window);
      return 0;
    }
    return 1;
  }
};

FXDEFMAP(CCloseTarget)
CCloseTargetMap[] = {
  FXMAPFUNC(SEL_CLOSE, 0, CCloseTarget::onClose),
};
FXIMPLEMENT(CCloseTarget, FXObject, CCloseTargetMap, ARRAYNUMBER(CCloseTargetMap))

class CTimeout : public FXObject
{
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
  FXDECLARE(CTimeout)
#pragma GCC diagnostic pop
protected:
  CTimeout() {}

private:
  CbTimer callback = nullptr;
  CbDrop drop = nullptr;
  void* context = nullptr;
  unsigned millisec = 0;
  bool running = false;
  bool cancelled = false;

public:
  enum
  {
    SEL_TIMEOUT,
    SEL_CHORE
  };
  CTimeout(CbTimer cb, unsigned ms, void* ctx, CbDrop drop_fn)
    : callback(cb)
    , drop(drop_fn)
    , context(ctx)
    , millisec(ms)
  {
  }
  ~CTimeout() override
  {
    if (drop)
      drop(context);
  }
  long onTimeout(FXObject* app, FXSelector, void* ctx)
  {
    foxtk_registry::CallbackScope scope;
    long result = 0;
    running = true;
    if (this->callback) {
      auto app_ptr = as_raw<FXApp>(app);
      result = this->callback(app_ptr, ctx);
    }
    running = false;
    if (cancelled) {
      delete this;
    } else if (this->callback) {
      as_raw<FXApp>(app)->addTimeout(this, CTimeout::SEL_TIMEOUT, millisec, ctx);
    }
    return result;
  }
  void cancel(FXApp* app)
  {
    cancelled = true;
    if (!running) {
      app->removeTimeout(this, CTimeout::SEL_TIMEOUT);
      delete this;
    }
  }
  long onChore(FXObject* app, FXSelector, void* ctx)
  {
    long result = 0;
    if (this->callback)
      result = this->callback(as_raw<FXApp>(app), ctx);
    return result;
  }
};

FXDEFMAP(CTimeout)
CTimeoutMap[] = {
  FXMAPFUNC(SEL_TIMEOUT, CTimeout::SEL_TIMEOUT, CTimeout::onTimeout),
  FXMAPFUNC(SEL_CHORE, CTimeout::SEL_CHORE, CTimeout::onChore),
};
FXIMPLEMENT(CTimeout, FXObject, CTimeoutMap, ARRAYNUMBER(CTimeoutMap))

class CChore : public FXObject
{
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
  FXDECLARE(CChore)
#pragma GCC diagnostic pop
protected:
  CChore() {}

private:
  CbTimer callback = nullptr;
  CbDrop drop = nullptr;
  void* context = nullptr;
  bool running = false;
  bool cancelled = false;

public:
  enum
  {
    SEL_CHORE
  };
  CChore(CbTimer cb, void* ctx, CbDrop drop_fn)
    : callback(cb)
    , drop(drop_fn)
    , context(ctx)
  {
  }
  ~CChore() override
  {
    if (drop)
      drop(context);
  }
  long onChore(FXObject* app, FXSelector, void*)
  {
    foxtk_registry::CallbackScope scope;
    long result = 0;
    running = true;
    if (callback)
      result = callback(as_raw<FXApp>(app), context);
    running = false;
    // FOX has already unlinked this chore and does not touch the target
    // after tryHandle returns, so deleting here is safe. Deleting inside
    // the callback is not: that frees the object whose method is running.
    if (cancelled)
      delete this;
    return result;
  }
  void schedule(FXApp* app)
  {
    if (!cancelled)
      app->addChore(this, CChore::SEL_CHORE, context);
  }
  void cancel(FXApp* app)
  {
    cancelled = true;
    // Drop a chore that the callback re-queued, but do not delete the
    // target until onChore returns.
    app->removeChore(this, CChore::SEL_CHORE);
    if (!running)
      delete this;
  }
};

FXDEFMAP(CChore)
CChoreMap[] = {
  FXMAPFUNC(SEL_CHORE, CChore::SEL_CHORE, CChore::onChore),
};
FXIMPLEMENT(CChore, FXObject, CChoreMap, ARRAYNUMBER(CChoreMap))

class CCloseRequest : public FXObject
{
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
  FXDECLARE(CCloseRequest)
#pragma GCC diagnostic pop
protected:
  CCloseRequest() {}

private:
  FXWindow* window = nullptr;
  foxtk_registry::Generation generation = 0;

public:
  enum
  {
    SEL_CHORE
  };
  CCloseRequest(FXWindow* window, foxtk_registry::Generation generation)
    : window(window)
    , generation(generation)
  {
  }
  long onChore(FXObject*, FXSelector, void*)
  {
    foxtk_registry::deferred_finished(window, generation);
    if (foxtk_registry::is_alive(window, generation)
        && foxtk_registry::registry().callback_depth == 0) {
      foxtk_registry::close_window_now(window);
    }
    delete this;
    return 1;
  }
};

FXDEFMAP(CCloseRequest)
CCloseRequestMap[] = {
  FXMAPFUNC(SEL_CHORE, CCloseRequest::SEL_CHORE, CCloseRequest::onChore),
};
FXIMPLEMENT(CCloseRequest, FXObject, CCloseRequestMap, ARRAYNUMBER(CCloseRequestMap))

} // namespace

namespace foxtk_registry {

void
defer_close(FXWindow* window)
{
  if (!window)
    return;
  auto generation = acquire(window);
  if (!generation)
    return;
  auto existing = registry().deferred.find(window);
  if (existing != registry().deferred.end()
      && existing->second == generation)
    return;
  auto* app = window->getApp();
  if (!app)
    return;
  auto* request = new CCloseRequest(window, generation);
  app->addChore(request, CCloseRequest::SEL_CHORE, request);
  registry().deferred[window] = generation;
}

void
defer_requested_closes()
{
  std::vector<std::pair<FXWindow*, Generation>> requests;
  for (const auto& entry : registry().close_requested) {
    if (!registry().closing.count(entry.first))
      requests.push_back(entry);
  }
  for (const auto& request : requests) {
    auto it = registry().close_requested.find(request.first);
    if (it == registry().close_requested.end()
        || it->second != request.second)
      continue;
    if (!is_alive(request.first, request.second)) {
      registry().close_requested.erase(it);
      continue;
    }
    defer_close(request.first);
  }
}

void
close_window_now(FXWindow* window)
{
  if (!window)
    return;
  auto* shell = dynamic_cast<FXTopWindow*>(window->getShell());
  if (!shell)
    return;
  auto generation = acquire(shell);
  if (!generation)
    return;
  if (registry().closing.count(shell)) {
    registry().close_requested[shell] = generation;
    return;
  }
  if (registry().callback_depth > 0) {
    registry().close_requested[shell] = generation;
    return;
  }
  registry().closing[shell] = generation;
  invalidate_subtree(shell);
  clear_wrapper_target(shell);
  shell->close(FALSE);
  end_close(shell, generation);
  registry().close_requested.erase(shell);
}

} // namespace foxtk_registry

namespace {

class CWakeup : public FXObject
{
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
  FXDECLARE(CWakeup)
#pragma GCC diagnostic pop
protected:
  CWakeup() {}

private:
  FXApp* app = nullptr;
  CbTimer callback = nullptr;
  CbDrop drop = nullptr;
  void* context = nullptr;
  bool running = false;
  bool cancelled = false;
  bool registered = false;
#ifdef _WIN32
  HANDLE event = nullptr;
#else
  int read_fd = -1;
  int write_fd = -1;
#endif

public:
  enum
  {
    ID_WAKEUP
  };
  CWakeup(FXApp* owner, CbTimer cb, void* ctx, CbDrop drop_fn)
    : app(owner)
    , callback(cb)
    , drop(drop_fn)
    , context(ctx)
  {
  }
  ~CWakeup() override
  {
#ifdef _WIN32
    if (event)
      CloseHandle(event);
#else
    if (read_fd >= 0)
      ::close(read_fd);
    if (write_fd >= 0)
      ::close(write_fd);
#endif
    if (drop)
      drop(context);
  }
  bool open()
  {
#ifdef _WIN32
    event = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    if (!event)
      return false;
    registered = app->addInput(event, INPUT_READ, this, ID_WAKEUP);
#else
    int descriptors[2];
    if (::pipe(descriptors) != 0)
      return false;
    read_fd = descriptors[0];
    write_fd = descriptors[1];
    const int flags = fcntl(read_fd, F_GETFL, 0);
    if (flags < 0 || fcntl(read_fd, F_SETFL, flags | O_NONBLOCK) < 0)
      return false;
    registered = app->addInput(read_fd, INPUT_READ, this, ID_WAKEUP);
#endif
    return registered;
  }
  bool signal()
  {
#ifdef _WIN32
    return event && SetEvent(event) != 0;
#else
    const char byte = 1;
    for (;;) {
      const auto written = ::write(write_fd, &byte, sizeof(byte));
      if (written == sizeof(byte))
        return true;
      if (written < 0 && errno == EINTR)
        continue;
      if (written < 0 && (errno == EAGAIN || errno == EWOULDBLOCK))
        return true;
      return false;
    }
#endif
  }
  long onInput(FXObject* target, FXSelector, void*)
  {
    foxtk_registry::CallbackScope scope;
#ifndef _WIN32
    char bytes[128];
    for (;;) {
      const auto count = ::read(read_fd, bytes, sizeof(bytes));
      if (count > 0)
        continue;
      if (count < 0 && errno == EINTR)
        continue;
      break;
    }
#endif
    long result = 0;
    running = true;
    if (callback)
      result = callback(as_raw<FXApp>(target), context);
    running = false;
    if (cancelled)
      delete this;
    return result;
  }
  void cancel(FXApp* owner)
  {
    cancelled = true;
    if (registered) {
#ifdef _WIN32
      owner->removeInput(event, INPUT_READ);
#else
      owner->removeInput(read_fd, INPUT_READ);
#endif
      registered = false;
    }
    if (!running)
      delete this;
  }
};

FXDEFMAP(CWakeup)
CWakeupMap[] = {
  FXMAPFUNC(SEL_IO_READ, CWakeup::ID_WAKEUP, CWakeup::onInput),
};
FXIMPLEMENT(CWakeup, FXObject, CWakeupMap, ARRAYNUMBER(CWakeupMap))

class CMouseTarget : public CWrapperTarget
{
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
  FXDECLARE(CMouseTarget)
#pragma GCC diagnostic pop
protected:
  CMouseTarget() {}

private:
  // CbMouse comes from foxtk.h; its first parameter is the FXCanvas*, cast
  // below from the FXObject* sender that handle() actually delivers (see
  // the CTarget/CbWidget note above for why this cast is safe here).
  CbMouse callback = nullptr;
  void* context = nullptr;

public:
  CMouseTarget(CbMouse cb, void* ctx, CbDrop drop)
    : CWrapperTarget(ctx, drop)
    , callback(cb)
    , context(ctx)
  {
  }
  long callBack(FXObject* wgt, FXSelector sel, void* ptr)
  {
    foxtk_registry::CallbackScope scope;
    long result = 0;
    if (this->callback) {
      int x = 0;
      int y = 0;
      int last_x = 0;
      int last_y = 0;
      int width = 0;
      int height = 0;
      auto ev = as_raw<FXEvent>(ptr);
      int type = FXSELTYPE(sel);
      if (ev) {
        x = ev->win_x;
        y = ev->win_y;
        last_x = ev->last_x;
        last_y = ev->last_y;
        if (type == SEL_PAINT) {
          x = ev->rect.x;
          y = ev->rect.y;
          width = ev->rect.w;
          height = ev->rect.h;
        }
      }
      int code = 0;
      if (type == SEL_LEFTBUTTONPRESS)
        code = 1;
      else if (type == SEL_LEFTBUTTONRELEASE)
        code = 2;
      else if (type == SEL_MOTION)
        code = 3;
      else if (type == SEL_RIGHTBUTTONPRESS)
        code = 4;
      else if (type == SEL_RIGHTBUTTONRELEASE)
        code = 5;
      else if (type == SEL_PAINT)
        code = 6;
      else if (type == SEL_KEYPRESS)
        code = 7;
      else if (type == SEL_KEYRELEASE)
        code = 8;
      if (code == 7 || code == 8) {
        x = ev ? ev->code : 0;
        y = 0;
        last_x = 0;
        last_y = 0;
        width = 0;
        height = 0;
      }
      result = this->callback(
        as_raw<FXCanvas>(wgt), code, x, y, last_x, last_y, width, height, this->context);
    }
    return result;
  }
};

FXDEFMAP(CMouseTarget)
CMouseTargetMap[] = {
  // The canvas message id stays 0, which is FXCanvas's default selector.
  FXMAPFUNC(SEL_PAINT, 0, CMouseTarget::callBack),
  FXMAPFUNC(SEL_LEFTBUTTONPRESS, 0, CMouseTarget::callBack),
  FXMAPFUNC(SEL_LEFTBUTTONRELEASE, 0, CMouseTarget::callBack),
  FXMAPFUNC(SEL_MOTION, 0, CMouseTarget::callBack),
  FXMAPFUNC(SEL_RIGHTBUTTONPRESS, 0, CMouseTarget::callBack),
  FXMAPFUNC(SEL_RIGHTBUTTONRELEASE, 0, CMouseTarget::callBack),
  FXMAPFUNC(SEL_KEYPRESS, 0, CMouseTarget::callBack),
  FXMAPFUNC(SEL_KEYRELEASE, 0, CMouseTarget::callBack),
};
FXIMPLEMENT(CMouseTarget,
            FXObject,
            CMouseTargetMap,
            ARRAYNUMBER(CMouseTargetMap))

} // namespace

#define ASSERT_NOT_NULL(ptr, result)                                           \
  if (!(ptr))                                                                  \
  return result

// Typed extension helpers for internal wrapper implementation.
template<typename W>
inline const char*
ext_get_help_text(const W* self)
{
  return string_result(self->getHelpText());
}

template<typename W>
inline const char*
ext_get_tip_text(const W* self)
{
  return string_result(self->getTipText());
}

template<typename W>
inline void
ext_set_help_text(W* self, const char* text)
{
  self->setHelpText(text);
}

template<typename W>
inline void
ext_set_tip_text(W* self, const char* text)
{
  self->setTipText(text);
}

template<typename W, typename T>
inline T
ext_get_value(const W* self)
{
  return self->getValue();
}

template<typename W, typename T>
inline void
ext_get_range(const W* self, T* lo, T* hi)
{
  T lower, upper;
  self->getRange(lower, upper);
  if (lo)
    *lo = lower;
  if (hi)
    *hi = upper;
}

template<typename W, typename T>
inline void
ext_set_value(W* self, T value)
{
  self->setValue(value);
}

template<typename W, typename T>
inline void
ext_set_range(W* self, T lo, T hi)
{
  self->setRange(lo, hi);
}

template<typename W>
inline void
ext_append_item(W* self, const char* text)
{
  self->appendItem(text);
}

template<typename W>
inline void
ext_clear_items(W* self)
{
  self->clearItems();
}

template<typename W>
inline void
ext_set_current_item(W* self, int index)
{
  self->setCurrentItem(index);
}

template<typename W>
inline void
ext_set_num_visible(W* self, int nvis)
{
  self->setNumVisible(nvis);
}

template<typename W>
inline const char*
ext_get_item_text(const W* self, int index)
{
  return string_result(self->getItemText(index));
}

template<typename W>
inline int
ext_get_current_item(const W* self)
{
  return self->getCurrentItem();
}

template<typename W>
inline int
ext_get_num_items(const W* self)
{
  return self->getNumItems();
}

extern "C"
{
  //~ fxdefs.h
  unsigned fx_rgb(unsigned r, unsigned g, unsigned b)
  {
    return FXRGB(r, g, b);
  }
  unsigned fx_rgba(unsigned r, unsigned g, unsigned b, unsigned a)
  {
    return FXRGBA(r, g, b, a);
  }
  unsigned fx_red_val(unsigned rgba)
  {
    return FXREDVAL(rgba);
  }
  unsigned fx_green_val(unsigned rgba)
  {
    return FXGREENVAL(rgba);
  }
  unsigned fx_blue_val(unsigned rgba)
  {
    return FXBLUEVAL(rgba);
  }
  unsigned fx_alpha_val(unsigned rgba)
  {
    return FXALPHAVAL(rgba);
  }
  unsigned fx_make_hilite_color(unsigned color)
  {
    return makeHiliteColor(color);
  }
  unsigned fx_make_shadow_color(unsigned color)
  {
    return makeShadowColor(color);
  }

  // ============================================================================
  // BASE WIDGETS
  // ============================================================================
  //~ FXObject.h
  uint64_t FXObject_acquire(FXObject* self)
  {
    return foxtk_registry::acquire(self);
  }
  unsigned char FXObject_is_alive(FXObject* self, uint64_t generation)
  {
    return foxtk_registry::is_alive(self, generation) ? 1 : 0;
  }
  void FXObject_delete(FXObject* self)
  {
    if (!self) {
      return;
    }
    if (auto* window = dynamic_cast<FXWindow*>(self)) {
      if (foxtk_registry::registry().closing.count(window)
          || foxtk_registry::registry().callback_depth > 0) {
        foxtk_registry::request_close(window);
        return;
      }
      auto generation = foxtk_registry::begin_close(window);
      if (!generation) {
        return;
      }
      foxtk_registry::invalidate_subtree(window);
      clear_wrapper_target(window);
      delete self;
      foxtk_registry::end_close(window, generation);
      foxtk_registry::registry().close_requested.erase(window);
      return;
    }
    foxtk_registry::invalidate(self);
    delete self;
  }

  //~ FXId.h
  FXApp* FXId_get_app(const FXId* self)
  {
    ASSERT_NOT_NULL(self, nullptr);
    return self->getApp();
  }
  FXID FXId_get_id(const FXId* self)
  {
    return self->id();
  }

  // ============================================================================
  // DRAWING
  // ============================================================================
  //~ FXDrawable.h
  int FXDrawable_get_height(const FXDrawable* self)
  {
    return self->getHeight();
  }
  int FXDrawable_get_width(const FXDrawable* self)
  {
    return self->getWidth();
  }

  // ============================================================================
  // WINDOW MANAGEMENT
  // ============================================================================
  //~ FXWindow.h
  FXWindow* FXWindow_get_parent(const FXWindow* self)
  {
    ASSERT_NOT_NULL(self, nullptr);
    return self->getParent();
  }
  FXWindow* FXWindow_get_root(const FXWindow* self)
  {
    ASSERT_NOT_NULL(self, nullptr);
    return self->getRoot();
  }
  FXWindow* FXWindow_get_shell(const FXWindow* self)
  {
    ASSERT_NOT_NULL(self, nullptr);
    return self->getShell();
  }
  long FXWindow_has_focus(const FXWindow* self)
  {
    return self->hasFocus();
  }
  void FXWindow_set_target(FXWindow* self, CbWidget cb, void* ctx, CbDrop drop)
  {
    if (!self) {
      if (drop)
        drop(ctx);
      return;
    }
    clear_wrapper_target(self);
    self->setTarget(new CTarget(cb, ctx, drop));
  }
  void FXWindow_set_selector(FXWindow* self, int val)
  {
    if (val == 0)
      self->setSelector(CTarget::SEL_COMMAND);
    else if (val == 1)
      self->setSelector(CTarget::SEL_CHANGED);
  }
  void FXWindow_set_width(FXWindow* self, int width)
  {
    self->setWidth(width);
  }
  void FXWindow_set_x(FXWindow* self, int x)
  {
    self->setX(x);
  }
  void FXWindow_set_y(FXWindow* self, int y)
  {
    self->setY(y);
  }
  int FXWindow_get_x(const FXWindow* self)
  {
    return self ? self->getX() : 0;
  }
  int FXWindow_get_y(const FXWindow* self)
  {
    return self ? self->getY() : 0;
  }
  void FXWindow_position(FXWindow* self, int x, int y, int width, int height)
  {
    if (self) {
      self->position(x, y, width, height);
    }
  }
  void FXWindow_place_shell(FXWindow* self, int x, int y, int width, int height)
  {
    if (!self) {
      return;
    }
    auto* shell = self->getShell();
    if (!shell) {
      return;
    }
    if (width <= 0) {
      width = shell->getWidth();
    }
    if (height <= 0) {
      height = shell->getHeight();
    }
    shell->position(x, y, width, height);
  }
  void FXWindow_shell_geometry(const FXWindow* self, int* x, int* y, int* width, int* height)
  {
    int sx = 0;
    int sy = 0;
    int sw = 0;
    int sh = 0;
    if (self) {
      if (auto* shell = self->getShell()) {
        sx = shell->getX();
        sy = shell->getY();
        sw = shell->getWidth();
        sh = shell->getHeight();
      }
    }
    if (x) {
      *x = sx;
    }
    if (y) {
      *y = sy;
    }
    if (width) {
      *width = sw;
    }
    if (height) {
      *height = sh;
    }
  }
  void FXWindow_on_close(FXWindow* self, CbWidget cb, void* ctx, CbDrop drop)
  {
    if (!self) {
      if (drop) {
        drop(ctx);
      }
      return;
    }
    clear_wrapper_target(self);
    self->setTarget(new CCloseTarget(cb, ctx, drop));
  }
  void FXWindow_set_shell_title(FXWindow* self, const char* title)
  {
    if (!self || !title) {
      return;
    }
    if (auto* shell = dynamic_cast<FXTopWindow*>(self->getShell())) {
      shell->setTitle(title);
    }
  }
  void FXWindow_set_shown(FXWindow* self, unsigned char shown)
  {
    if (self) {
      if (shown) {
        self->show();
      } else {
        self->hide();
      }
    }
  }
  void FXWindow_grab(FXWindow* self)
  {
    if (self) {
      self->grab();
    }
  }
  void FXWindow_ungrab(FXWindow* self)
  {
    if (self) {
      self->ungrab();
    }
  }
  void FXWindow_close_shell(FXWindow* self)
  {
    foxtk_registry::request_close(self);
  }
  void FXWindow_set_frame_style(FXWindow* self, unsigned style)
  {
    if (!self) {
      return;
    }
    if (auto* packer = dynamic_cast<FXPacker*>(self)) {
      packer->setFrameStyle(style);
      return;
    }
    if (auto* frame = dynamic_cast<FXFrame*>(self)) {
      frame->setFrameStyle(style);
    }
  }
  void FXWindow_refresh(FXWindow* self)
  {
    if (self) {
      self->update();
    }
  }
  void FXWindow_set_focus(FXWindow* self)
  {
    if (self) {
      self->setFocus();
    }
  }
  void FXWindow_translate_to_root(const FXWindow* self, int x, int y, int* ox, int* oy)
  {
    int tx = x;
    int ty = y;
    if (self) {
      if (FXWindow* root = self->getRoot()) {
        self->translateCoordinatesTo(tx, ty, root, x, y);
      }
    }
    if (ox) {
      *ox = tx;
    }
    if (oy) {
      *oy = ty;
    }
  }
  void FXWindow_set_height(FXWindow* self, int height)
  {
    self->setHeight(height);
  }
  void FXWindow_set_layout_hints(FXWindow* self, unsigned val)
  {
    self->setLayoutHints(val);
  }
  unsigned FXWindow_get_layout_hints(const FXWindow* self)
  {
    return self ? self->getLayoutHints() : 0;
  }
  void FXWindow_disable(FXWindow* self)
  {
    self->disable();
  }
  void FXWindow_set_back_color(FXWindow* self, unsigned color)
  {
    if (self) {
      self->setBackColor(color);
    }
  }
  unsigned FXWindow_get_back_color(const FXWindow* self)
  {
    return self ? self->getBackColor() : 0;
  }
  void FXWindow_enable(FXWindow* self)
  {
    self->enable();
  }

  //~ FXComposite.h
  int FXComposite_child_width(const FXComposite* self)
  {
    return self->maxChildWidth();
  }
  int FXComposite_child_height(const FXComposite* self)
  {
    return self->maxChildHeight();
  }

  //~ FXDragCorner.h
  FXDragCorner* FXDragCorner_new(FXComposite* prt)
  {
    return make_widget<FXDragCorner, FXComposite>(prt);
  }

  // ============================================================================
  // APPLICATION
  // ============================================================================
  //~ FXApp.h
  FXApp* FXApp_new(const char* name, const char* vendor, int argc, char** argv)
  {
    auto app = make_tracked<FXApp>(nullptr, name, vendor);
    app->init(argc, argv);
    return app;
  }
  int FXApp_run(FXApp* self)
  {
    self->create();
    return self->run();
  }
  int FXApp_read_int(FXApp* self, const char* section, const char* key, int fallback)
  {
    if (!self || !section || !key) {
      return fallback;
    }
    return self->reg().readIntEntry(section, key, fallback);
  }
  void FXApp_write_int(FXApp* self, const char* section, const char* key, int value)
  {
    if (self && section && key) {
      self->reg().writeIntEntry(section, key, value);
    }
  }
  double FXApp_read_real(FXApp* self, const char* section, const char* key, double fallback)
  {
    if (!self || !section || !key) {
      return fallback;
    }
    return self->reg().readRealEntry(section, key, fallback);
  }
  void FXApp_write_real(FXApp* self, const char* section, const char* key, double value)
  {
    if (self && section && key) {
      self->reg().writeRealEntry(section, key, value);
    }
  }
  unsigned FXApp_read_color(FXApp* self,
                            const char* section,
                            const char* key,
                            unsigned fallback)
  {
    if (!self || !section || !key) {
      return fallback;
    }
    return self->reg().readColorEntry(section, key, fallback);
  }
  void FXApp_write_color(FXApp* self, const char* section, const char* key, unsigned color)
  {
    if (self && section && key) {
      self->reg().writeColorEntry(section, key, color);
    }
  }
  const char* FXApp_read_string(FXApp* self,
                                const char* section,
                                const char* key,
                                const char* fallback)
  {
    if (!self || !section || !key) {
      return string_result(fallback ? fallback : "");
    }
    const char* value = self->reg().readStringEntry(section, key, fallback);
    return string_result(value ? value : "");
  }
  void FXApp_write_string(FXApp* self,
                          const char* section,
                          const char* key,
                          const char* value)
  {
    if (self && section && key && value) {
      self->reg().writeStringEntry(section, key, value);
    }
  }
  FXTimeout* FXApp_add_timeout(FXApp* self, CbTimer cb, unsigned ms, void* ctx,
                               CbDrop drop)
  {
    auto timeout = new CTimeout(cb, ms, ctx, drop);
    self->addTimeout(timeout, CTimeout::SEL_TIMEOUT, ms, ctx);
    // FXTimeout is a synthetic opaque handle with no real FOX counterpart
    // to alias (unlike the other typedefs in this file), so it isn't
    // related to CTimeout by inheritance — as_raw's static_cast doesn't
    // apply; reinterpret_cast is the correct tool for this one.
    return reinterpret_cast<FXTimeout*>(timeout);
  }
  void FXApp_remove_timeout(FXApp* self, FXTimeout* handle)
  {
    auto timeout = reinterpret_cast<CTimeout*>(handle);
    timeout->cancel(self);
  }
  FXChore* FXApp_add_chore(FXApp* self, CbTimer cb, void* ctx, CbDrop drop)
  {
    auto chore = new CChore(cb, ctx, drop);
    self->addChore(chore, CChore::SEL_CHORE, ctx);
    return reinterpret_cast<FXChore*>(chore);
  }
  void FXApp_schedule_chore(FXApp* self, FXChore* handle)
  {
    auto chore = reinterpret_cast<CChore*>(handle);
    chore->schedule(self);
  }
  void FXApp_remove_chore(FXApp* self, FXChore* handle)
  {
    auto chore = reinterpret_cast<CChore*>(handle);
    chore->cancel(self);
  }
  FXWakeup* FXApp_add_wakeup(FXApp* self, CbTimer cb, void* ctx, CbDrop drop)
  {
    auto wakeup = new (std::nothrow) CWakeup(self, cb, ctx, drop);
    if (!wakeup) {
      if (drop)
        drop(ctx);
      return nullptr;
    }
    if (!wakeup->open()) {
      delete wakeup;
      return nullptr;
    }
    return reinterpret_cast<FXWakeup*>(wakeup);
  }
  int FXWakeup_signal(FXWakeup* handle)
  {
    auto wakeup = reinterpret_cast<CWakeup*>(handle);
    return wakeup && wakeup->signal();
  }
  void FXApp_remove_wakeup(FXApp* self, FXWakeup* handle)
  {
    auto wakeup = reinterpret_cast<CWakeup*>(handle);
    if (wakeup)
      wakeup->cancel(self);
  }

  //~ FXCursor.h
  FXCursor* FXCursor_new(FXApp* app, int stock_cursor_id)
  {
    return make_widget<FXCursor, FXApp>(
      app, static_cast<FXStockCursor>(stock_cursor_id));
  }

  //~ FXToolTip.h
  FXToolTip* FXToolTip_new(FXApp* app)
  {
    return make_widget<FXToolTip, FXApp>(app);
  }
  void FXToolTip_show(FXToolTip* self)
  {
    self->show();
  }
  const char* FXToolTip_get_text(const FXToolTip* self)
  {
    return ext_get_text(self);
  }
  void FXToolTip_set_text(FXToolTip* self, const char* text)
  {
    ext_set_text(self, text);
  }
  void FXToolTip_set_text_color(FXToolTip* self, unsigned color)
  {
    ext_set_text_color(self, color);
  }
  void FXToolTip_set_font(FXToolTip* self, const char* family, int size)
  {
    ext_set_font(self, family, size);
  }

  //~ FXFrame.h
  void FXFrame_set_style(FXFrame* self, unsigned style)
  {
    self->setFrameStyle(style);
  }
  unsigned FXFrame_get_style(const FXFrame* self)
  {
    return self->getFrameStyle();
  }
  void FXFrame_set_pad_bottom(FXFrame* self, int pad)
  {
    self->setPadBottom(pad);
  }
  void FXFrame_set_pad_left(FXFrame* self, int pad)
  {
    self->setPadLeft(pad);
  }
  void FXFrame_set_pad_right(FXFrame* self, int pad)
  {
    self->setPadRight(pad);
  }
  void FXFrame_set_pad_top(FXFrame* self, int pad)
  {
    self->setPadTop(pad);
  }
  void FXFrame_set_base_color(FXFrame* self, unsigned color)
  {
    self->setBaseColor(color);
  }
  void FXFrame_set_border_color(FXFrame* self, unsigned color)
  {
    self->setBorderColor(color);
  }
  void FXFrame_set_hilite_color(FXFrame* self, unsigned color)
  {
    self->setHiliteColor(color);
  }
  void FXFrame_set_shadow_color(FXFrame* self, unsigned color)
  {
    self->setShadowColor(color);
  }

  //~ FXKnob.h
  FXKnob* FXKnob_new(FXComposite* parent)
  {
    ASSERT_NOT_NULL(parent, nullptr);
    return make_widget<FXKnob, FXComposite>(parent);
  }
  int FXKnob_get_value(const FXKnob* self)
  {
    return ext_get_value<FXKnob, int>(self);
  }
  void FXKnob_get_range(const FXKnob* self, int* lo, int* hi)
  {
    ext_get_range<FXKnob, int>(self, lo, hi);
  }
  void FXKnob_set_value(FXKnob* self, int value)
  {
    ext_set_value<FXKnob, int>(self, value);
  }
  void FXKnob_set_range(FXKnob* self, int lo, int hi)
  {
    ext_set_range<FXKnob, int>(self, lo, hi);
  }
  const char* FXKnob_get_help_text(const FXKnob* self)
  {
    return ext_get_help_text(self);
  }
  const char* FXKnob_get_tip_text(const FXKnob* self)
  {
    return ext_get_tip_text(self);
  }
  void FXKnob_set_help_text(FXKnob* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FXKnob_set_tip_text(FXKnob* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FXLabel.h
  FXLabel* FXLabel_new(FXComposite* parent, const char* title)
  {
    ASSERT_NOT_NULL(parent, nullptr);
    return make_widget<FXLabel, FXComposite>(parent, title);
  }
  void FXLabel_set_icon(FXLabel* self, FXIcon* icon)
  {
    if (self) {
      self->setIcon(icon);
    }
  }
  void FXLabel_set_justify(FXLabel* self, unsigned justify)
  {
    self->setJustify(justify);
  }
  unsigned FXLabel_get_justify(const FXLabel* self)
  {
    return self->getJustify();
  }
  const char* FXLabel_get_text(const FXLabel* self)
  {
    return ext_get_text(self);
  }
  void FXLabel_set_text(FXLabel* self, const char* text)
  {
    ext_set_text(self, text);
  }
  void FXLabel_set_text_color(FXLabel* self, unsigned color)
  {
    ext_set_text_color(self, color);
  }
  void FXLabel_set_font(FXLabel* self, const char* family, int size)
  {
    ext_set_font(self, family, size);
  }

  //~ FXArrowButton.h
  FXArrowButton* FXArrowButton_new(FXComposite* parent)
  {
    ASSERT_NOT_NULL(parent, nullptr);
    return make_widget<FXArrowButton, FXComposite>(parent);
  }
  void FXArrowButton_set_arrow_size(FXArrowButton* self, int size)
  {
    self->setArrowSize(size);
  }
  void FXArrowButton_set_arrow_color(FXArrowButton* self, unsigned color)
  {
    self->setArrowColor(color);
  }
  unsigned FXArrowButton_get_justify(const FXArrowButton* self)
  {
    return self->getJustify();
  }
  void FXArrowButton_set_justify(FXArrowButton* self, unsigned justify)
  {
    self->setJustify(justify);
  }
  unsigned FXArrowButton_get_state(const FXArrowButton* self)
  {
    return self->getState();
  }
  void FXArrowButton_set_state(FXArrowButton* self, unsigned check)
  {
    self->setState(check);
  }
  const char* FXArrowButton_get_help_text(const FXArrowButton* self)
  {
    return ext_get_help_text(self);
  }
  const char* FXArrowButton_get_tip_text(const FXArrowButton* self)
  {
    return ext_get_tip_text(self);
  }
  void FXArrowButton_set_help_text(FXArrowButton* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FXArrowButton_set_tip_text(FXArrowButton* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FXMessageBox.h
  unsigned FXMessageBox_error(FXWindow* owner,
                              unsigned opts,
                              const char* caption,
                              const char* message)
  {
    return FXMessageBox::error(owner, opts, caption, "%s", message);
  }
  unsigned FXMessageBox_warning(FXWindow* owner,
                                unsigned opts,
                                const char* caption,
                                const char* message)
  {
    return FXMessageBox::warning(owner, opts, caption, "%s", message);
  }
  unsigned FXMessageBox_question(FXWindow* owner,
                                 unsigned opts,
                                 const char* caption,
                                 const char* message)
  {
    return FXMessageBox::question(owner, opts, caption, "%s", message);
  }
  unsigned FXMessageBox_information(FXWindow* owner,
                                    unsigned opts,
                                    const char* caption,
                                    const char* message)
  {
    return FXMessageBox::information(owner, opts, caption, "%s", message);
  }

  //~ FXInputDialog.h
  const char* FXInputDialog_get_string(FXWindow* owner,
                                       const char* caption,
                                       const char* label,
                                       const char* initial)
  {
    FXString result = initial ? initial : "";
    if (FXInputDialog::getString(result, owner, caption, label))
      return string_result(result);
    return nullptr;
  }
  unsigned char FXInputDialog_get_integer(int* result,
                                          FXWindow* owner,
                                          const char* caption,
                                          const char* label,
                                          int lo,
                                          int hi)
  {
    FXint value = (result) ? *result : 0;
    if (!FXInputDialog::getInteger(value, owner, caption, label, nullptr, lo, hi))
      return 0;
    if (result)
      *result = value;
    return 1;
  }

  //~ FXChoiceBox.h
  int FXChoiceBox_ask(FXWindow* owner,
                      unsigned opts,
                      const char* caption,
                      const char* text,
                      FXIcon* icon,
                      const char** choices)
  {
    return FXChoiceBox::ask(owner, opts, caption, text, icon, choices);
  }

  //~ FXPrintDialog.h
  FXPrintDialog* FXPrintDialog_new(FXWindow* owner, const char* title)
  {
    return make_widget<FXPrintDialog, FXWindow>(owner, title);
  }
  unsigned FXPrintDialog_execute(FXPrintDialog* self)
  {
    return self ? self->execute() : 0;
  }

  //~ FXTriStateButton.h
  FXTriStateButton* FXTriStateButton_new(FXComposite* prt,
                                         const char* text1,
                                         const char* text2,
                                         const char* text3)
  {
    return make_widget<FXTriStateButton, FXComposite>(prt, text1, text2, text3);
  }

  //~ FXTreeListBox.h
  FXTreeListBox* FXTreeListBox_new(FXComposite* prt)
  {
    return make_widget<FXTreeListBox, FXComposite>(prt);
  }

  //~ FXDriveBox.h
  FXDriveBox* FXDriveBox_new(FXComposite* prt)
  {
    return make_widget<FXDriveBox, FXComposite>(prt);
  }

  //~ FXDirBox.h
  FXDirBox* FXDirBox_new(FXComposite* prt)
  {
    return make_widget<FXDirBox, FXComposite>(prt);
  }
  FXDirList* FXDirList_new(FXComposite* prt)
  {
    return make_widget<FXDirList, FXComposite>(
        prt,
        nullptr,
        0,
        TREELIST_SHOWS_LINES | TREELIST_SHOWS_BOXES | TREELIST_BROWSESELECT |
            LAYOUT_FILL_X | LAYOUT_FILL_Y);
  }
  void FXDirList_set_directory(FXDirList* self, const char* path)
  {
    if (self && path) {
      self->setDirectory(path);
    }
  }
  const char* FXDirList_get_directory(const FXDirList* self)
  {
    return self ? string_result(self->getDirectory()) : "";
  }
  const char* FXDirList_get_current_path(const FXDirList* self)
  {
    if (!self || !self->getCurrentItem()) {
      return "";
    }
    return string_result(self->getItemPathname(self->getCurrentItem()));
  }
  void FXDirList_set_pattern(FXDirList* self, const char* pattern)
  {
    if (self && pattern) {
      self->setPattern(pattern);
    }
  }
  void FXDirList_set_pattern_text(FXDirList* self, const char* pattern_text)
  {
    if (self && pattern_text) {
      self->setPattern(FXFileSelector::patternFromText(pattern_text));
    }
  }
  void FXDirList_toggle_hidden(FXDirList* self)
  {
    if (self) {
      self->handle(self, FXSEL(SEL_COMMAND, FXDirList::ID_TOGGLE_HIDDEN), nullptr);
    }
  }
  FXDirSelector* FXDirSelector_new(FXComposite* prt)
  {
    return make_widget<FXDirSelector, FXComposite>(prt);
  }

  //~ FXDirDialog.h
  FXDirDialog* FXDirDialog_new(FXWindow* owner, const char* title)
  {
    return make_widget<FXDirDialog, FXWindow>(owner, title);
  }
  unsigned FXDirDialog_execute(FXDirDialog* self)
  {
    return self->execute();
  }
  void FXDirDialog_set_directory(FXDirDialog* self, const char* path)
  {
    self->setDirectory(path);
  }
  const char* FXDirDialog_get_directory(const FXDirDialog* self)
  {
    return string_result(self->getDirectory());
  }
  void FXDirDialog_show_files(FXDirDialog* self, unsigned char showing)
  {
    self->showFiles(showing != 0);
  }
  void FXDirDialog_show_hidden_files(FXDirDialog* self, unsigned char showing)
  {
    self->showHiddenFiles(showing != 0);
  }
  const char* FXDirDialog_get_open_directory(FXWindow* owner,
                                             const char* caption,
                                             const char* path)
  {
    return string_result(FXDirDialog::getOpenDirectory(owner, caption, path));
  }

  //~ FXFileSelector.h
  FXFileSelector* FXFileSelector_new(FXComposite* prt)
  {
    return make_widget<FXFileSelector, FXComposite>(prt);
  }
  FXFileList* FXFileList_new(FXComposite* prt)
  {
    return make_widget<FXFileList, FXComposite>(
        prt,
        nullptr,
        0,
        ICONLIST_BIG_ICONS | ICONLIST_AUTOSIZE | LAYOUT_FILL_X | LAYOUT_FILL_Y);
  }
  void FXFileList_set_directory(FXFileList* self, const char* path)
  {
    if (self && path) {
      self->setDirectory(path);
    }
  }
  const char* FXFileList_get_directory(const FXFileList* self)
  {
    return self ? string_result(self->getDirectory()) : "";
  }
  const char* FXFileList_get_current_file(const FXFileList* self)
  {
    return self ? string_result(self->getCurrentFile()) : "";
  }
  const char* FXFileList_get_item_pathname(const FXFileList* self, int index)
  {
    return self ? string_result(self->getItemPathname(index)) : "";
  }
  unsigned char FXFileList_is_item_directory(const FXFileList* self, int index)
  {
    return self && self->isItemDirectory(index);
  }
  int FXFileList_get_num_items(const FXFileList* self)
  {
    return self ? self->getNumItems() : 0;
  }
  void FXFileList_set_pattern(FXFileList* self, const char* pattern)
  {
    if (self && pattern) {
      self->setPattern(pattern);
    }
  }
  void FXFileList_set_pattern_text(FXFileList* self, const char* pattern_text)
  {
    if (self && pattern_text) {
      self->setPattern(FXFileSelector::patternFromText(pattern_text));
    }
  }
  void FXFileList_refresh(FXFileList* self)
  {
    if (self) {
      self->handle(self, FXSEL(SEL_COMMAND, FXFileList::ID_REFRESH), nullptr);
    }
  }
  void FXFileList_set_view(FXFileList* self, int view)
  {
    if (!self) {
      return;
    }
    FXSelector selector = FXFileList::ID_SHOW_BIG_ICONS;
    if (view == 1) {
      selector = FXFileList::ID_SHOW_MINI_ICONS;
    } else if (view == 2) {
      selector = FXFileList::ID_SHOW_DETAILS;
    }
    self->handle(self, FXSEL(SEL_COMMAND, selector), nullptr);
  }
  void FXFileList_set_sort(FXFileList* self, int sort, unsigned char reverse)
  {
    if (!self) {
      return;
    }
    static const FXIconListSortFunc ascending[] = {
        FXFileList::ascendingCase,
        FXFileList::ascendingType,
        FXFileList::ascendingSize,
        FXFileList::ascendingTime,
        FXFileList::ascendingUser,
        FXFileList::ascendingGroup};
    static const FXIconListSortFunc descending[] = {
        FXFileList::descendingCase,
        FXFileList::descendingType,
        FXFileList::descendingSize,
        FXFileList::descendingTime,
        FXFileList::descendingUser,
        FXFileList::descendingGroup};
    if (sort < 0 || sort >= static_cast<int>(sizeof(ascending) / sizeof(ascending[0]))) {
      sort = 0;
    }
    self->setSortFunc(reverse ? descending[sort] : ascending[sort]);
  }
  void FXFileList_select_all(FXFileList* self)
  {
    if (self) {
      self->handle(self, FXSEL(SEL_COMMAND, FXFileList::ID_SELECT_ALL), nullptr);
    }
  }
  void FXFileList_deselect_all(FXFileList* self)
  {
    if (self) {
      self->handle(self, FXSEL(SEL_COMMAND, FXFileList::ID_DESELECT_ALL), nullptr);
    }
  }
  void FXFileList_invert_selection(FXFileList* self)
  {
    if (self) {
      self->handle(self, FXSEL(SEL_COMMAND, FXFileList::ID_SELECT_INVERSE), nullptr);
    }
  }
  void FXFileList_toggle_hidden(FXFileList* self)
  {
    if (self) {
      self->handle(self, FXSEL(SEL_COMMAND, FXFileList::ID_TOGGLE_HIDDEN), nullptr);
    }
  }

  //~ FXFontDialog.h
  FXFontDialog* FXFontDialog_new(FXWindow* owner, const char* title)
  {
    return make_widget<FXFontDialog, FXWindow>(owner, title);
  }
  unsigned FXFontDialog_execute(FXFontDialog* self)
  {
    return self->execute();
  }
  void FXFontDialog_set_font_selection(FXFontDialog* self,
                                       const char* family,
                                       int point_size)
  {
    FXFontDesc desc;
    memset(&desc, 0, sizeof(desc));
    if (family)
      strncpy(desc.face, family, sizeof(desc.face) - 1);
    desc.size = static_cast<FXushort>(point_size * 10);
    self->setFontSelection(desc);
  }
  const char* FXFontDialog_get_font_selection(const FXFontDialog* self,
                                              int* point_size_out)
  {
    FXFontDesc desc;
    self->getFontSelection(desc);
    if (point_size_out)
      *point_size_out = desc.size / 10;
    return string_result(FXString(desc.face));
  }

  //~ FXFontSelector.h
  FXFontSelector* FXFontSelector_new(FXComposite* prt)
  {
    return make_widget<FXFontSelector, FXComposite>(prt);
  }

  //~ FXColorSelector.h
  FXColorSelector* FXColorSelector_new(FXComposite* prt)
  {
    return make_widget<FXColorSelector, FXComposite>(prt);
  }

  //~ FXDial.h
  FXDial* FXDial_new(FXComposite* prt)
  {
    return make_widget<FXDial, FXComposite>(prt);
  }
  int FXDial_get_value(const FXDial* self)
  {
    return ext_get_value<FXDial, int>(self);
  }
  void FXDial_get_range(const FXDial* self, int* lo, int* hi)
  {
    ext_get_range<FXDial, int>(self, lo, hi);
  }
  void FXDial_set_value(FXDial* self, int value)
  {
    ext_set_value<FXDial, int>(self, value);
  }
  void FXDial_set_range(FXDial* self, int lo, int hi)
  {
    ext_set_range<FXDial, int>(self, lo, hi);
  }
  const char* FXDial_get_help_text(const FXDial* self)
  {
    return ext_get_help_text(self);
  }
  const char* FXDial_get_tip_text(const FXDial* self)
  {
    return ext_get_tip_text(self);
  }
  void FXDial_set_help_text(FXDial* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FXDial_set_tip_text(FXDial* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FXColorWell.h
  FXColorWell* FXColorWell_new(FXComposite* prt)
  {
    return make_widget<FXColorWell, FXComposite>(prt);
  }
  void FXColorWell_set_rgba(FXColorWell* self, unsigned color)
  {
    if (self) {
      self->setRGBA(color, FALSE);
    }
  }
  unsigned FXColorWell_get_rgba(const FXColorWell* self)
  {
    return self ? self->getRGBA() : 0;
  }
  const char* FXColorWell_get_help_text(const FXColorWell* self)
  {
    return ext_get_help_text(self);
  }
  const char* FXColorWell_get_tip_text(const FXColorWell* self)
  {
    return ext_get_tip_text(self);
  }
  void FXColorWell_set_help_text(FXColorWell* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FXColorWell_set_tip_text(FXColorWell* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FXColorWheel.h
  FXColorWheel* FXColorWheel_new(FXComposite* prt)
  {
    return make_widget<FXColorWheel, FXComposite>(prt);
  }
  const char* FXColorWheel_get_help_text(const FXColorWheel* self)
  {
    return ext_get_help_text(self);
  }
  const char* FXColorWheel_get_tip_text(const FXColorWheel* self)
  {
    return ext_get_tip_text(self);
  }
  void FXColorWheel_set_help_text(FXColorWheel* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FXColorWheel_set_tip_text(FXColorWheel* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FXGradientBar.h
  FXGradientBar* FXGradientBar_new(FXComposite* prt)
  {
    return make_widget<FXGradientBar, FXComposite>(prt);
  }
  int FXGradientBar_get_num_segments(const FXGradientBar* self)
  {
    return self->getNumSegments();
  }
  int FXGradientBar_get_current_segment(const FXGradientBar* self)
  {
    return self->getCurrentSegment();
  }
  void FXGradientBar_set_current_segment(FXGradientBar* self, int index)
  {
    self->setCurrentSegment(index);
  }
  void FXGradientBar_set_segment_lower_color(FXGradientBar* self,
                                             int segment,
                                             unsigned color)
  {
    self->setSegmentLowerColor(segment, color);
  }
  void FXGradientBar_set_segment_upper_color(FXGradientBar* self,
                                             int segment,
                                             unsigned color)
  {
    self->setSegmentUpperColor(segment, color);
  }

  //~ FXColorRing.h
  FXColorRing* FXColorRing_new(FXComposite* prt)
  {
    return make_widget<FXColorRing, FXComposite>(prt);
  }
  const char* FXColorRing_get_help_text(const FXColorRing* self)
  {
    return ext_get_help_text(self);
  }
  const char* FXColorRing_get_tip_text(const FXColorRing* self)
  {
    return ext_get_tip_text(self);
  }
  void FXColorRing_set_help_text(FXColorRing* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FXColorRing_set_tip_text(FXColorRing* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FXColorBar.h
  FXColorBar* FXColorBar_new(FXComposite* prt)
  {
    return make_widget<FXColorBar, FXComposite>(prt);
  }
  const char* FXColorBar_get_help_text(const FXColorBar* self)
  {
    return ext_get_help_text(self);
  }
  const char* FXColorBar_get_tip_text(const FXColorBar* self)
  {
    return ext_get_tip_text(self);
  }
  void FXColorBar_set_help_text(FXColorBar* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FXColorBar_set_tip_text(FXColorBar* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FX4Splitter.h
  FX4Splitter* FX4Splitter_new(FXComposite* prt)
  {
    return make_widget<FX4Splitter, FXComposite>(prt);
  }
  int FX4Splitter_get_h_split(const FX4Splitter* self)
  {
    return self->getHSplit();
  }
  int FX4Splitter_get_v_split(const FX4Splitter* self)
  {
    return self->getVSplit();
  }
  void FX4Splitter_set_h_split(FX4Splitter* self, int split)
  {
    self->setHSplit(split);
  }
  void FX4Splitter_set_v_split(FX4Splitter* self, int split)
  {
    self->setVSplit(split);
  }
  void FX4Splitter_set_style(FX4Splitter* self, unsigned style)
  {
    self->setSplitterStyle(style);
  }
  int FX4Splitter_get_bar_size(const FX4Splitter* self)
  {
    return self->getBarSize();
  }
  void FX4Splitter_set_bar_size(FX4Splitter* self, int size)
  {
    self->setBarSize(size);
  }

  //~ FX7Segment.h
  FX7Segment* FX7Segment_new(FXComposite* prt, const char* text)
  {
    return make_widget<FX7Segment, FXComposite>(prt, text);
  }
  void FX7Segment_set_justify(FX7Segment* self, unsigned justify)
  {
    self->setJustify(justify);
  }
  unsigned FX7Segment_get_justify(const FX7Segment* self)
  {
    return self->getJustify();
  }
  const char* FX7Segment_get_help_text(const FX7Segment* self)
  {
    return ext_get_help_text(self);
  }
  const char* FX7Segment_get_tip_text(const FX7Segment* self)
  {
    return ext_get_tip_text(self);
  }
  void FX7Segment_set_help_text(FX7Segment* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FX7Segment_set_tip_text(FX7Segment* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FXDCPrint.h
  FXDCPrint* FXDCPrint_new(FXApp* app)
  {
    return make_widget<FXDCPrint, FXApp>(app);
  }
  void FXDCPrint_free(FXDCPrint* self)
  {
    delete self;
  }

  //~ FXColorDialog.h
  FXColorDialog* FXColorDialog_new(FXWindow* owner, const char* title)
  {
    return make_widget<FXColorDialog, FXWindow>(owner, title);
  }
  unsigned FXColorDialog_execute(FXColorDialog* self)
  {
    return self ? self->execute() : 0;
  }
  void FXColorDialog_set_rgba(FXColorDialog* self, unsigned color)
  {
    if (self) {
      self->setRGBA(color);
    }
  }
  unsigned FXColorDialog_get_rgba(const FXColorDialog* self)
  {
    return self ? self->getRGBA() : 0;
  }

  //~ FXTopWindow.h
  // NOTE: FXTopWindow has no _new of its own (it's the common base of
  // FXMainWindow/FXDialogBox/FXWizard) and this wrapper's opaque types
  // don't model that inheritance, so a caller holding an FXMainWindow*
  // or FXDialogBox* has no direct way to obtain the FXTopWindow* these
  // take. Implemented to satisfy the link, but treat as needing either
  // a cast helper or a per-subclass overload before real use.
  void FXTopWindow_set_hspacing(FXTopWindow* self, int hspacing)
  {
    self->setHSpacing(hspacing);
  }
  void FXTopWindow_set_vspacing(FXTopWindow* self, int vspacing)
  {
    self->setVSpacing(vspacing);
  }
  void FXTopWindow_set_pad_bottom(FXTopWindow* self, int pad)
  {
    self->setPadBottom(pad);
  }
  void FXTopWindow_set_pad_left(FXTopWindow* self, int pad)
  {
    self->setPadLeft(pad);
  }
  void FXTopWindow_set_pad_right(FXTopWindow* self, int pad)
  {
    self->setPadRight(pad);
  }
  void FXTopWindow_set_pad_top(FXTopWindow* self, int pad)
  {
    self->setPadTop(pad);
  }
  void FXTopWindow_set_icon(FXTopWindow* self, FXIcon* icon)
  {
    if (self) {
      self->setIcon(icon);
    }
  }
  void FXTopWindow_set_mini_icon(FXTopWindow* self, FXIcon* icon)
  {
    if (self) {
      self->setMiniIcon(icon);
    }
  }

  //~ FXDialogBox.h
  FXDialogBox* FXDialogBox_new(FXWindow* owner, const char* title)
  {
    return make_widget<FXDialogBox, FXWindow>(owner, title);
  }
  void FXDialogBox_show(FXDialogBox* self)
  {
    self->show();
  }
  void FXDialogBox_hide(FXDialogBox* self)
  {
    self->hide();
  }
  unsigned char FXDialogBox_shown(const FXDialogBox* self)
  {
    return self->shown();
  }
  unsigned FXDialogBox_execute(FXDialogBox* self)
  {
    return self ? self->execute() : 0;
  }
  unsigned FXDialogBox_execute_placed(FXDialogBox* self)
  {
    return self ? self->execute(PLACEMENT_DEFAULT) : 0;
  }
  void FXDialogBox_accept(FXDialogBox* self)
  {
    if (self) {
      self->handle(self, FXSEL(SEL_COMMAND, FXDialogBox::ID_ACCEPT), nullptr);
    }
  }

  //~ FXReplaceDialog.h
  FXReplaceDialog* FXReplaceDialog_new(FXWindow* owner, const char* caption)
  {
    return make_widget<FXReplaceDialog, FXWindow>(owner, caption);
  }
  unsigned FXReplaceDialog_execute(FXReplaceDialog* self)
  {
    return self->execute();
  }
  const char* FXReplaceDialog_get_search_text(const FXReplaceDialog* self)
  {
    return string_result(self->getSearchText());
  }
  void FXReplaceDialog_set_search_text(FXReplaceDialog* self, const char* text)
  {
    self->setSearchText(text);
  }
  const char* FXReplaceDialog_get_replace_text(const FXReplaceDialog* self)
  {
    return string_result(self->getReplaceText());
  }
  void FXReplaceDialog_set_replace_text(FXReplaceDialog* self,
                                        const char* text)
  {
    self->setReplaceText(text);
  }
  unsigned FXReplaceDialog_get_search_mode(const FXReplaceDialog* self)
  {
    return self->getSearchMode();
  }
  void FXReplaceDialog_set_search_mode(FXReplaceDialog* self, unsigned mode)
  {
    self->setSearchMode(mode);
  }

  //~ FXSearchDialog.h
  FXSearchDialog* FXSearchDialog_new(FXWindow* owner, const char* caption)
  {
    return make_widget<FXSearchDialog, FXWindow>(owner, caption);
  }
  unsigned FXSearchDialog_execute(FXSearchDialog* self)
  {
    return self->execute();
  }
  const char* FXSearchDialog_get_search_text(const FXSearchDialog* self)
  {
    return string_result(self->getSearchText());
  }
  void FXSearchDialog_set_search_text(FXSearchDialog* self, const char* text)
  {
    self->setSearchText(text);
  }
  unsigned FXSearchDialog_get_search_mode(const FXSearchDialog* self)
  {
    return self->getSearchMode();
  }
  void FXSearchDialog_set_search_mode(FXSearchDialog* self, unsigned mode)
  {
    self->setSearchMode(mode);
  }

  //~ FXFileDialog.h
  FXFileDialog* FXFileDialog_new(FXWindow* owner, const char* title)
  {
    return make_widget<FXFileDialog, FXWindow>(owner, title);
  }
  const char* FXFileDialog_get_open_filename(FXWindow* owner,
                                             const char* caption,
                                             const char* path,
                                             const char* patterns,
                                             int initial)
  {
    return string_result(
      FXFileDialog::getOpenFilename(owner, caption, path, patterns, initial));
  }
  const char* FXFileDialog_get_save_filename(FXWindow* owner,
                                             const char* caption,
                                             const char* path,
                                             const char* patterns,
                                             int initial)
  {
    return string_result(
      FXFileDialog::getSaveFilename(owner, caption, path, patterns, initial));
  }
  void FXFileDialog_set_directory(FXFileDialog* self, const char* directory)
  {
    self->setDirectory(directory);
  }
  const char* FXFileDialog_get_directory(const FXFileDialog* self)
  {
    return string_result(self->getDirectory());
  }
  void FXFileDialog_set_filename(FXFileDialog* self, const char* filename)
  {
    self->setFilename(filename);
  }
  const char* FXFileDialog_get_filename(const FXFileDialog* self)
  {
    return string_result(self->getFilename());
  }
  void FXFileDialog_set_pattern(FXFileDialog* self, const char* pattern)
  {
    self->setPattern(pattern);
  }
  const char* FXFileDialog_get_pattern(const FXFileDialog* self)
  {
    return string_result(self->getPattern());
  }

  //~ FXRecentFiles.h
  FXRecentFiles* FXRecentFiles_new(FXApp* app)
  {
    return make_widget<FXRecentFiles, FXApp>(app);
  }
  FXApp* FXRecentFiles_get_app(const FXRecentFiles* self)
  {
    return self ? self->getApp() : nullptr;
  }
  int FXRecentFiles_get_max_files(const FXRecentFiles* self)
  {
    return self->getMaxFiles();
  }
  void FXRecentFiles_set_max_files(FXRecentFiles* self, int mx)
  {
    self->setMaxFiles(mx);
  }
  const char* FXRecentFiles_get_file(const FXRecentFiles* self, int index)
  {
    return string_result(self->getFile(index));
  }
  void FXRecentFiles_set_file(FXRecentFiles* self,
                              int index,
                              const char* filename)
  {
    self->setFile(index, filename);
  }
  void FXRecentFiles_append_file(FXRecentFiles* self, const char* filename)
  {
    self->appendFile(filename);
  }
  void FXRecentFiles_remove_file(FXRecentFiles* self, const char* filename)
  {
    self->removeFile(filename);
  }
  void FXRecentFiles_clear(FXRecentFiles* self)
  {
    self->clear();
  }

  // ============================================================================
  // INPUT WIDGETS - BUTTONS
  // ============================================================================
  //~ FXButton.h
  FXButton* FXButton_new(FXComposite* prt, const char* title)
  {
    return make_widget<FXButton, FXComposite>(prt, title);
  }
  void FXButton_set_state(FXButton* self, unsigned state)
  {
    self->setState(state);
  }
  unsigned FXButton_get_state(const FXButton* self)
  {
    return self->getState();
  }
  void FXButton_set_style(FXButton* self, unsigned style)
  {
    self->setButtonStyle(style);
  }
  unsigned FXButton_get_style(const FXButton* self)
  {
    return self->getButtonStyle();
  }
  const char* FXButton_get_text(const FXButton* self)
  {
    return ext_get_text(self);
  }
  void FXButton_set_text(FXButton* self, const char* text)
  {
    ext_set_text(self, text);
  }
  void FXButton_set_text_color(FXButton* self, unsigned color)
  {
    ext_set_text_color(self, color);
  }
  void FXButton_set_font(FXButton* self, const char* family, int size)
  {
    ext_set_font(self, family, size);
  }
  const char* FXButton_get_help_text(const FXButton* self)
  {
    return ext_get_help_text(self);
  }
  const char* FXButton_get_tip_text(const FXButton* self)
  {
    return ext_get_tip_text(self);
  }
  void FXButton_set_help_text(FXButton* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FXButton_set_tip_text(FXButton* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FXCheckButton.h
  FXCheckButton* FXCheckButton_new(FXComposite* prt, const char* title)
  {
    return make_widget<FXCheckButton, FXComposite>(prt, title);
  }
  unsigned char FXCheckButton_get_check(const FXCheckButton* self)
  {
    return self->getCheck();
  }
  void FXCheckButton_set_check(FXCheckButton* self, unsigned char check)
  {
    self->setCheck(check);
  }

  //~ FXRadioButton.h
  FXRadioButton* FXRadioButton_new(FXComposite* prt, const char* title)
  {
    return make_widget<FXRadioButton, FXComposite>(prt, title);
  }
  unsigned char FXRadioButton_get_check(const FXRadioButton* self)
  {
    return self->getCheck();
  }
  void FXRadioButton_set_check(FXRadioButton* self, unsigned char check)
  {
    self->setCheck(check);
  }
  const char* FXRadioButton_get_text(const FXRadioButton* self)
  {
    return ext_get_text(self);
  }
  void FXRadioButton_set_text(FXRadioButton* self, const char* text)
  {
    ext_set_text(self, text);
  }
  void FXRadioButton_set_text_color(FXRadioButton* self, unsigned color)
  {
    ext_set_text_color(self, color);
  }
  void FXRadioButton_set_font(FXRadioButton* self, const char* family, int size)
  {
    ext_set_font(self, family, size);
  }

  //~ FXToggleButton.h
  FXToggleButton* FXToggleButton_new(FXComposite* prt,
                                     const char* text1,
                                     const char* text2)
  {
    return make_widget<FXToggleButton, FXComposite>(prt, text1, text2);
  }
  unsigned FXToggleButton_get_state(const FXToggleButton* self)
  {
    return self->getState();
  }
  void FXToggleButton_set_state(FXToggleButton* self, unsigned state)
  {
    self->setState(state);
  }

  //~ FXText.h
  FXText* FXText_new(FXComposite* prt)
  {
    return make_widget<FXText, FXComposite>(prt);
  }
  void FXText_set_editable(FXText* self, unsigned char editable)
  {
    self->setEditable(editable != 0);
  }
  unsigned char FXText_is_editable(const FXText* self)
  {
    return self->isEditable();
  }
  const char* FXText_get_text(const FXText* self)
  {
    return ext_get_text(self);
  }
  void FXText_set_text(FXText* self, const char* text)
  {
    ext_set_text(self, text);
  }
  void FXText_set_text_color(FXText* self, unsigned color)
  {
    ext_set_text_color(self, color);
  }
  void FXText_set_font(FXText* self, const char* family, int size)
  {
    ext_set_font(self, family, size);
  }
  int FXText_length(const FXText* self)
  {
    return self ? self->getLength() : 0;
  }
  int FXText_cursor_pos(const FXText* self)
  {
    return self ? self->getCursorPos() : 0;
  }
  int FXText_cursor_row(const FXText* self)
  {
    return self ? self->getCursorRow() : 0;
  }
  int FXText_cursor_column(const FXText* self)
  {
    return self ? self->getCursorColumn() : 0;
  }
  void FXText_set_cursor_pos(FXText* self, int position)
  {
    if (self) {
      self->setCursorPos(position);
    }
  }
  void FXText_make_position_visible(FXText* self, int position)
  {
    if (self) {
      self->makePositionVisible(position);
    }
  }
  unsigned char FXText_is_modified(const FXText* self)
  {
    return self && self->isModified();
  }
  void FXText_set_modified(FXText* self, unsigned char modified)
  {
    if (self) {
      self->setModified(modified != 0);
    }
  }
  void FXText_set_tab_columns(FXText* self, int columns)
  {
    if (self) {
      self->setTabColumns(columns);
    }
  }
  void FXText_set_show_active(FXText* self, unsigned char show)
  {
    if (self) {
      FXuint style = self->getTextStyle();
      if (show) {
        style |= TEXT_SHOWACTIVE;
      } else {
        style &= ~TEXT_SHOWACTIVE;
      }
      self->setTextStyle(style);
    }
  }
  unsigned FXText_get_style(const FXText* self)
  {
    return self ? self->getTextStyle() : 0;
  }
  void FXText_set_style(FXText* self, unsigned style)
  {
    if (self) {
      self->setTextStyle(style);
    }
  }
  int FXText_find_text(FXText* self,
                       const char* string,
                       int start,
                       unsigned flags,
                       int* beg,
                       int* end)
  {
    if (!self || !string) {
      return 0;
    }
    FXint found_beg = 0;
    FXint found_end = 0;
    if (!self->findText(string, &found_beg, &found_end, start, flags)) {
      return 0;
    }
    if (beg) {
      *beg = found_beg;
    }
    if (end) {
      *end = found_end;
    }
    return 1;
  }
  void FXText_set_selection(FXText* self, int pos, int len)
  {
    if (self) {
      self->setSelection(pos, len);
    }
  }
  static void text_command(FXText* self, int id)
  {
    if (self) {
      self->handle(self, FXSEL(SEL_COMMAND, id), nullptr);
    }
  }
  void FXText_cut(FXText* self)
  {
    text_command(self, FXText::ID_CUT_SEL);
  }
  void FXText_copy(FXText* self)
  {
    text_command(self, FXText::ID_COPY_SEL);
  }
  void FXText_paste(FXText* self)
  {
    text_command(self, FXText::ID_PASTE_SEL);
  }
  void FXText_delete_selection(FXText* self)
  {
    text_command(self, FXText::ID_DELETE_SEL);
  }

  //~ FXTextField.h
  FXTextField* FXTextField_new(FXComposite* prt)
  {
    return make_widget<FXTextField, FXComposite>(prt, 8);
  }
  FXTextField* FXTextField_new_cursor(FXComposite* prt, FXText* text, unsigned char column)
  {
    return make_widget<FXTextField, FXComposite>(
        prt,
        7,
        text,
        column ? FXText::ID_CURSOR_COLUMN : FXText::ID_CURSOR_ROW,
        TEXTFIELD_READONLY | FRAME_SUNKEN | JUSTIFY_RIGHT | LAYOUT_RIGHT | LAYOUT_CENTER_Y,
        0,
        0,
        0,
        0,
        2,
        2,
        1,
        1);
  }
  void FXTextField_set_num_columns(FXTextField* self, int columns)
  {
    self->setNumColumns(columns);
  }
  void FXTextField_set_editable(FXTextField* self, unsigned char val)
  {
    self->setEditable(val != 0);
  }
  unsigned char FXTextField_is_editable(const FXTextField* self)
  {
    return self->isEditable();
  }
  unsigned FXTextField_get_justify(const FXTextField* self)
  {
    return self->getJustify();
  }
  void FXTextField_set_justify(FXTextField* self, unsigned justify)
  {
    self->setJustify(justify);
  }
  const char* FXTextField_get_text(const FXTextField* self)
  {
    return ext_get_text(self);
  }
  void FXTextField_set_text(FXTextField* self, const char* text)
  {
    ext_set_text(self, text);
  }
  void FXTextField_set_text_color(FXTextField* self, unsigned color)
  {
    ext_set_text_color(self, color);
  }
  void FXTextField_set_font(FXTextField* self, const char* family, int size)
  {
    ext_set_font(self, family, size);
  }

  //~ FXSlider.h
  FXSlider* FXSlider_new(FXComposite* parent)
  {
    return make_widget<FXSlider, FXComposite>(parent);
  }
  int FXSlider_get_value(const FXSlider* self)
  {
    return ext_get_value<FXSlider, int>(self);
  }
  void FXSlider_get_range(const FXSlider* self, int* lo, int* hi)
  {
    ext_get_range<FXSlider, int>(self, lo, hi);
  }
  void FXSlider_set_value(FXSlider* self, int value)
  {
    ext_set_value<FXSlider, int>(self, value);
  }
  void FXSlider_set_range(FXSlider* self, int lo, int hi)
  {
    ext_set_range<FXSlider, int>(self, lo, hi);
  }

  //~ FXRealSlider.h
  FXRealSlider* FXRealSlider_new(FXComposite* parent)
  {
    return make_widget<FXRealSlider, FXComposite>(parent);
  }
  double FXRealSlider_get_value(const FXRealSlider* self)
  {
    return ext_get_value<FXRealSlider, double>(self);
  }
  void FXRealSlider_get_range(const FXRealSlider* self, double* lo, double* hi)
  {
    ext_get_range<FXRealSlider, double>(self, lo, hi);
  }
  void FXRealSlider_set_value(FXRealSlider* self, double value)
  {
    ext_set_value<FXRealSlider, double>(self, value);
  }
  void FXRealSlider_set_range(FXRealSlider* self, double lo, double hi)
  {
    ext_set_range<FXRealSlider, double>(self, lo, hi);
  }

  //~ FXRealSpinner.h
  FXRealSpinner* FXRealSpinner_new(FXComposite* parent)
  {
    return make_widget<FXRealSpinner, FXComposite>(parent, 6);
  }
  double FXRealSpinner_get_value(const FXRealSpinner* self)
  {
    return ext_get_value<FXRealSpinner, double>(self);
  }
  void FXRealSpinner_get_range(const FXRealSpinner* self, double* lo, double* hi)
  {
    ext_get_range<FXRealSpinner, double>(self, lo, hi);
  }
  void FXRealSpinner_set_value(FXRealSpinner* self, double value)
  {
    ext_set_value<FXRealSpinner, double>(self, value);
  }
  void FXRealSpinner_set_range(FXRealSpinner* self, double lo, double hi)
  {
    ext_set_range<FXRealSpinner, double>(self, lo, hi);
  }

  //~ FXSpinner.h
  FXSpinner* FXSpinner_new(FXComposite* parent)
  {
    return make_widget<FXSpinner, FXComposite>(parent, 6);
  }
  void FXSpinner_decrement(FXSpinner* self)
  {
    self->decrement();
  }
  int FXSpinner_get_value(const FXSpinner* self)
  {
    return ext_get_value<FXSpinner, int>(self);
  }
  void FXSpinner_get_range(const FXSpinner* self, int* lo, int* hi)
  {
    ext_get_range<FXSpinner, int>(self, lo, hi);
  }
  void FXSpinner_set_value(FXSpinner* self, int value)
  {
    ext_set_value<FXSpinner, int>(self, value);
  }
  void FXSpinner_set_range(FXSpinner* self, int lo, int hi)
  {
    ext_set_range<FXSpinner, int>(self, lo, hi);
  }

  //~ FXProgressBar.h
  FXProgressBar* FXProgressBar_new(FXComposite* prt)
  {
    return make_widget<FXProgressBar, FXComposite>(prt);
  }
  void FXProgressBar_set_progress(FXProgressBar* self, unsigned value)
  {
    self->setProgress(value);
  }
  unsigned FXProgressBar_get_progress(const FXProgressBar* self)
  {
    return self->getProgress();
  }
  void FXProgressBar_set_total(FXProgressBar* self, unsigned value)
  {
    self->setTotal(value);
  }
  unsigned FXProgressBar_get_total(const FXProgressBar* self)
  {
    return self->getTotal();
  }
  void FXProgressBar_increment(FXProgressBar* self, unsigned value)
  {
    self->increment(value);
  }
  void FXProgressBar_show_number(FXProgressBar* self)
  {
    self->showNumber();
  }
  void FXProgressBar_hide_number(FXProgressBar* self)
  {
    self->hideNumber();
  }
  void FXProgressBar_set_bar_size(FXProgressBar* self, int size)
  {
    self->setBarSize(size);
  }
  int FXProgressBar_get_bar_size(const FXProgressBar* self)
  {
    return self->getBarSize();
  }

  //~ FXProgressDialog.h
  FXProgressDialog* FXProgressDialog_new(FXWindow* owner,
                                         const char* caption,
                                         const char* label)
  {
    return make_widget<FXProgressDialog, FXWindow>(owner, caption, label);
  }
  void FXProgressDialog_show(FXProgressDialog* self)
  {
    self->show();
  }
  void FXProgressDialog_hide(FXProgressDialog* self)
  {
    self->hide();
  }
  void FXProgressDialog_set_message(FXProgressDialog* self, const char* message)
  {
    self->setMessage(message);
  }
  void FXProgressDialog_set_bar_style(FXProgressDialog* self, unsigned style)
  {
    self->setBarStyle(style);
  }
  void FXProgressDialog_set_progress(FXProgressDialog* self, unsigned value)
  {
    self->setProgress(value);
  }
  void FXProgressDialog_set_total(FXProgressDialog* self, unsigned total)
  {
    self->setTotal(total);
  }
  void FXProgressDialog_increment(FXProgressDialog* self, unsigned value)
  {
    self->increment(value);
  }
  unsigned char FXProgressDialog_is_cancelled(const FXProgressDialog* self)
  {
    return self->isCancelled();
  }
  void FXProgressDialog_set_cancelled(FXProgressDialog* self,
                                      unsigned char cancelled)
  {
    self->setCancelled(cancelled);
  }

  // ============================================================================
  // LAYOUT WIDGETS
  // ============================================================================
  //~ FXPacker.h
  FXPacker* FXPacker_new(FXComposite* prt)
  {
    return make_widget<FXPacker, FXComposite>(prt);
  }
  void FXPacker_set_hspacing(FXPacker* self, int val)
  {
    self->setHSpacing(val);
  }
  void FXPacker_set_vspacing(FXPacker* self, int val)
  {
    self->setVSpacing(val);
  }
  void FXPacker_set_pad_bottom(FXPacker* self, int pad)
  {
    self->setPadBottom(pad);
  }
  void FXPacker_set_pad_left(FXPacker* self, int pad)
  {
    self->setPadLeft(pad);
  }
  void FXPacker_set_pad_right(FXPacker* self, int pad)
  {
    self->setPadRight(pad);
  }
  void FXPacker_set_pad_top(FXPacker* self, int pad)
  {
    self->setPadTop(pad);
  }
  void FXPacker_set_frame_style(FXPacker* self, unsigned style)
  {
    self->setFrameStyle(style);
  }
  void FXPacker_set_uniform_width(FXPacker* self, unsigned char uniform)
  {
    FXuint hints = self->getPackingHints();
    if (uniform)
      hints |= PACK_UNIFORM_WIDTH;
    else
      hints &= ~PACK_UNIFORM_WIDTH;
    self->setPackingHints(hints);
  }
  void FXPacker_set_uniform_height(FXPacker* self, unsigned char uniform)
  {
    FXuint hints = self->getPackingHints();
    if (uniform)
      hints |= PACK_UNIFORM_HEIGHT;
    else
      hints &= ~PACK_UNIFORM_HEIGHT;
    self->setPackingHints(hints);
  }

  //~ FXMatrix.h
  FXMatrix* FXMatrix_new(FXComposite* prt, int rows, unsigned opts)
  {
    return make_widget<FXMatrix, FXComposite>(prt, rows, opts);
  }
  void FXMatrix_set_matrix_style(FXMatrix* self, unsigned style)
  {
    self->setMatrixStyle(style);
  }
  void FXMatrix_set_num_rows(FXMatrix* self, int rows)
  {
    self->setNumRows(rows);
  }
  void FXMatrix_set_num_columns(FXMatrix* self, int cols)
  {
    self->setNumColumns(cols);
  }
  unsigned FXMatrix_get_matrix_style(const FXMatrix* self)
  {
    return self->getMatrixStyle();
  }
  int FXMatrix_get_num_rows(const FXMatrix* self)
  {
    return self->getNumRows();
  }
  int FXMatrix_get_num_columns(const FXMatrix* self)
  {
    return self->getNumColumns();
  }

  //~ FXHeader.h
  FXHeader* FXHeader_new(FXComposite* prt)
  {
    return make_widget<FXHeader, FXComposite>(prt);
  }

  //~ FXRuler.h
  FXRuler* FXRuler_new(FXComposite* prt, unsigned orientation)
  {
    return make_widget<FXRuler, FXComposite>(prt, nullptr, 0, orientation);
  }

  //~ FXSpring.h
  FXSpring* FXSpring_new(FXComposite* prt)
  {
    return make_widget<FXSpring, FXComposite>(prt);
  }

  //~ FXSeparator.h
  FXSeparator* FXSeparator_new(FXComposite* prt)
  {
    return make_widget<FXSeparator, FXComposite>(prt);
  }
  void FXSeparator_set_style(FXSeparator* self, unsigned style)
  {
    self->setSeparatorStyle(style);
  }
  unsigned FXSeparator_get_style(const FXSeparator* self)
  {
    return self->getSeparatorStyle();
  }
  FXHorizontalSeparator* FXHorizontalSeparator_new(FXComposite* prt)
  {
    return make_widget<FXHorizontalSeparator, FXComposite>(prt);
  }
  FXVerticalSeparator* FXVerticalSeparator_new(FXComposite* prt)
  {
    return make_widget<FXVerticalSeparator, FXComposite>(prt);
  }

  //~ FXSplitter.h
  FXSplitter* FXSplitter_new(FXComposite* prt, unsigned opts)
  {
    return make_widget<FXSplitter, FXComposite>(prt, opts);
  }
  int FXSplitter_get_split(const FXSplitter* self, int index)
  {
    return self->getSplit(index);
  }
  void FXSplitter_set_split(FXSplitter* self, int index, int size)
  {
    self->setSplit(index, size);
  }
  void FXSplitter_set_splitter_style(FXSplitter* self, unsigned style)
  {
    self->setSplitterStyle(style);
  }
  // Compatibility wrapper: public C API expects get/set style names
  void FXSplitter_set_style(FXSplitter* self, unsigned style)
  {
    self->setSplitterStyle(style);
  }
  unsigned FXSplitter_get_style(const FXSplitter* self)
  {
    return self->getSplitterStyle();
  }
  unsigned FXSplitter_get_splitter_style(const FXSplitter* self)
  {
    return self->getSplitterStyle();
  }
  void FXSplitter_set_bar_size(FXSplitter* self, int size)
  {
    self->setBarSize(size);
  }
  int FXSplitter_get_bar_size(const FXSplitter* self)
  {
    return self->getBarSize();
  }

  // ============================================================================
  // DOCKING WIDGETS
  // ============================================================================
  //~ FXDockBar.h
  FXDockBar* FXDockBar_new(FXComposite* prt)
  {
    return make_widget<FXDockBar, FXComposite>(
      prt, LAYOUT_TOP | LAYOUT_LEFT | LAYOUT_FILL_X);
  }

  //~ FXDockSite.h
  FXDockSite* FXDockSite_new(FXComposite* prt)
  {
    return make_widget<FXDockSite, FXComposite>(prt);
  }

  //~ FXDockTitle.h
  FXDockTitle* FXDockTitle_new(FXDockBar* bar, const char* title)
  {
    return make_tracked<FXDockTitle>(bar, bar, title);
  }
  void FXDockTitle_set_justify(FXDockTitle* self, unsigned justify)
  {
    self->setJustify(justify);
  }
  unsigned FXDockTitle_get_justify(const FXDockTitle* self)
  {
    return self->getJustify();
  }

  //~ FXGroupBox.h
  FXGroupBox* FXGroupBox_new(FXComposite* prt, const char* title)
  {
    return make_widget<FXGroupBox, FXComposite>(prt, title);
  }
  void FXGroupBox_set_style(FXGroupBox* self, unsigned style)
  {
    self->setGroupBoxStyle(style);
  }
  unsigned FXGroupBox_get_style(const FXGroupBox* self)
  {
    return self->getGroupBoxStyle();
  }
  void FXGroupBox_set_text(FXGroupBox* self, const char* text)
  {
    self->setText(text);
  }

  //~ FXVerticalFrame.h
  FXVerticalFrame* FXVerticalFrame_new(FXComposite* prt)
  {
    return make_widget<FXVerticalFrame, FXComposite>(prt);
  }

  //~ FXHorizontalFrame.h
  FXHorizontalFrame* FXHorizontalFrame_new(FXComposite* prt)
  {
    return make_widget<FXHorizontalFrame, FXComposite>(prt);
  }

  //~ FXSwitcher.h
  FXSwitcher* FXSwitcher_new(FXComposite* prt)
  {
    return make_widget<FXSwitcher, FXComposite>(prt);
  }

  void FXSwitcher_set_current(FXSwitcher* self, int index)
  {
    self->setCurrent(index);
  }

  //~ FXShutter.h
  FXShutter* FXShutter_new(FXComposite* prt)
  {
    return make_widget<FXShutter, FXComposite>(prt);
  }
  int FXShutter_get_current(const FXShutter* self)
  {
    return self->getCurrent();
  }
  void FXShutter_set_current(FXShutter* self, int panel)
  {
    self->setCurrent(panel);
  }

  //~ FXShutterItem.h
  FXShutterItem* FXShutterItem_new(FXShutter* prt, const char* text)
  {
    return make_widget<FXShutterItem, FXShutter>(prt, text);
  }
  FXComposite* FXShutterItem_get_content(const FXShutterItem* self)
  {
    return self->getContent();
  }
  const char* FXShutterItem_get_help_text(const FXShutterItem* self)
  {
    return ext_get_help_text(self);
  }
  const char* FXShutterItem_get_tip_text(const FXShutterItem* self)
  {
    return ext_get_tip_text(self);
  }
  void FXShutterItem_set_help_text(FXShutterItem* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FXShutterItem_set_tip_text(FXShutterItem* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FXDCWindow.h
  FXDCWindow* FXDCWindow_new(FXDrawable* drawable)
  {
    return make_widget<FXDCWindow, FXDrawable>(drawable);
  }
  void FXDCWindow_free(FXDCWindow* self)
  {
    delete self;
  }
  void FXDCWindow_draw_arc(FXDCWindow* self, int x, int y, int w, int h, int ang1, int ang2)
  {
    self->drawArc(x, y, w, h, ang1, ang2);
  }
  void FXDCWindow_fill_arc(FXDCWindow* self, int x, int y, int w, int h, int ang1, int ang2)
  {
    self->fillArc(x, y, w, h, ang1, ang2);
  }
  void FXDCWindow_set_foreground(FXDCWindow* self, unsigned color)
  {
    self->setForeground(color);
  }
  void FXDCWindow_set_line_width(FXDCWindow* self, int width)
  {
    self->setLineWidth(width);
  }
  void FXDCWindow_draw_line(FXDCWindow* self, int x1, int y1, int x2, int y2)
  {
    self->drawLine(x1, y1, x2, y2);
  }
  void FXDCWindow_draw_point(FXDCWindow* self, int x, int y)
  {
    self->drawPoint(x, y);
  }
  void FXDCWindow_draw_rect(FXDCWindow* self, int x, int y, int w, int h)
  {
    self->drawRectangle(x, y, w, h);
  }
  void FXDCWindow_fill_rect(FXDCWindow* self, int x, int y, int w, int h)
  {
    self->fillRectangle(x, y, w, h);
  }

  //~ FXDCPrint.h
  void FXDCPrint_set_foreground(FXDCPrint* self, unsigned color)
  {
    self->setForeground(color);
  }
  void FXDCPrint_set_line_width(FXDCPrint* self, int width)
  {
    self->setLineWidth(width);
  }
  void FXDCPrint_draw_line(FXDCPrint* self, int x1, int y1, int x2, int y2)
  {
    self->drawLine(x1, y1, x2, y2);
  }
  void FXDCPrint_draw_point(FXDCPrint* self, int x, int y)
  {
    self->drawPoint(x, y);
  }
  void FXDCPrint_draw_rect(FXDCPrint* self, int x, int y, int w, int h)
  {
    self->drawRectangle(x, y, w, h);
  }
  void FXDCPrint_fill_rect(FXDCPrint* self, int x, int y, int w, int h)
  {
    self->fillRectangle(x, y, w, h);
  }

  //~ FXSplashWindow.h
  FXSplashWindow* FXSplashWindow_new(FXApp* app)
  {
    return make_widget<FXSplashWindow, FXApp>(app, nullptr);
  }

  //~ FXMainWindow.h
  FXMainWindow* FXMainWindow_new(FXApp* app,
                                 const char* title,
                                 int width,
                                 int height)
  {
    return make_widget<FXMainWindow, FXApp>(
      app, title, nullptr, nullptr, DECOR_ALL, 0, 0, width, height);
  }
  void FXMainWindow_show(FXMainWindow* self)
  {
    self->show(PLACEMENT_SCREEN);
  }

  //~ FXWizard.h
  FXWizard* FXWizard_new(FXWindow* owner, const char* title)
  {
    // FXWizard's real constructor requires an FXImage* (no default), which
    // this API's 2-arg signature doesn't expose. Passing nullptr gives a
    // wizard with no side image; extend the header if callers need one.
    return make_widget<FXWizard, FXWindow>(owner, title, nullptr);
  }

  //~ FXComboBox.h
  FXComboBox* FXComboBox_new(FXComposite* prt, int cols)
  {
    return make_widget<FXComboBox, FXComposite>(prt, cols);
  }
  void FXComboBox_append_item(FXComboBox* self, const char* text)
  {
    ext_append_item(self, text);
  }
  void FXComboBox_clear_items(FXComboBox* self)
  {
    ext_clear_items(self);
  }
  void FXComboBox_set_current_item(FXComboBox* self, int index)
  {
    ext_set_current_item(self, index);
  }
  void FXComboBox_set_num_visible(FXComboBox* self, int nvis)
  {
    ext_set_num_visible(self, nvis);
  }
  unsigned FXComboBox_get_justify(const FXComboBox* self)
  {
    return self->getJustify();
  }
  void FXComboBox_set_justify(FXComboBox* self, unsigned justify)
  {
    self->setJustify(justify);
  }
  unsigned char FXComboBox_is_editable(const FXComboBox* self)
  {
    return self->isEditable();
  }
  void FXComboBox_set_editable(FXComboBox* self, unsigned char editable)
  {
    self->setEditable(editable != 0);
  }
  const char* FXComboBox_get_item_text(const FXComboBox* self, int index)
  {
    return ext_get_item_text(self, index);
  }
  int FXComboBox_get_current_item(const FXComboBox* self)
  {
    return ext_get_current_item(self);
  }
  int FXComboBox_get_num_items(const FXComboBox* self)
  {
    return ext_get_num_items(self);
  }
  const char* FXComboBox_get_help_text(const FXComboBox* self)
  {
    return ext_get_help_text(self);
  }
  const char* FXComboBox_get_tip_text(const FXComboBox* self)
  {
    return ext_get_tip_text(self);
  }
  void FXComboBox_set_help_text(FXComboBox* self, const char* text)
  {
    ext_set_help_text(self, text);
  }
  void FXComboBox_set_tip_text(FXComboBox* self, const char* text)
  {
    ext_set_tip_text(self, text);
  }

  //~ FXList.h
  FXList* FXList_new(FXComposite* prt)
  {
    return make_widget<FXList, FXComposite>(prt);
  }
  void FXList_set_style(FXList* self, unsigned style)
  {
    self->setListStyle(style);
  }
  unsigned FXList_get_style(const FXList* self)
  {
    return self->getListStyle();
  }
  void FXList_append_item(FXList* self, const char* text)
  {
    ext_append_item(self, text);
  }
  void FXList_clear_items(FXList* self)
  {
    ext_clear_items(self);
  }
  void FXList_set_current_item(FXList* self, int index)
  {
    ext_set_current_item(self, index);
  }
  void FXList_set_num_visible(FXList* self, int nvis)
  {
    ext_set_num_visible(self, nvis);
  }
  const char* FXList_get_item_text(const FXList* self, int index)
  {
    return ext_get_item_text(self, index);
  }
  int FXList_get_current_item(const FXList* self)
  {
    return ext_get_current_item(self);
  }
  int FXList_get_num_items(const FXList* self)
  {
    return ext_get_num_items(self);
  }

  //~ FXIconList.h
  FXIconList* FXIconList_new(FXComposite* prt)
  {
    return make_widget<FXIconList, FXComposite>(prt);
  }
  int FXIconList_get_num_items(const FXIconList* self)
  {
    return self->getNumItems();
  }
  int FXIconList_get_current_item(const FXIconList* self)
  {
    return self->getCurrentItem();
  }
  void FXIconList_set_current_item(FXIconList* self, int index)
  {
    self->setCurrentItem(index);
  }
  const char* FXIconList_get_item_text(const FXIconList* self, int index)
  {
    return string_result(self->getItemText(index));
  }
  void FXIconList_set_item_text(FXIconList* self, int index, const char* text)
  {
    self->setItemText(index, text);
  }
  void FXIconList_append_item(FXIconList* self, const char* text)
  {
    self->appendItem(text);
  }
  void FXIconList_clear_items(FXIconList* self)
  {
    self->clearItems();
  }

  //~ FXColorList.h
  FXColorList* FXColorList_new(FXComposite* prt)
  {
    return make_widget<FXColorList, FXComposite>(prt);
  }
  const char* FXColorList_get_item_text(const FXColorList* self, int index)
  {
    return ext_get_item_text(self, index);
  }
  int FXColorList_get_num_items(const FXColorList* self)
  {
    return ext_get_num_items(self);
  }
  int FXColorList_get_current_item(const FXColorList* self)
  {
    return ext_get_current_item(self);
  }
  void FXColorList_append_item(FXColorList* self, const char* text)
  {
    ext_append_item(self, text);
  }
  void FXColorList_clear_items(FXColorList* self)
  {
    ext_clear_items(self);
  }
  void FXColorList_set_current_item(FXColorList* self, int index)
  {
    ext_set_current_item(self, index);
  }
  void FXColorList_set_num_visible(FXColorList* self, int nvis)
  {
    ext_set_num_visible(self, nvis);
  }
  unsigned FXColorList_get_style(const FXColorList* self)
  {
    return self->getListStyle();
  }
  void FXColorList_set_style(FXColorList* self, unsigned style)
  {
    self->setListStyle(style);
  }
  void FXColorList_append_item_with_color(FXColorList* self,
                                          const char* text,
                                          unsigned color)
  {
    self->appendItem(text, color);
  }
  void FXColorList_set_item_color(FXColorList* self, int index, unsigned color)
  {
    self->setItemColor(index, color);
  }
  unsigned FXColorList_get_item_color(const FXColorList* self, int index)
  {
    return self->getItemColor(index);
  }

  //~ FXListBox.h
  FXListBox* FXListBox_new(FXComposite* prt)
  {
    return make_widget<FXListBox, FXComposite>(prt);
  }
  void FXListBox_append_item(FXListBox* self, const char* text)
  {
    ext_append_item(self, text);
  }
  void FXListBox_clear_items(FXListBox* self)
  {
    ext_clear_items(self);
  }
  void FXListBox_set_current_item(FXListBox* self, int index)
  {
    ext_set_current_item(self, index);
  }
  void FXListBox_set_num_visible(FXListBox* self, int nvis)
  {
    ext_set_num_visible(self, nvis);
  }
  const char* FXListBox_get_item_text(const FXListBox* self, int index)
  {
    return ext_get_item_text(self, index);
  }
  int FXListBox_get_current_item(const FXListBox* self)
  {
    return ext_get_current_item(self);
  }
  int FXListBox_get_num_items(const FXListBox* self)
  {
    return ext_get_num_items(self);
  }

  //~ FXTreeList.h
  FXTreeList* FXTreeList_new(FXComposite* prt)
  {
    return make_widget<FXTreeList, FXComposite>(prt);
  }
  FXTreeItem* FXTreeList_append_item(FXTreeList* self,
                                     FXTreeItem* parent,
                                     const char* text)
  {
    auto* item = self->appendItem(parent, text);
    foxtk_registry::register_new(item, self);
    return item;
  }
  void FXTreeList_clear_items(FXTreeList* self)
  {
    foxtk_registry::invalidate_owned(self);
    self->clearItems();
  }

  //~ FXTable.h
  FXTable* FXTable_new(FXComposite* prt)
  {
    return make_widget<FXTable, FXComposite>(prt);
  }
  void FXTable_set_table_size(FXTable* self, int nr, int nc)
  {
    foxtk_registry::invalidate_owned(self);
    self->setTableSize(nr, nc);
  }
  void FXTable_set_item_text(FXTable* self, int r, int c, const char* text)
  {
    self->setItemText(r, c, text);
  }
  const char* FXTable_get_item_text(const FXTable* self, int r, int c)
  {
    return string_result(self->getItemText(r, c));
  }
  int FXTable_get_current_row(const FXTable* self)
  {
    return self->getCurrentRow();
  }
  int FXTable_get_current_column(const FXTable* self)
  {
    return self->getCurrentColumn();
  }
  void FXTable_set_row_text(FXTable* self, int index, const char* text)
  {
    self->setRowText(index, text ? text : "");
  }
  void FXTable_set_column_text(FXTable* self, int index, const char* text)
  {
    self->setColumnText(index, text ? text : "");
  }
  void FXTable_set_column_width(FXTable* self, int col, int width)
  {
    self->setColumnWidth(col, width);
  }
  void FXTable_set_row_header_width(FXTable* self, int width)
  {
    self->setRowHeaderWidth(width);
  }
  // NOTE: EXT_JUSTIFY(FXTable) is declared in the header, but FXTable has
  // no table-wide justify in the real FOX API — justification is a
  // per-cell property on FXTableItem, not the table itself. Left
  // unimplemented rather than mapping it to the wrong thing (e.g.
  // getTableStyle/setTableStyle, which is a different concept entirely).
  // Either drop EXT_JUSTIFY(FXTable) from the header, or replace it with
  // a per-cell FXTable_get/set_item_justify(self, r, c, justify) pair.

  // ============================================================================
  // DRAWING WIDGETS
  // ============================================================================
  //~ FXCanvas.h
  FXCanvas* FXCanvas_new(FXComposite* prt)
  {
    return make_widget<FXCanvas, FXComposite>(prt);
  }
  void FXCanvas_set_mouse_callback(FXCanvas* self, CbMouse cb, void* ctx,
                                   CbDrop drop)
  {
    if (!self) {
      if (drop)
        drop(ctx);
      return;
    }
    clear_wrapper_target(self);
    self->setTarget(as_raw<FXObject>(new CMouseTarget(cb, ctx, drop)));
  }

  //~ FXGLVisual.h
  FXGLVisual* FXGLVisual_new(FXApp* app)
  {
    return make_widget<FXGLVisual, FXApp>(app, 0);
  }

  // ============================================================================
  // OPENGL WIDGETS
  // ============================================================================
  //~ FXGLCanvas.h
  FXGLCanvas* FXGLCanvas_new(FXComposite* prt, FXGLVisual* visual)
  {
    return make_widget<FXGLCanvas, FXComposite>(prt, visual);
  }

  //~ FXGLViewer.h
  FXGLViewer* FXGLViewer_new(FXComposite* prt, FXGLVisual* visual)
  {
    return make_widget<FXGLViewer, FXComposite>(prt, visual);
  }

  //~ FXTabBar.h
  FXTabBar* FXTabBar_new(FXComposite* prt)
  {
    return make_widget<FXTabBar, FXComposite>(prt);
  }

  //~ FXTabBook.h
  FXTabBook* FXTabBook_new(FXComposite* prt)
  {
    return make_widget<FXTabBook, FXComposite>(prt);
  }
  void FXTabBook_set_current(FXTabBook* self, int index)
  {
    self->setCurrent(index);
  }
  int FXTabBook_get_current(const FXTabBook* self)
  {
    return self->getCurrent();
  }
  int FXTabBook_get_num_children(const FXTabBook* self)
  {
    return self->numChildren();
  }

  //~ FXTabItem.h
  FXTabItem* FXTabItem_new(FXTabBook* prt, const char* text)
  {
    return make_widget<FXTabItem, FXTabBook>(prt, text);
  }
  void FXTabItem_set_text(FXTabItem* self, const char* text)
  {
    self->setText(text);
  }
  const char* FXTabItem_get_text(const FXTabItem* self)
  {
    return string_result(self->getText());
  }

  //~ FXScrollBar.h
  FXScrollBar* FXScrollBar_new(FXComposite* prt)
  {
    return make_widget<FXScrollBar, FXComposite>(prt);
  }
  int FXScrollBar_get_position(const FXScrollBar* self)
  {
    return self->getPosition();
  }
  void FXScrollBar_set_position(FXScrollBar* self, int pos)
  {
    self->setPosition(pos);
  }
  void FXScrollBar_set_range(FXScrollBar* self, int hi)
  {
    self->setRange(hi);
  }

  //~ FXScrollCorner.h
  FXScrollCorner* FXScrollCorner_new(FXComposite* prt)
  {
    return make_widget<FXScrollCorner, FXComposite>(prt);
  }

  //~ FXScrollPane.h
  FXScrollPane* FXScrollPane_new(FXWindow* owner, int num_visible)
  {
    return make_widget<FXScrollPane, FXWindow>(owner, num_visible);
  }

  //~ FXScrollWindow.h
  FXScrollWindow* FXScrollWindow_new(FXComposite* prt,
                                     unsigned opts,
                                     int x,
                                     int y,
                                     int w,
                                     int h)
  {
    return make_widget<FXScrollWindow, FXComposite>(prt, opts, x, y, w, h);
  }
  int FXScrollWindow_get_x_position(const FXScrollWindow* self)
  {
    return self->getXPosition();
  }
  int FXScrollWindow_get_y_position(const FXScrollWindow* self)
  {
    return self->getYPosition();
  }
  void FXScrollWindow_set_position(FXScrollWindow* self, int x, int y)
  {
    self->setPosition(x, y);
  }
  unsigned FXScrollWindow_get_scroll_style(const FXScrollWindow* self)
  {
    return self->getScrollStyle();
  }
  void FXScrollWindow_set_scroll_style(FXScrollWindow* self, unsigned style)
  {
    self->setScrollStyle(style);
  }

  // ============================================================================
  // MENU WIDGETS
  // ============================================================================
  //~ FXMenuBar.h
  FXMenuBar* FXMenuBar_new(FXComposite* prt)
  {
    return make_widget<FXMenuBar, FXComposite>(prt, nullptr);
  }

  //~ FXMenuPane.h
  FXMenuPane* FXMenuPane_new(FXWindow* prt)
  {
    return make_widget<FXMenuPane, FXWindow>(prt);
  }
  void FXMenuPane_popup(FXMenuPane* self, FXWindow* owner, int x, int y)
  {
    if (self) {
      self->popup(owner, x, y);
    }
  }

  //~ FXPopup.h
  FXPopup* FXPopup_new(FXWindow* owner)
  {
    return make_widget<FXPopup, FXWindow>(owner);
  }

  //~ FXMenuButton.h
  FXMenuButton* FXMenuButton_new(FXComposite* prt,
                                 const char* title,
                                 FXPopup* pop)
  {
    auto wgt = make_widget<FXMenuButton, FXComposite>(prt, title);
    wgt->setMenu(pop);
    return wgt;
  }
  void FXMenuButton_set_icon(FXMenuButton* self, FXIcon* icon)
  {
    if (self) {
      self->setIcon(icon);
    }
  }
  void FXMenuButton_set_style(FXMenuButton* self, FXuint style)
  {
    self->setButtonStyle(style);
  }
  unsigned FXMenuButton_get_style(const FXMenuButton* self)
  {
    return self->getButtonStyle();
  }
  void FXMenuButton_set_popup_style(FXMenuButton* self, FXuint style)
  {
    self->setPopupStyle(style);
  }
  void FXMenuButton_set_attachment(FXMenuButton* self, FXuint attachment)
  {
    self->setAttachment(attachment);
  }

  //~ FXMenuTitle.h
  FXMenuTitle* FXMenuTitle_new(FXComposite* prt, const char* text, FXPopup* pop)
  {
    auto wgt = make_widget<FXMenuTitle, FXComposite>(prt, text);
    wgt->setMenu(pop);
    return wgt;
  }

  //~ FXMenuCaption.h
  FXMenuCaption* FXMenuCaption_new(FXComposite* prt, const char* text)
  {
    return make_widget<FXMenuCaption, FXComposite>(prt, text);
  }

  //~ FXMenuCascade.h
  FXMenuCascade* FXMenuCascade_new(FXComposite* prt, const char* text)
  {
    return make_widget<FXMenuCascade, FXComposite>(prt, text);
  }
  void FXMenuCascade_set_menu(FXMenuCascade* self, FXPopup* menu)
  {
    self->setMenu(menu);
  }

  //~ FXMenuRadio.h
  FXMenuRadio* FXMenuRadio_new(FXComposite* prt, const char* text)
  {
    return make_widget<FXMenuRadio, FXComposite>(prt, text);
  }
  unsigned char FXMenuRadio_get_check(const FXMenuRadio* self)
  {
    return self->getCheck();
  }
  void FXMenuRadio_set_check(FXMenuRadio* self, unsigned char check)
  {
    self->setCheck(check);
  }

  //~ FXMenuCheck.h
  FXMenuCheck* FXMenuCheck_new(FXComposite* prt, const char* text)
  {
    return make_widget<FXMenuCheck, FXComposite>(prt, text);
  }
  unsigned char FXMenuCheck_get_check(const FXMenuCheck* self)
  {
    return self->getCheck();
  }
  void FXMenuCheck_set_check(FXMenuCheck* self, unsigned char check)
  {
    self->setCheck(check);
  }

  //~ FXMenuSeparator.h
  FXMenuSeparator* FXMenuSeparator_new(FXComposite* prt)
  {
    return make_widget<FXMenuSeparator, FXComposite>(prt);
  }

  //~ FXMenuCommand.h
  FXMenuCommand* FXMenuCommand_new(FXComposite* prt, const char* text)
  {
    return make_widget<FXMenuCommand, FXComposite>(prt, text);
  }
  void FXMenuCommand_set_icon(FXMenuCommand* self, FXIcon* icon)
  {
    if (self) {
      self->setIcon(icon);
    }
  }
  void FXMenuCommand_set_text(FXMenuCommand* self, const char* text)
  {
    if (self && text) {
      self->setText(text);
    }
  }
  void FXMenuCommand_set_accel_text(FXMenuCommand* self, const char* text)
  {
    self->setAccelText(text);
  }
  const char* FXMenuCommand_get_accel_text(const FXMenuCommand* self)
  {
    return string_result(self->getAccelText());
  }

  //~ FXStatusLine.h
  FXStatusLine* FXStatusLine_new(FXComposite* prt)
  {
    return make_widget<FXStatusLine, FXComposite>(prt);
  }
  const char* FXStatusLine_get_text(const FXStatusLine* self)
  {
    return string_result(self->getText());
  }
  void FXStatusLine_set_text(FXStatusLine* self, const char* text)
  {
    self->setText(text);
  }

  // ============================================================================
  // STATUS WIDGETS
  // ============================================================================
  //~ FXStatusBar.h
  FXStatusBar* FXStatusBar_new(FXComposite* prt)
  {
    return make_widget<FXStatusBar, FXComposite>(prt);
  }
  void FXStatusBar_set_text(FXStatusBar* self, const char* text)
  {
    if (auto status = self->getStatusLine())
      status->setText(text);
  }
  const char* FXStatusBar_get_text(const FXStatusBar* self)
  {
    if (auto status = self->getStatusLine())
      return string_result(status->getText());
    return "";
  }
  void FXStatusBar_set_text_color(FXStatusBar* self, unsigned color)
  {
    if (auto status = self->getStatusLine())
      status->setTextColor(color);
  }
  void FXStatusBar_set_font(FXStatusBar* self, const char* family, int size)
  {
    ext_set_font(self, family, size);
  }
  void FXStatusBar_set_help_text(FXStatusBar* self, const char* text)
  {
    if (auto status = self->getStatusLine())
      status->setNormalText(text);
  }
  const char* FXStatusBar_get_help_text(const FXStatusBar* self)
  {
    if (auto status = self->getStatusLine())
      return string_result(status->getNormalText());
    return "";
  }

  //~ FXOption.h
  FXOption* FXOption_new(FXComposite* prt, const char* text)
  {
    return make_widget<FXOption, FXComposite>(prt, text);
  }

  //~ FXOptionMenu.h
  FXOptionMenu* FXOptionMenu_new(FXComposite* prt)
  {
    return make_widget<FXOptionMenu, FXComposite>(prt);
  }

  // ============================================================================
  // TOOLBAR WIDGETS
  // ============================================================================
  //~ FXToolBar.h
  FXToolBar* FXToolBar_new(FXComposite* prt)
  {
    return make_widget<FXToolBar, FXComposite>(
      prt, LAYOUT_TOP | LAYOUT_LEFT | LAYOUT_FILL_X);
  }

  //~ FXToolBarShell.h
  FXToolBarShell* FXToolBarShell_new(FXWindow* owner)
  {
    return make_widget<FXToolBarShell, FXWindow>(owner);
  }
  void FXToolBarShell_show(FXToolBarShell* self)
  {
    self->show();
  }
  void FXToolBarShell_hide(FXToolBarShell* self)
  {
    self->hide();
  }

  //~ FXToolBarGrip.h
  FXToolBarGrip* FXToolBarGrip_new(FXToolBar* toolbar)
  {
    return make_tracked<FXToolBarGrip>(toolbar, toolbar);
  }

  //~ FXToolBarTab.h
  FXToolBarTab* FXToolBarTab_new(FXToolBar* toolbar)
  {
    return make_tracked<FXToolBarTab>(toolbar, toolbar);
  }

  //~ FXBitmap.h
  FXBitmap* FXBitmap_new(FXApp* app)
  {
    return make_widget<FXBitmap, FXApp>(app);
  }

  //~ FXBitmapFrame.h
  FXBitmapFrame* FXBitmapFrame_new(FXComposite* prt)
  {
    return make_widget<FXBitmapFrame, FXComposite>(prt, nullptr);
  }
  void FXBitmapFrame_set_justify(FXBitmapFrame* self, unsigned justify)
  {
    self->setJustify(justify);
  }
  unsigned FXBitmapFrame_get_justify(const FXBitmapFrame* self)
  {
    return self->getJustify();
  }

  //~ FXBitmapView.h
  FXBitmapView* FXBitmapView_new(FXComposite* prt)
  {
    return make_widget<FXBitmapView, FXComposite>(prt);
  }

  //~ FXImage.h
  FXImage* FXImage_new(FXApp* owner)
  {
    return make_widget<FXImage, FXApp>(owner);
  }

  //~ FXIcon.h
  FXIcon* FXIcon_new(FXApp* app)
  {
    return make_widget<FXIcon, FXApp>(app);
  }
  FXIcon* FXGIFIcon_new(FXApp* app, const unsigned char* pixels, unsigned size)
  {
    auto icon = make_tracked<FXGIFIcon>(app, app);
    if (pixels && size) {
      FXMemoryStream stream;
      stream.open(FXStreamLoad, size, const_cast<FXuchar*>(pixels));
      icon->loadPixels(stream);
      stream.close();
    }
    return icon;
  }
  FXIcon* FXBMPIcon_new(FXApp* app, const unsigned char* pixels, unsigned size)
  {
    auto icon = make_tracked<FXBMPIcon>(app, app);
    if (pixels && size) {
      FXMemoryStream stream;
      stream.open(FXStreamLoad, size, const_cast<FXuchar*>(pixels));
      icon->loadPixels(stream);
      stream.close();
    }
    return icon;
  }

  //~ FXImageFrame.h
  FXImageFrame* FXImageFrame_new(FXComposite* prt, FXImage* img)
  {
    return make_widget<FXImageFrame, FXComposite>(prt, img);
  }
  void FXImageFrame_set_justify(FXImageFrame* self, unsigned justify)
  {
    self->setJustify(justify);
  }
  unsigned FXImageFrame_get_justify(const FXImageFrame* self)
  {
    return self->getJustify();
  }
  void FXImageFrame_set_image(FXImageFrame* self, FXImage* img)
  {
    self->setImage(img);
  }
  FXImage* FXImageFrame_get_image(const FXImageFrame* self)
  {
    return self->getImage();
  }

  //~ FXImageView.h
  FXImageView* FXImageView_new(FXComposite* prt)
  {
    return make_widget<FXImageView, FXComposite>(prt);
  }
  void FXImageView_set_image(FXImageView* self, FXImage* img)
  {
    self->setImage(img);
  }
  FXImage* FXImageView_get_image(const FXImageView* self)
  {
    return self->getImage();
  }

  //~ FXFoldingList.h
  FXFoldingList* FXFoldingList_new(FXComposite* prt)
  {
    return make_widget<FXFoldingList, FXComposite>(prt);
  }

  //~ FXMDIChild.h
  FXMDIChild* FXMDIChild_new(FXMDIClient* client, const char* title)
  {
    return make_tracked<FXMDIChild>(client, client, title);
  }

  //~ FXMDIClient.h
  FXMDIClient* FXMDIClient_new(FXComposite* prt)
  {
    return make_widget<FXMDIClient, FXComposite>(prt);
  }

  //~ FXMDIDeleteButton.h
  FXMDIDeleteButton* FXMDIDeleteButton_new(FXComposite* prt)
  {
    return make_widget<FXMDIDeleteButton, FXComposite>(prt);
  }

  //~ FXMDIMaximizeButton.h
  FXMDIMaximizeButton* FXMDIMaximizeButton_new(FXComposite* prt)
  {
    return make_widget<FXMDIMaximizeButton, FXComposite>(prt);
  }

  //~ FXMDIMenu.h
  FXMDIMenu* FXMDIMenu_new(FXComposite* prt)
  {
    return make_widget<FXMDIMenu, FXComposite>(prt);
  }

  //~ FXMDIMinimizeButton.h
  FXMDIMinimizeButton* FXMDIMinimizeButton_new(FXComposite* prt)
  {
    return make_widget<FXMDIMinimizeButton, FXComposite>(prt);
  }

  //~ FXMDIRestoreButton.h
  FXMDIRestoreButton* FXMDIRestoreButton_new(FXComposite* prt)
  {
    return make_widget<FXMDIRestoreButton, FXComposite>(prt);
  }

  //~ FXMDIWindowButton.h
  FXMDIWindowButton* FXMDIWindowButton_new(FXComposite* prt, FXPopup* pup)
  {
    return make_widget<FXMDIWindowButton, FXComposite>(prt, pup);
  }

  //~ FXTableItem.h
  FXTableItem* FXTableItem_new(FXTable* tbl, const char* text)
  {
    return make_tracked<FXTableItem>(tbl, text, nullptr, tbl);
  }
  FXApp* FXTableItem_get_app(const FXTableItem* self)
  {
    if (!self) {
      return nullptr;
    }
    auto* object = const_cast<FXTableItem*>(self);
    auto it = foxtk_registry::registry().records.find(object);
    if (it == foxtk_registry::registry().records.end()) {
      return nullptr;
    }
    auto* owner = it->second.owner;
    auto generation = it->second.generation;
    if (!owner || !foxtk_registry::is_alive(object, generation)) {
      return nullptr;
    }
    if (auto* id = dynamic_cast<FXId*>(owner)) {
      return id->getApp();
    }
    return dynamic_cast<FXApp*>(owner);
  }
}
