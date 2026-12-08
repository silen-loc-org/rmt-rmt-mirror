import com.sun.net.httpserver.HttpExchange
import java.io.InputStream

class Handler {
    fun HttpExchange.populate(headers: List<Pair<String, String?>>, status: Int, body: InputStream) {
        for (p in headers) responseHeaders.add(p.first, p.second ?: "")
        if (requestMethod == "HEAD") {
            sendResponseHeaders(status, -1)
        } else {
            body.use { input -> input.copyTo(responseBody) }
        }
    }
}

fun main() {
    println(Handler::class.java.name)
}
