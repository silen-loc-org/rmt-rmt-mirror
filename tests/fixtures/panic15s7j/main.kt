import com.sun.net.httpserver.HttpExchange
import java.io.InputStream

class Handler {
    fun HttpExchange.populate(headers: List<Pair<String, String?>>, status: Int, body: InputStream?) {
        headers.forEach { (key, value) -> responseHeaders.add(key, value ?: "") }
        if (requestMethod == "HEAD") {
            sendResponseHeaders(status, -1)
        } else {
            sendResponseHeaders(status, body?.available()?.toLong() ?: 0)
            body?.use { input -> responseBody.use { input.copyTo(it) } }
        }
    }
}

fun main() {
    println(Handler::class.java.name)
}
