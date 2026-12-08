import java.time.Duration

fun a(header: String?): Duration {
    val headerAge = header?.toLongOrNull()
    val base = if (headerAge == null) Duration.ZERO else Duration.ofSeconds(headerAge)
    return base
}

fun b(header: String?): Long {
    val headerAge = header?.toLongOrNull()
    return if (headerAge == null) 0L else headerAge
}

fun main() {
    println(a("12"))
    println(b("12"))
}
