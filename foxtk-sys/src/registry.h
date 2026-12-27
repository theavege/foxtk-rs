#ifndef FOXTK_REGISTRY_H
#define FOXTK_REGISTRY_H

#include <cstdint>
#include <memory>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <vector>

namespace foxtk_registry {

using Generation = std::uint64_t;

enum class Kind {
  Window,
  TreeItem,
  TableItem,
  Other,
};

struct Cookie {
  Generation generation;
};

struct Record {
  Generation generation = 0;
  Generation owner_generation = 0;
  Kind kind = Kind::Other;
  FXWindow* root = nullptr;
  FXObject* owner = nullptr;
  FXTreeList* tree = nullptr;
  FXTable* table = nullptr;
  Cookie* cookie = nullptr;
  bool attached = false;
  bool alive = true;
};

struct Registry {
  std::unordered_map<FXObject*, Record> records;
  std::vector<std::unique_ptr<Cookie>> cookies;
  std::unordered_map<FXWindow*, Generation> closing;
  std::unordered_map<FXWindow*, Generation> close_requested;
  std::unordered_map<FXWindow*, Generation> deferred;
  Generation next_generation = 1;
  unsigned callback_depth = 0;
};

inline Registry&
registry()
{
  static auto* instance = new Registry;
  return *instance;
}

inline Generation
allocate_generation()
{
  auto generation = registry().next_generation++;
  if (generation == 0)
    generation = registry().next_generation++;
  return generation;
}

inline Cookie*
allocate_cookie(Generation generation)
{
  auto cookie = std::make_unique<Cookie>(Cookie{ generation });
  auto* result = cookie.get();
  registry().cookies.push_back(std::move(cookie));
  return result;
}

inline bool
window_in_tree(FXWindow* root, FXWindow* needle)
{
  if (!root || !needle)
    return false;
  std::vector<FXWindow*> pending{ root };
  while (!pending.empty()) {
    auto* current = pending.back();
    pending.pop_back();
    if (current == needle)
      return true;
    for (auto* child = current->getFirst(); child; child = child->getNext())
      pending.push_back(child);
  }
  return false;
}

inline bool
tree_item_in_tree(FXTreeList* tree, FXTreeItem* needle)
{
  if (!tree || !needle)
    return false;
  std::vector<FXTreeItem*> pending;
  for (auto* item = tree->getFirstItem(); item; item = item->getNext())
    pending.push_back(item);
  while (!pending.empty()) {
    auto* current = pending.back();
    pending.pop_back();
    if (current == needle)
      return true;
    for (auto* child = current->getFirst(); child; child = child->getNext())
      pending.push_back(child);
  }
  return false;
}

inline bool
table_item_in_tree(FXTable* table, FXTableItem* needle)
{
  if (!table || !needle)
    return false;
  for (int row = 0; row < table->getNumRows(); ++row) {
    for (int col = 0; col < table->getNumColumns(); ++col) {
      if (table->getItem(row, col) == needle)
        return true;
    }
  }
  return false;
}

inline bool is_alive(FXObject* object, Generation generation);
inline Generation acquire(FXObject* object);
inline bool register_new(FXObject* object, FXObject* owner);

inline bool
owner_alive(const Record& record)
{
  return !record.owner
    || is_alive(record.owner, record.owner_generation);
}

inline bool
record_alive(Record& record, FXObject* object)
{
  if (!record.alive)
    return false;
  switch (record.kind) {
    case Kind::Window: {
      auto* window = static_cast<FXWindow*>(object);
      if (!window_in_tree(record.root, window))
        return false;
      return static_cast<FXId*>(object)->getUserData() == record.cookie;
    }
    case Kind::TreeItem: {
      auto* item = static_cast<FXTreeItem*>(object);
      if (!owner_alive(record) || !tree_item_in_tree(record.tree, item))
        return false;
      return record.tree->getItemData(item) == record.cookie;
    }
    case Kind::TableItem: {
      auto* item = static_cast<FXTableItem*>(object);
      if (!owner_alive(record))
        return false;
      if (!record.attached)
        return true;
      if (!table_item_in_tree(record.table, item))
        return false;
      return item->getData() == record.cookie;
    }
    case Kind::Other:
      return owner_alive(record);
  }
  return false;
}

inline bool
is_alive(FXObject* object, Generation generation)
{
  if (!object || generation == 0)
    return false;
  auto it = registry().records.find(object);
  if (it == registry().records.end() || it->second.generation != generation
      || !it->second.alive)
    return false;
  if (record_alive(it->second, object))
    return true;
  it->second.alive = false;
  return false;
}

inline bool
record_membership(const Record& record, FXObject* object)
{
  switch (record.kind) {
    case Kind::Window:
      return window_in_tree(record.root, static_cast<FXWindow*>(object));
    case Kind::TreeItem:
      return owner_alive(record)
        && tree_item_in_tree(
          record.tree, static_cast<FXTreeItem*>(object));
    case Kind::TableItem:
      return record.attached && owner_alive(record)
        && table_item_in_tree(
          record.table, static_cast<FXTableItem*>(object));
    case Kind::Other:
      return false;
  }
  return false;
}

inline FXTreeList*
find_tree_owner(FXTreeItem* item)
{
  for (auto& entry : registry().records) {
    auto* object = entry.first;
    auto& record = entry.second;
    if (record.kind != Kind::Window || !record.alive
        || !window_in_tree(record.root, static_cast<FXWindow*>(object)))
      continue;
    if (auto* tree = dynamic_cast<FXTreeList*>(object)) {
      if (tree_item_in_tree(tree, item))
        return tree;
    }
  }
  return nullptr;
}

inline FXTable*
find_table_owner(FXTableItem* item)
{
  for (auto& entry : registry().records) {
    auto* object = entry.first;
    auto& record = entry.second;
    if (record.kind != Kind::Window || !record.alive
        || !window_in_tree(record.root, static_cast<FXWindow*>(object)))
      continue;
    if (auto* table = dynamic_cast<FXTable*>(object)) {
      if (table_item_in_tree(table, item))
        return table;
    }
  }
  return nullptr;
}

inline FXObject*
infer_owner(FXObject* object)
{
  if (auto* window = dynamic_cast<FXWindow*>(object))
    return window->getParent();
  if (auto* item = dynamic_cast<FXTreeItem*>(object))
    return find_tree_owner(item);
  if (auto* item = dynamic_cast<FXTableItem*>(object))
    return find_table_owner(item);
  if (auto* id = dynamic_cast<FXId*>(object))
    return id->getApp();
  if (auto* recent = dynamic_cast<FXRecentFiles*>(object))
    return recent->getApp();
  return nullptr;
}

inline bool
register_new(FXObject* object, FXObject* owner)
{
  if (!object)
    return false;

  auto generation = allocate_generation();
  Generation owner_generation = 0;
  if (owner) {
    owner_generation = acquire(owner);
    if (!owner_generation)
      return false;
  }

  Record record;
  record.generation = generation;
  record.owner = owner;
  record.owner_generation = owner_generation;
  record.cookie = allocate_cookie(generation);

  if (auto* window = dynamic_cast<FXWindow*>(object)) {
    record.kind = Kind::Window;
    record.root = window->getRoot();
    if (!record.root)
      record.root = window;
    static_cast<FXId*>(object)->setUserData(record.cookie);
  } else if (auto* item = dynamic_cast<FXTreeItem*>(object)) {
    record.kind = Kind::TreeItem;
    record.tree = dynamic_cast<FXTreeList*>(owner);
    if (!record.tree)
      record.tree = find_tree_owner(item);
    if (!record.tree)
      return false;
    record.owner = record.tree;
    record.owner_generation = acquire(record.tree);
    record.attached = true;
    record.tree->setItemData(item, record.cookie);
  } else if (auto* item = dynamic_cast<FXTableItem*>(object)) {
    record.kind = Kind::TableItem;
    record.table = dynamic_cast<FXTable*>(owner);
    if (!record.table)
      record.table = find_table_owner(item);
    if (!record.table)
      return false;
    record.owner = record.table;
    record.owner_generation = acquire(record.table);
    record.attached = table_item_in_tree(record.table, item);
    item->setData(record.cookie);
  } else if (auto* id = dynamic_cast<FXId*>(object)) {
    id->setUserData(record.cookie);
  }

  registry().records[object] = record;
  return true;
}

inline Generation
acquire(FXObject* object)
{
  if (!object)
    return 0;
  auto it = registry().records.find(object);
  if (it != registry().records.end()) {
    auto generation = it->second.generation;
    if (is_alive(object, generation))
      return generation;
    if (!record_membership(it->second, object))
      return 0;
  }
  if (!register_new(object, infer_owner(object)))
    return 0;
  return registry().records[object].generation;
}

inline void
invalidate_children(FXObject* owner)
{
  std::unordered_set<FXObject*> doomed;
  for (auto& entry : registry().records) {
    if (entry.second.owner == owner)
      doomed.insert(entry.first);
  }
  bool changed = true;
  while (changed) {
    changed = false;
    for (auto& entry : registry().records) {
      if (entry.second.owner && doomed.count(entry.second.owner)
          && doomed.insert(entry.first).second)
        changed = true;
    }
  }
  for (auto* object : doomed) {
    auto it = registry().records.find(object);
    if (it != registry().records.end())
      it->second.alive = false;
  }
}

inline void
invalidate_subtree(FXWindow* window)
{
  if (!window)
    return;
  std::unordered_set<FXObject*> doomed{ window };
  std::vector<FXWindow*> pending{ window };
  while (!pending.empty()) {
    auto* current = pending.back();
    pending.pop_back();
    for (auto* child = current->getFirst(); child; child = child->getNext()) {
      if (doomed.insert(child).second)
        pending.push_back(child);
    }
  }
  bool changed = true;
  while (changed) {
    changed = false;
    for (auto& entry : registry().records) {
      if ((entry.second.owner && doomed.count(entry.second.owner))
          && doomed.insert(entry.first).second)
        changed = true;
    }
  }
  for (auto* object : doomed) {
    auto it = registry().records.find(object);
    if (it != registry().records.end())
      it->second.alive = false;
  }
}

inline void
invalidate(FXObject* object)
{
  if (!object)
    return;
  if (auto* window = dynamic_cast<FXWindow*>(object)) {
    invalidate_subtree(window);
    return;
  }
  auto it = registry().records.find(object);
  if (it != registry().records.end())
    it->second.alive = false;
  invalidate_children(object);
}

inline void
invalidate_owned(FXObject* owner)
{
  invalidate_children(owner);
}

void defer_requested_closes();

class CallbackScope {
public:
  CallbackScope()
  {
    ++registry().callback_depth;
  }
  ~CallbackScope()
  {
    --registry().callback_depth;
    if (registry().callback_depth == 0)
      defer_requested_closes();
  }
};

inline Generation
begin_close(FXWindow* window)
{
  auto generation = acquire(window);
  if (!generation)
    return 0;
  if (registry().closing.count(window)) {
    registry().close_requested[window] = generation;
    return 0;
  }
  registry().closing[window] = generation;
  return generation;
}

inline void
end_close(FXWindow* window, Generation generation)
{
  auto it = registry().closing.find(window);
  if (it != registry().closing.end() && it->second == generation)
    registry().closing.erase(it);
}

inline bool
take_close_requested(FXWindow* window, Generation generation)
{
  auto it = registry().close_requested.find(window);
  if (it == registry().close_requested.end()
      || it->second != generation)
    return false;
  registry().close_requested.erase(it);
  return true;
}

inline void
deferred_finished(FXWindow* window, Generation generation)
{
  auto it = registry().deferred.find(window);
  if (it != registry().deferred.end() && it->second == generation)
    registry().deferred.erase(it);
}

void defer_close(FXWindow* window);
void close_window_now(FXWindow* window);

inline void
request_close(FXWindow* window)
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
    defer_close(shell);
    return;
  }
  close_window_now(shell);
}

} // namespace foxtk_registry

#endif
