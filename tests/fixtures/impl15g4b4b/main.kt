import java.io.Closeable

class Res : Closeable {
    override fun close() {
        println("closed")
    }
}

fun main() {
    val r = Res()
    r.close()
    println("done")
}
