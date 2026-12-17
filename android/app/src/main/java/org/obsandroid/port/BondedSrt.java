// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;
import android.content.Context;
import android.net.*;
import java.net.InetSocketAddress;
import java.io.IOException;

/** Only an explicit SRTLA start requests a cellular network. */
final class BondedSrt implements AutoCloseable {
    private final ConnectivityManager cm;
    private final SrtlaSession session;
    private final ConnectivityManager.NetworkCallback[] callbacks=new ConnectivityManager.NetworkCallback[2];
    private volatile boolean closed;

    BondedSrt(Context app,String host,int port) throws IOException {
        if (host==null || host.trim().isEmpty() || host.contains("/") || port<1 || port>65535)
            throw new IOException("Receptor SRTLA inválido");
        cm=app.getSystemService(ConnectivityManager.class);
        session=new SrtlaSession();
        new Thread(session,"OBS-SRTLA").start();
        try {
            watch(0,NetworkCapabilities.TRANSPORT_WIFI,host,port);
            watch(1,NetworkCapabilities.TRANSPORT_CELLULAR,host,port);
        } catch(RuntimeException ex) { close(); throw new IOException("No se pudo solicitar la red",ex); }
    }
    private void watch(int index,int kind,String host,int port) {
        callbacks[index]=new ConnectivityManager.NetworkCallback(){
            Network selected;
            @Override public void onAvailable(Network net) {
                if (closed) return;
                selected=net;
                session.route(index,channel->{
                    net.bindSocket(channel.socket());
                    channel.connect(new InetSocketAddress(net.getByName(host),port));
                });
            }
            @Override public void onLost(Network net) {
                if (!closed && net.equals(selected)) { selected=null; session.route(index,null); }
            }
        };
        NetworkRequest req=new NetworkRequest.Builder().addTransportType(kind)
            .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET).build();
        cm.requestNetwork(req,callbacks[index]);
    }
    int port() { return session.port(); }
    int paths() { return session.activePaths; }
    @Override public void close(){
        closed=true;
        for (ConnectivityManager.NetworkCallback cb:callbacks) if(cb!=null)
            try { cm.unregisterNetworkCallback(cb); } catch(RuntimeException ignored) {}
        session.close();
    }
}
