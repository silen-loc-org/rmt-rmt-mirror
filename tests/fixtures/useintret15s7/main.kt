import java.io.InputStream

class H {
    fun f(body: InputStream): Int {
        return body.use { input -> input.available() }
    }
}
