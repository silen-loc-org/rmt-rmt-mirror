package p

class Request { fun headerValues(s: String): List<String?> = listOf(s) }

fun accepted() = { req: Request ->
    (req.headerValues("Accept").filterNotNull()
        .flatMap { it.split(", ") })
        .map { it.trim() }
        .any { it == "x" }
}
fun a(xs: List<String>) = xs.filter { it.isEmpty() }
fun b(xs: List<String>) = xs.map { it.trim() }
fun c(xs: List<String>) = xs.map { it.lowercase() }
fun d(xs: List<String>) = xs.filter { it.isBlank() }
fun g(xs: List<String>) = xs.map { it.trim().length }
