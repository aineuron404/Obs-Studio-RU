// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import java.net.*;
import java.util.Arrays;

public class MobilePluginsTest {
    static void check(boolean value) { if(!value) throw new AssertionError(); }
    static DatagramPacket receive(DatagramSocket socket) throws Exception {
        DatagramPacket p=new DatagramPacket(new byte[1500],1500);
        socket.receive(p);
        return p;
    }
    static void reply(DatagramSocket socket,DatagramPacket target,byte[] data) throws Exception {
        socket.send(new DatagramPacket(data,data.length,target.getSocketAddress()));
    }
    static void transport() throws Exception {
        InetAddress host = InetAddress.getByName("127.0.0.1");
        try (DatagramSocket relay=new DatagramSocket(0,host);
             DatagramSocket encoder=new DatagramSocket(0,host);
             SrtlaSession proxy=new SrtlaSession()) {
            relay.setSoTimeout(4000);
            encoder.setSoTimeout(3000);
            for(int i=0;i<2;i++) proxy.route(i,channel->channel.connect(relay.getLocalSocketAddress()));
            Thread thread = new Thread(proxy);
            thread.setDaemon(true);
            thread.start();
            DatagramPacket first = receive(relay);
            check(first.getLength()==258 && first.getData()[0]==(byte)0x92 && first.getData()[1]==0);
            byte[] id=Arrays.copyOf(first.getData(),258);
            id[1]=1;
            Arrays.fill(id,130,258,(byte)77);
            reply(relay,first,id);
            DatagramPacket a=receive(relay), b=receive(relay);
            check(!a.getSocketAddress().equals(b.getSocketAddress()));
            for(DatagramPacket r:new DatagramPacket[]{a,b}) {
                check(Arrays.equals(Arrays.copyOf(r.getData(),r.getLength()),id));
                reply(relay,r,new byte[]{(byte)0x92,2});
            }
            Thread.sleep(80);
            encoder.connect(host,proxy.port());
            byte[] message=new byte[128];
            for (int n=0;n<2;n++) {
                message[3]=(byte)(n+1);
                encoder.send(new DatagramPacket(message,message.length));
            }
            DatagramPacket x=receive(relay),y=receive(relay);
            check(x.getLength()==128 && y.getLength()==128 && !x.getSocketAddress().equals(y.getSocketAddress()));
            check(x.getData()[3]+y.getData()[3]==3);
            byte[] ack=new byte[32]; ack[0]=(byte)0x80; ack[1]=2;
            reply(relay,x,ack);
            check(Arrays.equals(Arrays.copyOf(receive(encoder).getData(),32),ack));
            proxy.route(1,null);
            Thread.sleep(80);
            encoder.send(new DatagramPacket(message,message.length));
            check(receive(relay).getLength()==128);
            proxy.close();
            thread.join(1500);
            check(!thread.isAlive());
        }
    }
    public static void main(String[] args) throws Exception {
        DirectorPolicy v=new DirectorPolicy();
        for(int i=0;i<9;i++) check(v.voice(-56,-50,i*250)==0);
        for(int i=0;i<9;i++) check(v.voice(-15,-18,3000+i*250)==0);
        check(v.voice(-10,-30,6000)==0 && v.voice(-10,-30,6250)==0 && v.voice(-10,-30,6500)==1);
        for(int i=0;i<8;i++) check(v.voice(-40,-18,7000+i*250)==0);
        check(v.voice(-40,-18,9000)==2);
        DirectorPolicy.Midi m=new DirectorPolicy.Midi();
        check(m.accept(0x91)==-1 && m.accept(60)==-1 && m.accept(0xf8)==-1 && m.accept(80)==60);
        check(m.accept(60)==-1 && m.accept(0)==-1 && m.accept(62)==-1 && m.accept(99)==62);
        check(m.accept(0xc0)==-1 && m.accept(12)==12);
        check(m.accept(0xb0)==-1 && m.accept(45)==-1 && m.accept(63)==-1 && m.accept(45)==-1 && m.accept(127)==45);
        System.out.println("DIRECTOR_MIDI_PASS");
        transport();
        System.out.println("SRTLA_LOOPBACK_PASS");
    }
}
