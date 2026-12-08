import java.net.http.HttpRequest

interface Handler {
    fun handle(uri: String): String
}

fun make(modifier: (HttpRequest.Builder) -> HttpRequest.Builder = { it }) = object : Handler {
    override fun handle(uri: String): String = uri + modifier.hashCode()
}
