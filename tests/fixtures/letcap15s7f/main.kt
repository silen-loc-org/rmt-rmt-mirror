import java.net.HttpURLConnection
import java.net.URI
import java.time.Duration

class Req(val headers: List<Pair<String, String>>) {
    fun header(name: String): String? = null
}

object Cx {
    fun run(readTimeout: Duration, req: Req): Int {
        val connection = (URI("x").toURL().openConnection() as HttpURLConnection).apply {
            this.readTimeout = readTimeout.toMillis().toInt()
            req.headers.forEach {
                addRequestProperty(it.first, it.second)
            }
            req.header("content-length")?.toLongOrNull()?.let { setFixedLengthStreamingMode(it) }
        }
        return connection.headerFields
            .filterKeys { it != null }
            .map { header -> header.value.map { header.key to it } }
            .flatten()
            .size
    }
}

fun main() {
    println(Cx.run(Duration.ZERO, Req(listOf("a" to "b"))))
}
