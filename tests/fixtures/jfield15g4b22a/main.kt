import java.time.Instant

class Cookie(val name: String) {
    fun expires(at: Instant): Cookie = this
}

fun Cookie.invalidate(): Cookie = expires(Instant.EPOCH)

fun main() {
    println(Cookie("a").invalidate().name)
}
