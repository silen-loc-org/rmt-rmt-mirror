import java.net.InetSocketAddress

class A(port: Int) {
    private val addr = InetSocketAddress(port).address
    fun port() = addr.hashCode()
}

fun make(port: Int) = object {
    private val addr = InetSocketAddress(port).address
    fun port() = addr.hashCode()
}
