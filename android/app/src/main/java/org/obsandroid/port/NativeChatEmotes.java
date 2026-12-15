// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.obsandroid.port.NativeChatRenderer.Segment;

/** Native platform emotes. Twitch offsets count Unicode code points, not UTF-16 units. */
final class NativeChatEmotes {
    private static final Pattern KICK = Pattern.compile("\\[emote:(\\d+)(?::([^\\]]+))?\\]");

    static List<Segment> kick(String content) {
        List<Segment> result = new ArrayList<>();
        Matcher matcher = KICK.matcher(content);
        int cursor = 0;
        while (matcher.find()) {
            if (matcher.start() > cursor) result.add(Segment.text(content.substring(cursor, matcher.start())));
            String name = matcher.group(2);
            result.add(Segment.emote("https://files.kick.com/emotes/" + matcher.group(1) + "/fullsize",
                name != null ? ":" + name + ":" : "[emote]"));
            cursor = matcher.end();
        }
        if (cursor < content.length()) result.add(Segment.text(content.substring(cursor)));
        return result.isEmpty() ? Collections.singletonList(Segment.text(content)) : result;
    }

    static List<Segment> twitch(String text, String tags) {
        if (tags == null || tags.isEmpty()) return Collections.singletonList(Segment.text(text));
        int codePoints = text.codePointCount(0, text.length());
        List<Range> ranges = new ArrayList<>();
        for (String entry : tags.split("/")) {
            int colon = entry.indexOf(':');
            if (colon <= 0) continue;
            String id = entry.substring(0, colon);
            if (!id.matches("[A-Za-z0-9_-]+")) continue;
            for (String range : entry.substring(colon + 1).split(",")) {
                int dash = range.indexOf('-');
                if (dash <= 0) continue;
                try {
                    int start = Integer.parseInt(range.substring(0, dash));
                    int end = Integer.parseInt(range.substring(dash + 1));
                    if (start < 0 || end < start || end >= codePoints) continue;
                    ranges.add(new Range(text.offsetByCodePoints(0, start), text.offsetByCodePoints(0, end + 1), id));
                } catch (NumberFormatException ignored) { }
            }
        }
        ranges.sort(Comparator.comparingInt(range -> range.start));
        List<Segment> result = new ArrayList<>();
        int cursor = 0;
        for (Range range : ranges) {
            if (range.start < cursor) continue;
            if (range.start > cursor) result.add(Segment.text(text.substring(cursor, range.start)));
            result.add(Segment.emote("https://static-cdn.jtvnw.net/emoticons/v2/" + range.id + "/default/dark/3.0",
                text.substring(range.start, range.end)));
            cursor = range.end;
        }
        if (cursor < text.length()) result.add(Segment.text(text.substring(cursor)));
        return result.isEmpty() ? Collections.singletonList(Segment.text(text)) : result;
    }

    private static final class Range {
        final int start, end;
        final String id;
        Range(int start, int end, String id) { this.start = start; this.end = end; this.id = id; }
    }
    private NativeChatEmotes() { }
}
