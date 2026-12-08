import java.io.InputStream

class H {
    fun f(body: InputStream): Long {
        return body.use { input -> input.available().toLong() }
    }
}
