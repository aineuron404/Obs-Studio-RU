/* SPDX-License-Identifier: GPL-2.0-or-later */
#include "android-uvc-frame-rate.h"

#include <array>
#include <cstdio>
#include <cstdlib>

namespace {

void write_le32(uint8_t *data, uint32_t value)
{
	data[0] = uint8_t(value);
	data[1] = uint8_t(value >> 8);
	data[2] = uint8_t(value >> 16);
	data[3] = uint8_t(value >> 24);
}

void expect(const char *name, uint32_t actual, uint32_t expected)
{
	if (actual == expected)
		return;
	std::fprintf(stderr, "%s: got %u, expected %u\n", name, actual, expected);
	std::exit(EXIT_FAILURE);
}

} // namespace

int main()
{
	expect("30 fps mode has no penalty", uint32_t(android_uvc::low_frame_rate_penalty(333333)), 0);
	expect("5 fps mode is penalized", uint32_t(android_uvc::low_frame_rate_penalty(2000000)), 2500000);
	expect("10 fps mode is penalized", uint32_t(android_uvc::low_frame_rate_penalty(1000000)), 2000000);
	const int64_t yuy2_1080p5_score = 30000 + android_uvc::low_frame_rate_penalty(2000000);
	const int64_t mjpeg_1080p30_score = 60000 + android_uvc::low_frame_rate_penalty(333333);
	expect("prefer 1080p MJPEG 30 over YUY2 5", uint32_t(yuy2_1080p5_score > mjpeg_1080p30_score), 1);

	std::array<uint8_t, 38> mjpeg{};
	mjpeg[25] = 3;
	write_le32(mjpeg.data() + 26, 1000000); // 10 fps
	write_le32(mjpeg.data() + 30, 666666);  // 15 fps
	write_le32(mjpeg.data() + 34, 333333);  // 30 fps
	expect("MJPEG discrete intervals", android_uvc::select_frame_interval(mjpeg.data(), mjpeg.size(), false,
		1000000), 333333);

	std::array<uint8_t, 38> frame_based{};
	write_le32(frame_based.data() + 17, 1000000); // Default 10 fps, per frame-based layout.
	frame_based[21] = 2;
	write_le32(frame_based.data() + 26, 1000000);
	write_le32(frame_based.data() + 30, 333333);
	expect("frame-based discrete intervals", android_uvc::select_frame_interval(frame_based.data(),
		frame_based.size(), true, android_uvc::read_le32(frame_based.data() + 17)), 333333);

	std::array<uint8_t, 30> slow_only{};
	slow_only[25] = 1;
	write_le32(slow_only.data() + 26, 666666);
	expect("slowest supported camera mode", android_uvc::select_frame_interval(slow_only.data(),
		slow_only.size(), false, 1000000), 666666);

	std::array<uint8_t, 30> fast_only{};
	fast_only[25] = 1;
	write_le32(fast_only.data() + 26, 166666);
	expect("faster than 30 fps camera mode", android_uvc::select_frame_interval(fast_only.data(),
		fast_only.size(), false, 333333), 166666);

	std::array<uint8_t, 38> continuous{};
	write_le32(continuous.data() + 26, 166666);
	write_le32(continuous.data() + 30, 1000000);
	write_le32(continuous.data() + 34, 166667);
	expect("continuous interval nearest 30 fps", android_uvc::select_frame_interval(continuous.data(),
		continuous.size(), false, 1000000), 333333);

	std::array<uint8_t, 26> truncated{};
	expect("truncated descriptor fallback", android_uvc::select_frame_interval(truncated.data(),
		truncated.size(), true, 500000), 500000);

	std::puts("UVC frame interval and mode scoring: PASS (10 cases)");
	return EXIT_SUCCESS;
}
