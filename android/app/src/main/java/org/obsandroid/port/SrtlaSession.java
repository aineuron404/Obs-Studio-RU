// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import java.io.IOException;
import java.net.*;
import java.nio.ByteBuffer;
import java.nio.channels.*;
import java.security.SecureRandom;
import java.util.Iterator;
import java.util.concurrent.atomic.AtomicReferenceArray;

/** SRTLA v2 over two UDP paths. No extra encoder, retransmission queue or frame copies. */
final class SrtlaSession implements AutoCloseable, Runnable {
    interface Route { void connect(DatagramChannel channel) throws IOException; }
    private static final int REG1=0x9200, REG2=0x9201, REG3=0x9202, KEEP=0x9000, ACK=0x9100;
    private static final class Link {
        Route route;
        DatagramChannel socket;
        boolean ready;
        long received, sent;
        int outstanding;
        void reset() {
            if (socket != null) try { socket.close(); } catch (IOException ignored) {}
            socket=null; ready=false; outstanding=0;
        }
    }
    private final Selector selector;
    private final DatagramChannel local;
    private final Link[] links = {new Link(),new Link()};
    private final AtomicReferenceArray<Route> routes = new AtomicReferenceArray<>(2);
    private final byte[] group = new byte[256];
    private final ByteBuffer control = ByteBuffer.allocate(258);
    private final SecureRandom random = new SecureRandom();
    private SocketAddress encoder;
    private boolean registered;
    private int turn, registrationPath;
    private long lastReply;
    private volatile boolean closed;
    volatile int activePaths;

    SrtlaSession() throws IOException {
        selector=Selector.open();
        DatagramChannel opened=null;
        try {
            opened=DatagramChannel.open();
            local=opened;
            local.socket().bind(new InetSocketAddress("127.0.0.1",0));
            local.configureBlocking(false);
            local.register(selector,SelectionKey.OP_READ);
        } catch(IOException e) {
            if (opened!=null) opened.close();
            selector.close();
            throw e;
        }
        random.nextBytes(group);
    }
    int port() { return local.socket().getLocalPort(); }
    void route(int i, Route route) {
        routes.set(i,route);
        selector.wakeup();
    }
    private void sendControl(Link l,int type) throws IOException {
        control.clear();
        control.putShort((short)type);
        if (type != KEEP) control.put(group);
        control.flip();
        l.socket.write(control);
    }
    private void refresh(long now) {
        boolean requested=false;
        if (registered && now-lastReply>7000) {
            registered=false;
            random.nextBytes(group);
            for (Link l:links) l.reset();
        }
        if (!registered) registrationPath=1-registrationPath;
        for(int j=0; j<2; j++) {
            int i=(j+registrationPath)&1;
            Link l=links[i];
            Route route=routes.get(i);
            if (route != l.route) { l.reset(); l.route=route; l.sent=0; }
            if (route==null) continue;
            try {
                if (l.socket==null) {
                    if (now-l.sent<1000) continue;
                    l.socket=DatagramChannel.open();
                    l.socket.configureBlocking(false);
                    route.connect(l.socket);
                    l.socket.register(selector,SelectionKey.OP_READ,l);
                    l.sent=0;
                }
                if (l.ready && now-l.received>3000) l.ready=false;
                if (now-l.sent<1000) continue;
                if (l.ready) sendControl(l,KEEP);
                else if (registered) sendControl(l,REG2);
                else if (!requested) { sendControl(l,REG1); requested=true; }
                l.sent=now;
            } catch(IOException | RuntimeException e) { l.reset(); l.sent=now; }
        }
        activePaths=(links[0].ready?1:0)+(links[1].ready?1:0);
    }
    private void upstream(ByteBuffer buf, SocketAddress src) throws IOException {
        if (buf.remaining()<16) return;
        if (encoder==null) encoder=src;
        if (!encoder.equals(src)) return;
        Link a=links[turn], b=links[1-turn];
        turn=1-turn;
        Link selected=!a.ready || (b.ready && b.outstanding+12<a.outstanding) ? b : a;
        if (!selected.ready) return;
        boolean data=buf.get(0)>=0;
        try {
            if (selected.socket.write(buf)>0 && data) selected.outstanding=Math.min(128,selected.outstanding+1);
        } catch(IOException e) { selected.reset(); }
    }
    private void downstream(ByteBuffer buf, Link l,long now) throws IOException {
        if(buf.remaining()<2) return;
        int type=buf.getShort(0)&65535;
        if(type==REG2 && !registered && buf.remaining()==258) {
            for(int i=0;i<128;i++) if(group[i]!=buf.get(i+2)) return;
            buf.position(2); buf.get(group);
            registered=true;
            lastReply=now;
            for(Link path:links) path.sent=0;
            refresh(now);
            return;
        }
        if(!registered) return;
        if(type==REG3) { l.ready=true; l.outstanding=0; }
        if(!l.ready) return;
        l.received=lastReply=now;
        if (type==ACK) l.outstanding=Math.max(0,l.outstanding-(buf.remaining()-4)/4);
        if (type>=KEEP || buf.remaining()<16 || encoder==null) return;
        local.send(buf,encoder);
    }
    public void run() {
        ByteBuffer buffer=ByteBuffer.allocateDirect(2048);
        long next=0;
        try {
            while(!closed) {
                long now=System.nanoTime()/1000000;
                if(now>=next || links[0].route!=routes.get(0) || links[1].route!=routes.get(1)) {
                    refresh(now);
                    next=now+1000;
                }
                selector.select(Math.max(1,next-now));
                Iterator<SelectionKey> keys=selector.selectedKeys().iterator();
                while(keys.hasNext()) {
                    SelectionKey k=keys.next(); keys.remove();
                    if (!k.isValid()) continue;
                    Link link=(Link)k.attachment();
                    try {
                        DatagramChannel io=(DatagramChannel)k.channel();
                        for(int i=0;i<32;i++) {
                            buffer.clear();
                            if (link==null) {
                                SocketAddress src=io.receive(buffer);
                                if (src==null) break;
                                buffer.flip();
                                upstream(buffer,src);
                            } else {
                                // Remote link channels are connected -> read() avoids allocating InetSocketAddress per packet
                                int n=io.read(buffer);
                                if (n<=0) break;
                                buffer.flip();
                                downstream(buffer,link,System.nanoTime()/1000000);
                            }
                        }
                    } catch(IOException e) { if(link!=null) link.reset(); }
                }
            }
        } catch (IOException ignored) {
        } finally { release(); }
    }
    private void release() {
        activePaths=0;
        for(Link l:links) l.reset();
        try { local.close(); } catch(IOException ignored) {}
        try { selector.close(); } catch(IOException ignored) {}
    }
    @Override public void close() { closed=true; selector.wakeup(); }
}
