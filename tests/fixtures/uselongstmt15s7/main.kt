import java.io.InputStream

class H {
    fun f(body: InputStream) {
        body.use { input -> input.available().toLong() }
    }
}
