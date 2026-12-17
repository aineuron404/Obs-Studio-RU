// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

/** Reject isolated peaks and avoid cutting back and forth during overlap. */
final class DirectorPolicy {
    private int held, candidate, current;
    private long next;
    int voice(double a,double b,long now) {
        int winner = Math.max(a,b) < -38 || Math.abs(a-b)<5 ? 0 : a>b ? 1 : 2;
        if(winner!=candidate) { candidate=winner; held=0; }
        if(winner==0 || winner==current || ++held<3 || now<next) return 0;
        current=winner;
        next=now+2500;
        return winner;
    }
    static final class Midi {
        private int status, key=-1, remaining;
        int accept(int value) {
            if(value>=248) return -1;
            if(value>=128) {
                status=value<240 ? value&240 : 0;
                key=-1;
                remaining=0;
                return -1;
            }
            if(status==192) return value; // Program Change
            if (status!=144 && status!=176) return -1;
            if (remaining==0) { key=value; remaining=1; return -1; }
            remaining=0;
            return value>=(status==176?64:1) ? key : -1;
        }
    }
}
