// SPDX-License-Identifier: GPL-3.0-or-later
// The one C++ function of rowplay-quicktest. CXX cannot give C++ a
// `char **argv`, and `quick_test_main` is a C++ function. This function makes
// the argument vector from the Rust strings and calls it.
#pragma once

#include <QtQuickTest/quicktest.h>

#include <string>
#include <vector>

#include "rust/cxx.h"

namespace rowplay {

inline int quick_test_main(rust::Slice<const rust::String> args, rust::Str name)
{
    std::vector<std::string> storage(args.begin(), args.end());
    std::vector<char *> argv;
    for (std::string &arg : storage)
        argv.push_back(arg.data());
    argv.push_back(nullptr);
    const std::string testName(name);
    return ::quick_test_main(static_cast<int>(storage.size()), argv.data(), testName.c_str(),
                             nullptr);
}

} // namespace rowplay
