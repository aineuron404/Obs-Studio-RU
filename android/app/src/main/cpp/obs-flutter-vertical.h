// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once

#include <obs.h>
#include <nlohmann/json.hpp>

namespace flutter_vertical {
using nlohmann::json;

json load_multi_config();
bool save_multi_config(const json &cfg);
void push_vertical_params_from_cfg(const json &vc);
std::string resolve_scene(const json &vc);
json state(const json &vc);
bool configure(json &cfg, const json &req, std::string &error);
void update_main_link(const std::string &oldName, const std::string &newName);
obs_source_t *find_layout(const std::string &name, bool legacy = false);
json perspective(const json &req);
json details(const std::string &name);
}
