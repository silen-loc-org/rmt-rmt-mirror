import java.io.InputStream

class Handler {
    fun f(flag: Boolean, body: InputStream, out: StringBuilder) {
        if (flag) {
            out.append("a")
        } else {
            body.use { input -> input.available().toLong() }
        }
    }
}

fun main() {
    println(Handler::class.java.name)
}
